use crate::{
    config,
    controller::{Controller, Effects},
    lifecycle::*,
};
use std::{
    fs::OpenOptions,
    io::{self, Write},
    net::SocketAddr,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Stdio,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    process::{Child, Command},
    time::{sleep, timeout},
};

const PREFLIGHT: Duration = Duration::from_secs(5);
const READINESS: Duration = Duration::from_secs(10);
const GRACE: Duration = Duration::from_secs(2);
static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

impl Controller {
    pub fn foreground() -> Self {
        Self::with_runner(|input, effects| run(input, effects, None))
    }
}

type Gate = (
    tokio::sync::oneshot::Sender<()>,
    tokio::sync::oneshot::Receiver<()>,
);
pub(crate) fn staged(
    generation: Generation,
) -> (
    Controller,
    tokio::sync::oneshot::Receiver<()>,
    tokio::sync::oneshot::Sender<()>,
) {
    let (ready_tx, ready) = tokio::sync::oneshot::channel();
    let (launch, permission) = tokio::sync::oneshot::channel();
    let mut gate = Some((ready_tx, permission));
    (
        Controller::after(generation, move |input, effects| {
            run(input, effects, gate.take())
        }),
        ready,
        launch,
    )
}

fn executable() -> Result<PathBuf, Fault> {
    let paths = std::env::var_os("PATH").ok_or(Fault::MissingBinary)?;
    std::env::split_paths(&paths)
        .map(|dir| dir.join("xray"))
        .find_map(|p| {
            let m = p.metadata().ok()?;
            (m.is_file() && m.permissions().mode() & 0o111 != 0)
                .then(|| p.canonicalize().ok())
                .flatten()
        })
        .ok_or(Fault::MissingBinary)
}

struct Session {
    effects: Effects,
    directory: PathBuf,
    file: Option<PathBuf>,
    helper: Option<Child>,
    child: Option<Child>,
}

async fn run(input: Input, effects: Effects, gate: Option<Gate>) {
    let mut stop = effects.stop.clone();
    let mut session = Session {
        effects,
        directory: input.directory.clone(),
        file: None,
        helper: None,
        child: None,
    };
    let result = tokio::select! {
        biased;
        _=stop.changed()=>Ok(()),
        result=session.serve(input,gate)=>result,
    };
    if let Err(error) = result {
        session.report(Event::Failure(error));
    }
    loop {
        if session.cleanup().await.is_ok() {
            break;
        }
        session.report(Event::CleanupFailed);
        if stop.changed().await.is_err() {
            break;
        }
    }
}

impl Session {
    fn report(&self, event: Event) {
        self.effects.report(event);
    }
    fn command(&self, path: &Path) -> Command {
        let mut c = Command::new(path);
        c.current_dir(&self.directory)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        c
    }

    fn snapshot(&mut self, bytes: &[u8]) -> Result<PathBuf, Fault> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true).mode(0o600);
        let (path, mut file) = loop {
            let id = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("moth-config-{}-{id}.json", std::process::id()));
            match options.open(&path) {
                Ok(file) => break (path, file),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(_) => return Err(Fault::InvalidConfig),
            }
        };
        self.file = Some(path.clone());
        self.report(Event::Acquired(Resource::Snapshot));
        file.write_all(bytes).map_err(|_| Fault::InvalidConfig)?;
        Ok(path)
    }

    async fn helper(
        &mut self,
        mut command: Command,
        capture: bool,
        stage: Fault,
    ) -> Result<Vec<u8>, Fault> {
        if capture {
            command.stdout(Stdio::piped());
        }
        self.helper = Some(command.spawn().map_err(|_| stage)?);
        self.report(Event::Acquired(Resource::Helper));
        let child = self.helper.as_mut().unwrap();
        let mut bytes = Vec::new();
        let status = timeout(PREFLIGHT, async {
            if let Some(pipe) = child.stdout.take() {
                pipe.take(65537).read_to_end(&mut bytes).await?;
                if bytes.len() > 65536 {
                    return Err(io::Error::other("output limit"));
                }
            }
            child.wait().await
        })
        .await
        .map_err(|_| stage)?
        .map_err(|_| stage)?;
        self.helper = None;
        self.report(Event::Released(Resource::Helper));
        if !status.success() {
            return Err(stage);
        }
        Ok(bytes)
    }

    async fn serve(&mut self, input: Input, gate: Option<Gate>) -> Result<(), Fault> {
        let endpoint = config::endpoint(&input.bytes)?;
        let exe = executable()?;
        self.effects.budget(PREFLIGHT, Fault::UnsupportedVersion);
        let mut version = self.command(&exe);
        version.arg("version");
        let bytes = self
            .helper(version, true, Fault::UnsupportedVersion)
            .await?;
        if !std::str::from_utf8(&bytes)
            .ok()
            .is_some_and(|v| v.split_ascii_whitespace().take(2).eq(["Xray", "26.11.9"]))
        {
            return Err(Fault::UnsupportedVersion);
        }
        self.effects.budget(PREFLIGHT, Fault::Validation);
        let snapshot = self.snapshot(&input.bytes)?;
        let mut validate = self.command(&exe);
        validate.args(["run", "-test", "-config"]).arg(&snapshot);
        self.helper(validate, false, Fault::Validation).await?;
        if let Some((ready, permission)) = gate {
            self.effects
                .budget(Duration::from_secs(10), Fault::Cancelled);
            ready.send(()).map_err(|_| Fault::Cancelled)?;
            permission.await.map_err(|_| Fault::Cancelled)?;
        }
        self.effects.budget(READINESS, Fault::ReadinessTimeout);
        let mut cmd = self.command(&exe);
        cmd.args(["run", "-config"]).arg(&snapshot);
        self.report(Event::Acquired(Resource::Spawn));
        match cmd.spawn() {
            Ok(child) => self.child = Some(child),
            Err(_) => {
                self.report(Event::Released(Resource::Spawn));
                return Err(Fault::Spawn);
            }
        }
        self.report(Event::Spawned);
        self.report(Event::Acquired(Resource::Probe));
        let result = timeout(READINESS, self.probe(endpoint))
            .await
            .unwrap_or(Err(Fault::ReadinessTimeout));
        self.report(Event::Released(Resource::Probe));
        self.check_alive()?;
        result?;
        let at = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_err(|_| Fault::ReadinessTimeout)?;
        self.report(Event::Ready(at));
        self.child
            .as_mut()
            .unwrap()
            .wait()
            .await
            .map_err(|_| Fault::Exited)?;
        Err(Fault::Exited)
    }

    fn check_alive(&mut self) -> Result<(), Fault> {
        match self.child.as_mut().unwrap().try_wait() {
            Ok(None) => Ok(()),
            _ => Err(Fault::Exited),
        }
    }

    async fn probe(&mut self, endpoint: SocketAddr) -> Result<(), Fault> {
        let mut stream = loop {
            self.check_alive()?;
            match TcpStream::connect(endpoint).await {
                Ok(stream) => break stream,
                Err(_) => sleep(Duration::from_millis(40)).await,
            }
        };
        let local = stream.local_addr().map_err(|_| Fault::ReadinessTimeout)?;
        stream
            .write_all(&[5, 1, 0])
            .await
            .map_err(|_| Fault::ReadinessTimeout)?;
        let mut reply = [0; 2];
        stream
            .read_exact(&mut reply)
            .await
            .map_err(|_| Fault::ReadinessTimeout)?;
        if reply != [5, 0] {
            return Err(Fault::ReadinessRejected);
        }
        self.check_alive()?;
        let pid = self
            .child
            .as_ref()
            .and_then(Child::id)
            .ok_or(Fault::Exited)?;
        let mut inspect = self.command(Path::new("/usr/sbin/lsof"));
        inspect.args(["-nP", "-a", "-p", &pid.to_string(), "-iTCP", "-FnT"]);
        let bytes = self.helper(inspect, true, Fault::EndpointConflict).await?;
        let records = std::str::from_utf8(&bytes).map_err(|_| Fault::EndpointConflict)?;
        let listener = format!("n{endpoint}");
        let connection = format!("n{endpoint}->{local}");
        let owns = |name: &str, state: &str| {
            records.split("\nf").any(|record| {
                record.lines().any(|l| l == name) && record.lines().any(|l| l == state)
            })
        };
        if !owns(&listener, "TST=LISTEN") || !owns(&connection, "TST=ESTABLISHED") {
            return Err(Fault::EndpointConflict);
        }
        Ok(())
    }

    async fn cleanup(&mut self) -> io::Result<()> {
        // Dropping the startup future closes any probe socket and helper reader.
        self.report(Event::Released(Resource::Probe));
        if let Some(helper) = self.helper.as_mut() {
            if helper.try_wait()?.is_none() {
                helper.start_kill()?;
            }
            timeout(GRACE, helper.wait()).await??;
            self.helper = None;
            self.report(Event::Released(Resource::Helper));
        }
        if let Some(child) = self.child.as_mut() {
            terminate(child).await?;
            self.child = None;
            self.report(Event::Released(Resource::Child));
        }
        if let Some(path) = &self.file {
            match std::fs::remove_file(path) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
            self.file = None;
            self.report(Event::Released(Resource::Snapshot));
        }
        Ok(())
    }
}

async fn terminate(child: &mut Child) -> io::Result<()> {
    if child.try_wait()?.is_some() {
        return Ok(());
    }
    let id = child
        .id()
        .ok_or_else(|| io::Error::other("child identity unavailable"))?;
    // Tokio exposes graceful Unix termination only through a PID. This handle
    // has one reaper. The kernel reserves its positive PID until we wait.
    // SAFETY: kill takes scalar values and SIGTERM is a valid signal number.
    let pid = i32::try_from(id)
        .ok()
        .filter(|p| *p > 0)
        .ok_or_else(|| io::Error::other("invalid child identity"))?;
    if unsafe { libc::kill(pid, libc::SIGTERM) } < 0 {
        let e = io::Error::last_os_error();
        if e.raw_os_error() != Some(libc::ESRCH) {
            return Err(e);
        }
    }
    if let Ok(result) = timeout(GRACE, child.wait()).await {
        result?;
        return Ok(());
    }
    child.start_kill()?;
    timeout(GRACE, child.wait()).await??;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::oneshot;

    #[tokio::test]
    async fn failed_file_removal_can_be_retried_by_the_same_owner() {
        let path = std::env::temp_dir().join(format!("moth-retry-test-{}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        let (started, entered) = oneshot::channel();
        let mut fixture = Some((started, path.clone()));
        let c = Controller::with_runner(move |_, effects| {
            let (started, path) = fixture.take().unwrap();
            async move {
                let mut stop = effects.stop.clone();
                let mut session = Session {
                    effects,
                    directory: std::env::temp_dir(),
                    file: Some(path),
                    helper: None,
                    child: None,
                };
                session.report(Event::Acquired(Resource::Snapshot));
                started.send(()).unwrap();
                stop.changed().await.unwrap();
                assert!(session.cleanup().await.is_err());
                session.report(Event::CleanupFailed);
                stop.changed().await.unwrap();
                session.cleanup().await.unwrap();
            }
        });
        let start = c.start(Input::new(vec![], std::env::temp_dir()));
        entered.await.unwrap();
        assert_eq!(c.stop().await.unwrap(), Err(Fault::Cleanup));
        assert_eq!(start.await.unwrap(), Err(Fault::Cancelled));
        assert!(c.status().owned.contains(&Resource::Snapshot));
        std::fs::remove_dir(&path).unwrap();
        assert_eq!(c.stop().await.unwrap().unwrap().phase, Phase::Disconnected);
    }
}
