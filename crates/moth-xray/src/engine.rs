use crate::config;
use moth_core::{controller::Effects, lifecycle::*};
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
    time::{Instant, sleep, timeout, timeout_at},
};

const PREFLIGHT: Duration = Duration::from_secs(5);
const READINESS: Duration = Duration::from_secs(10);
const PROBE_EXIT_GRACE: Duration = Duration::from_millis(100);
const GRACE: Duration = Duration::from_secs(2);
static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

type Gate = (
    tokio::sync::oneshot::Sender<()>,
    tokio::sync::oneshot::Receiver<()>,
);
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
    helper_kind: Resource,
    child: Option<Child>,
}

/// Preflight the exact input, then hold acquired resources through the final drain.
/// A staged switch signals successful preflight and awaits permission before launch.
pub async fn run(input: Input, effects: Effects, gate: Option<Gate>) {
    run_with_executable(input, effects, gate, executable).await;
}

async fn run_with_executable(
    input: Input,
    effects: Effects,
    gate: Option<Gate>,
    resolve_executable: impl FnOnce() -> Result<PathBuf, Fault>,
) {
    let mut stop = effects.stop.clone();
    let mut session = Session {
        effects,
        directory: input.directory.clone(),
        file: None,
        helper: None,
        helper_kind: Resource::Helper,
        child: None,
    };
    let result = tokio::select! {
        biased;
        _=stop.changed()=>Ok(()),
        result=session.serve(input,gate,resolve_executable)=>result,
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
        self.report(Event::Acquired(self.helper_kind));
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
        self.report(Event::Released(self.helper_kind));
        if !status.success() {
            return Err(stage);
        }
        Ok(bytes)
    }

    async fn serve(
        &mut self,
        input: Input,
        gate: Option<Gate>,
        resolve_executable: impl FnOnce() -> Result<PathBuf, Fault>,
    ) -> Result<(), Fault> {
        let endpoint = config::proxy_endpoint(&input.bytes)?;
        let exe = resolve_executable()?;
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
        let source = input
            .profile
            .is_none()
            .then_some(moth_core::observations::InputSource::Json);
        self.report(Event::VerifiedOutbound(endpoint.outbound, source));
        let deadline = Instant::now() + READINESS;
        self.effects.budget_until(deadline, Fault::ReadinessTimeout);
        self.start_proxy(&exe, &snapshot, endpoint, deadline)
            .await?;
        let at = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_err(|_| Fault::ReadinessTimeout)?;
        let client = crate::observations::http_client(endpoint);
        self.effects
            .set_checker(move |origin| crate::observations::check(client.clone(), origin));
        self.report(Event::Protocol(endpoint.protocol));
        self.report(Event::Ready(at));
        self.helper_kind = Resource::Sampler;
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                biased;
                _=self.child.as_mut().unwrap().wait()=>return Err(Fault::Exited),
                _=interval.tick()=>{}
            }
            self.check_alive()?;
            let pid = self
                .child
                .as_ref()
                .and_then(Child::id)
                .ok_or(Fault::Exited)?;
            let mut cmd = self.command(Path::new("/usr/bin/nettop"));
            cmd.args([
                "-n",
                "-P",
                "-p",
                &pid.to_string(),
                "-L",
                "1",
                "-x",
                "-J",
                "bytes_in,bytes_out",
            ]);
            let sample = self.sample(cmd, pid, Duration::from_secs(2)).await?;
            self.check_alive()?;
            self.report(Event::Sample(crate::observations::now(), sample));
        }
    }

    async fn start_proxy(
        &mut self,
        exe: &Path,
        snapshot: &Path,
        endpoint: config::ProxyEndpoint,
        deadline: Instant,
    ) -> Result<(), Fault> {
        // A successful connection is positive evidence of a listener before
        // spawn. Refusal is transient, so the owned-child probe still decides readiness.
        self.report(Event::Acquired(Resource::Probe));
        let occupancy = timeout(PREFLIGHT, TcpStream::connect(endpoint.address)).await;
        self.report(Event::Released(Resource::Probe));
        match occupancy {
            Ok(Ok(_)) => return Err(Fault::ProxyPortOccupied),
            Ok(Err(error)) if error.kind() == io::ErrorKind::ConnectionRefused => {}
            _ => return Err(Fault::EndpointConflict),
        }
        let mut cmd = self.command(exe);
        cmd.args(["run", "-config"]).arg(snapshot);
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
        let result = match timeout_at(deadline, self.probe(endpoint, deadline)).await {
            Ok(result) => result,
            Err(_) if self.helper.is_some() => Err(Fault::EndpointConflict),
            Err(_) => Err(Fault::ReadinessTimeout),
        };
        self.report(Event::Released(Resource::Probe));
        self.check_alive()?;
        if matches!(
            result,
            Err(Fault::ReadinessTimeout | Fault::ReadinessRejected)
        ) {
            // Socket EOF can precede the child becoming waitable. Confirm an
            // exit within the readiness budget before preferring that diagnosis.
            let settle_by = deadline.min(Instant::now() + PROBE_EXIT_GRACE);
            if matches!(
                timeout_at(settle_by, self.child.as_mut().unwrap().wait()).await,
                Ok(Ok(_))
            ) {
                return Err(Fault::Exited);
            }
        }
        result
    }

    async fn sample(
        &mut self,
        cmd: Command,
        pid: u32,
        limit: Duration,
    ) -> Result<Option<moth_core::observations::Bytes>, Fault> {
        let sample = timeout(limit, self.helper(cmd, true, Fault::Validation))
            .await
            .ok()
            .and_then(Result::ok)
            .and_then(|output| crate::observations::parse_sample(&output, pid));
        self.release_helper().await.map_err(|_| Fault::Cleanup)?;
        Ok(sample)
    }
    fn check_alive(&mut self) -> Result<(), Fault> {
        match self.child.as_mut().unwrap().try_wait() {
            Ok(None) => Ok(()),
            _ => Err(Fault::Exited),
        }
    }

    async fn probe(
        &mut self,
        proxy: config::ProxyEndpoint,
        deadline: Instant,
    ) -> Result<(), Fault> {
        let endpoint = proxy.address;
        let mut stream = loop {
            self.check_alive()?;
            match TcpStream::connect(endpoint).await {
                Ok(stream) => break stream,
                Err(_) => sleep(Duration::from_millis(40)).await,
            }
        };
        let local = stream.local_addr().map_err(|_| Fault::ReadinessTimeout)?;
        // HTTP rejects the challenge and closes the connection, so attribute the
        // established socket before sending it. SOCKS keeps its negotiated socket open.
        if proxy.protocol == moth_core::observations::Protocol::Http {
            self.attribute(endpoint, local, deadline).await?;
            stream
                .write_all(b"OPTIONS * HTTP/1.1\r\nHost: localhost\r\n\r\n")
                .await
                .map_err(|_| Fault::ReadinessRejected)?;
            let mut response = String::new();
            stream
                .take(1024)
                .read_to_string(&mut response)
                .await
                .map_err(|_| Fault::ReadinessRejected)?;
            let headers = response
                .strip_prefix("HTTP/1.1 400 Bad Request\r\n")
                .and_then(|s| s.strip_suffix("\r\n\r\n"))
                .ok_or(Fault::ReadinessRejected)?;
            let mut fields: Vec<_> = headers.split("\r\n").collect();
            fields.sort_unstable();
            return if fields
                == [
                    "Connection: close",
                    "Content-Length: 0",
                    "Proxy-Connection: close",
                ] {
                Ok(())
            } else {
                Err(Fault::ReadinessRejected)
            };
        }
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
        self.attribute(endpoint, local, deadline).await
    }

    async fn attribute(
        &mut self,
        endpoint: SocketAddr,
        local: SocketAddr,
        deadline: Instant,
    ) -> Result<(), Fault> {
        self.check_alive()?;
        let pid = self
            .child
            .as_ref()
            .and_then(Child::id)
            .ok_or(Fault::Exited)?;
        let mut inspect = self.command(Path::new("/usr/sbin/lsof"));
        inspect.args(["-nP", "-a", "-p", &pid.to_string(), "-iTCP", "-FnT"]);
        self.inspect_ownership(inspect, endpoint, local, deadline)
            .await?;
        self.effects.budget_until(deadline, Fault::ReadinessTimeout);
        Ok(())
    }

    async fn inspect_ownership(
        &mut self,
        inspect: Command,
        endpoint: SocketAddr,
        local: SocketAddr,
        deadline: Instant,
    ) -> Result<(), Fault> {
        self.effects.budget_until(deadline, Fault::EndpointConflict);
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

    async fn release_helper(&mut self) -> io::Result<()> {
        if let Some(helper) = self.helper.as_mut() {
            if helper.try_wait()?.is_none() {
                helper.start_kill()?;
            }
            timeout(GRACE, helper.wait()).await??;
            self.helper = None;
            self.report(Event::Released(self.helper_kind));
        }
        Ok(())
    }
    async fn cleanup(&mut self) -> io::Result<()> {
        // Dropping the startup future closes any probe socket and helper reader.
        self.report(Event::Released(Resource::Probe));
        self.release_helper().await?;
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
    use moth_core::controller::Controller;
    use tokio::sync::oneshot;

    #[tokio::test]
    async fn pending_ownership_inspection_settles_on_down_or_deadline() {
        for cancel in [true, false] {
            let (settled, finished) = oneshot::channel();
            let (started, entered) = oneshot::channel();
            let mut signals = Some((settled, started));
            let controller = Controller::with_runner(move |_, effects| {
                let (settled, started) = signals.take().unwrap();
                async move {
                    let mut stop = effects.stop.clone();
                    let mut session = Session {
                        effects,
                        directory: "/".into(),
                        file: None,
                        helper: None,
                        helper_kind: Resource::Helper,
                        child: None,
                    };
                    let budget = if cancel {
                        Duration::from_secs(5)
                    } else {
                        Duration::from_millis(50)
                    };
                    let deadline = Instant::now() + budget;
                    session
                        .effects
                        .budget_until(deadline, Fault::ReadinessTimeout);
                    session.report(Event::Acquired(Resource::Probe));
                    let mut inspect = session.command(Path::new("/bin/sleep"));
                    inspect.arg("30");
                    {
                        let inspection = session.inspect_ownership(
                            inspect,
                            "127.0.0.1:1080".parse().unwrap(),
                            "127.0.0.1:1081".parse().unwrap(),
                            deadline,
                        );
                        tokio::pin!(inspection);
                        // First poll acquires the helper and blocks on its output.
                        std::future::poll_fn(|cx| {
                            assert!(inspection.as_mut().poll(cx).is_pending());
                            std::task::Poll::Ready(())
                        })
                        .await;
                        started.send(()).unwrap();
                        tokio::select! {
                            biased;
                            _ = stop.changed() => {}
                            result = inspection => panic!("slow inspection completed unexpectedly: {result:?}"),
                        }
                    }
                    assert!(session.helper.is_some());
                    session.cleanup().await.unwrap();
                    assert!(session.helper.is_none());
                    settled.send(()).unwrap();
                }
            });
            let up = controller.start(Input::new(vec![], "/".into()));
            timeout(Duration::from_secs(2), entered)
                .await
                .unwrap()
                .unwrap();
            if cancel {
                let down = controller.stop();
                assert_eq!(up.await.unwrap(), Err(Fault::Cancelled));
                assert!(down.await.unwrap().unwrap().owned.is_empty());
            } else {
                assert_eq!(up.await.unwrap(), Err(Fault::EndpointConflict));
            }
            timeout(Duration::from_secs(2), finished)
                .await
                .unwrap()
                .unwrap();
            assert!(controller.stop().await.unwrap().unwrap().owned.is_empty());
        }
    }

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
                    helper_kind: Resource::Helper,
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

#[cfg(test)]
mod sampler_tests {
    use super::*;
    use moth_core::controller::Controller;
    use tokio::sync::oneshot;
    #[tokio::test]
    async fn timeout_and_stop_reap_the_sample_helper() {
        for cancel in [true, false] {
            let (done, finished) = oneshot::channel();
            let mut report = Some(done);
            let c = Controller::with_runner(move |_, effects| {
                let done = report.take().unwrap();
                async move {
                    let mut stop = effects.stop.clone();
                    let mut session = Session {
                        effects,
                        directory: "/".into(),
                        child: None,
                        file: None,
                        helper: None,
                        helper_kind: Resource::Sampler,
                    };
                    session.report(Event::Spawned);
                    session.report(Event::Ready(Duration::ZERO));
                    let mut cmd = session.command(Path::new("/bin/sleep"));
                    cmd.arg("30");
                    tokio::select! {
                        result=session.sample(cmd,1,if cancel{Duration::from_secs(10)}else{Duration::from_millis(30)})=>assert!(result.unwrap().is_none()),
                        _=stop.changed()=>{}
                    }
                    session.release_helper().await.unwrap();
                    assert!(session.helper.is_none());
                    done.send(()).unwrap();
                    if !cancel {
                        stop.changed().await.unwrap();
                    }
                    session.report(Event::Released(Resource::Child));
                }
            });
            c.start(Input::new(vec![], "/".into()))
                .await
                .unwrap()
                .unwrap();
            if cancel {
                timeout(Duration::from_secs(2), async {
                    while !c.status().owned.contains(&Resource::Sampler) {
                        tokio::task::yield_now().await;
                    }
                })
                .await
                .unwrap();
                let down = c.stop();
                finished.await.unwrap();
                assert!(down.await.unwrap().unwrap().owned.is_empty());
            } else {
                finished.await.unwrap();
                assert_eq!(c.status().phase, Phase::Connected);
                assert!(c.stop().await.unwrap().unwrap().owned.is_empty());
            }
        }
    }
}

#[cfg(test)]
mod gated_tests;
