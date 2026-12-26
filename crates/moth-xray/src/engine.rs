use crate::config;
use moth_core::{controller::Effects, lifecycle::*};
use std::{
    fs::OpenOptions,
    io::{self, Write},
    net::SocketAddr,
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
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
    resolve_xray(
        std::env::var_os("PATH").as_deref(),
        option_env!("MOTH_PACKAGE_XRAY").map(Path::new),
    )
}

fn resolve_xray(
    paths: Option<&std::ffi::OsStr>,
    packaged: Option<&Path>,
) -> Result<PathBuf, Fault> {
    paths
        .into_iter()
        .flat_map(std::env::split_paths)
        .map(|dir| dir.join("xray"))
        .chain(packaged.filter(|p| p.is_absolute()).map(Path::to_owned))
        .find_map(|p| {
            let m = p.metadata().ok()?;
            (m.is_file() && m.permissions().mode() & 0o111 != 0)
                .then(|| p.canonicalize().ok())
                .flatten()
        })
        .ok_or(Fault::MissingBinary)
}

struct Session {
    stderr: Option<tokio::task::JoinHandle<EngineMessages>>,
    effects: Effects,
    directory: PathBuf,
    file: Option<(PathBuf, std::fs::File)>,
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
    let mut session = Session::new(effects, input.directory.clone());
    let result = tokio::select! {
        biased;
        _=stop.changed()=>Ok(()),
        result=session.serve(input,gate,resolve_executable)=>result,
    };
    session.finish(result, stop).await;
}

fn engine_command(directory: &Path, path: &Path) -> Command {
    let mut c = Command::new(path);
    c.current_dir(directory)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    c
}

/// The daemon keeps explicit HTTPS checks local to the admitted generation.
pub fn install_checker(input: &Input, effects: &Effects) -> Result<(), Fault> {
    let client = crate::observations::http_client(config::proxy_endpoint(&input.bytes)?);
    effects.set_checker(move |origin| crate::observations::check(client.clone(), origin));
    Ok(())
}

impl Session {
    fn new(effects: Effects, directory: PathBuf) -> Self {
        Self {
            stderr: None,
            effects,
            directory,
            file: None,
            helper: None,
            helper_kind: Resource::Helper,
            child: None,
        }
    }

    async fn finish(
        &mut self,
        result: Result<(), Fault>,
        mut stop: tokio::sync::watch::Receiver<u64>,
    ) {
        if let Err(error) = result {
            self.report(Event::Failure(error));
        }
        self.report(Event::Releasing);
        loop {
            if self.cleanup().await.is_ok() {
                break;
            }
            self.report(Event::CleanupFailed);
            if stop.changed().await.is_err() {
                break;
            }
        }
    }

    fn command(&self, path: &Path) -> Command {
        engine_command(&self.directory, path)
    }

    fn report(&self, event: Event) {
        self.effects.report(event);
    }
    fn snapshot(&mut self, bytes: &[u8]) -> Result<PathBuf, Fault> {
        // The daemon pins the same inode so it can recover the snapshot if
        // this worker exits abruptly. Never trust a pathname alone.
        if let Some(path) = std::env::var_os("MOTH_WORKER_SNAPSHOT") {
            use std::os::fd::AsFd;
            let path = PathBuf::from(path);
            let mut file = std::fs::File::from(
                std::io::stdout()
                    .as_fd()
                    .try_clone_to_owned()
                    .map_err(|_| Fault::InvalidConfig)?,
            );
            let original = file.metadata().map_err(|_| Fault::InvalidConfig)?;
            let entry = path.symlink_metadata().map_err(|_| Fault::InvalidConfig)?;
            if !entry.is_file()
                || (entry.dev(), entry.ino()) != (original.dev(), original.ino())
                || original.len() != 0
            {
                return Err(Fault::InvalidConfig);
            }
            self.report(Event::Acquired(Resource::Snapshot));
            let result = file.write_all(bytes);
            self.file = Some((path.clone(), file));
            result.map_err(|_| Fault::InvalidConfig)?;
            return Ok(path);
        }
        let mut options = OpenOptions::new();
        options.write(true).create_new(true).mode(0o600);
        let (path, file) = loop {
            let id = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("moth-config-{}-{id}.json", std::process::id()));
            match options.open(&path) {
                Ok(file) => break (path, file),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(_) => return Err(Fault::InvalidConfig),
            }
        };
        let (_, file) = self.file.insert((path.clone(), file));
        self.effects.report(Event::Acquired(Resource::Snapshot));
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

    async fn preflight(&mut self, exe: &Path, bytes: &[u8]) -> Result<PathBuf, Fault> {
        self.effects.budget(PREFLIGHT, Fault::UnsupportedVersion);
        let mut version = self.command(exe);
        version.arg("version");
        let version_output = self
            .helper(version, true, Fault::UnsupportedVersion)
            .await?;
        if !std::str::from_utf8(&version_output)
            .ok()
            .is_some_and(|v| v.split_ascii_whitespace().take(2).eq(["Xray", "26.11.9"]))
        {
            return Err(Fault::UnsupportedVersion);
        }
        self.effects.budget(PREFLIGHT, Fault::Validation);
        let snapshot = self.snapshot(bytes)?;
        let mut validate = self.command(exe);
        validate.args(["run", "-test", "-config"]).arg(&snapshot);
        self.helper(validate, false, Fault::Validation).await?;
        Ok(snapshot)
    }

    async fn serve(
        &mut self,
        input: Input,
        gate: Option<Gate>,
        resolve_executable: impl FnOnce() -> Result<PathBuf, Fault>,
    ) -> Result<(), Fault> {
        let endpoint = config::proxy_endpoint(&input.bytes)?;
        let exe = resolve_executable()?;
        let snapshot = self.preflight(&exe, &input.bytes).await?;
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
        // Xray has consumed the config. A reboot can bypass all shutdown hooks.
        self.release_snapshot().map_err(|_| Fault::Cleanup)?;
        let at = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_err(|_| Fault::ReadinessTimeout)?;
        let client = crate::observations::http_client(endpoint);
        self.effects
            .set_checker(move |origin| crate::observations::check(client.clone(), origin));
        self.report(Event::Protocol(endpoint.protocol));
        self.report(Event::Listener(endpoint.address));
        self.report(Event::Ready(at));
        let _ = self.child.as_mut().expect("owned ready child").wait().await;
        Err(Fault::Exited)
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
        cmd.args(["run", "-config"])
            .arg(snapshot)
            .stderr(Stdio::piped());
        self.report(Event::Acquired(Resource::Spawn));
        match spawn_packet_process(cmd, None) {
            Ok(mut child) => {
                self.stderr = child
                    .stderr
                    .take()
                    .map(|pipe| tokio::spawn(classify_stderr(pipe)));
                self.child = Some(child);
            }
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
        loop {
            let mut inspect = self.command(Path::new("/usr/sbin/lsof"));
            inspect.args(["-nP", "-a", "-p", &pid.to_string(), "-iTCP", "-FnT"]);
            if self
                .inspect_ownership(inspect, endpoint, local, deadline)
                .await?
            {
                break;
            }
            // connect() can finish before the listener has accepted this socket.
            // Keep the same connection and deadline while waiting for both records.
            let retry = Instant::now() + Duration::from_millis(40);
            if retry >= deadline {
                return Err(Fault::EndpointConflict);
            }
            tokio::time::sleep_until(retry).await;
            self.check_alive()?;
        }
        self.effects.budget_until(deadline, Fault::ReadinessTimeout);
        Ok(())
    }

    async fn inspect_ownership(
        &mut self,
        inspect: Command,
        endpoint: SocketAddr,
        local: SocketAddr,
        deadline: Instant,
    ) -> Result<bool, Fault> {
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
        if !owns(&listener, "TST=LISTEN") {
            return Err(Fault::EndpointConflict);
        }
        Ok(owns(&connection, "TST=ESTABLISHED"))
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
        if let Some(mut reader) = self.stderr.take() {
            match timeout(Duration::from_millis(100), &mut reader).await {
                Ok(Ok(messages)) => {
                    if messages.refused {
                        self.report(Event::EngineRefusedConnection);
                    }
                    if messages.bind_conflict {
                        self.report(Event::EngineBindConflict);
                    }
                }
                Ok(Err(_)) => {}
                Err(_) => {
                    reader.abort();
                    let _ = reader.await;
                }
            }
        }
        self.release_snapshot()
    }

    fn release_snapshot(&mut self) -> io::Result<()> {
        if let Some((path, file)) = &self.file {
            // Keep the original inode pinned until release. Never follow or
            // remove an observed replacement at the temporary pathname.
            let original = file.metadata()?;
            let release = std::fs::symlink_metadata(path).and_then(|entry| {
                if (entry.dev(), entry.ino()) != (original.dev(), original.ino()) {
                    return Err(io::Error::other("snapshot identity changed"));
                }
                std::fs::remove_file(path)
            });
            match release {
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

#[derive(Default)]
struct EngineMessages {
    refused: bool,
    bind_conflict: bool,
}

async fn classify_stderr(mut pipe: tokio::process::ChildStderr) -> EngineMessages {
    let mut found = EngineMessages::default();
    let mut chunk = [0u8; 4096];
    let mut line = Vec::with_capacity(512);
    let mut overflow = false;
    while let Ok(count) = pipe.read(&mut chunk).await {
        if count == 0 {
            break;
        }
        for &byte in &chunk[..count] {
            if byte == b'\n' {
                if !overflow && let Ok(text) = std::str::from_utf8(&line) {
                    found.refused |= text.contains("connection refused");
                    found.bind_conflict |= text.contains("address already in use");
                }
                line.clear();
                overflow = false;
            } else if line.len() < 512 {
                line.push(byte);
            } else {
                overflow = true;
            }
        }
    }
    found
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
                        stderr: None,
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
                    stderr: None,
                    effects,
                    directory: std::env::temp_dir(),
                    file: Some((path.clone(), std::fs::File::open(&path).unwrap())),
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
mod gated_tests;

/// Consume the command and its optional tunnel handle in a single spawn.
fn spawn_packet_process(
    mut command: Command,
    tunnel: Option<std::os::fd::OwnedFd>,
) -> io::Result<Child> {
    if let Some(fd) = tunnel {
        // Xray reads its config from a file. Map the connected handle to stdin
        // in the child so the parent's close-on-exec flag stays set throughout.
        command.stdin(Stdio::from(fd)).env("XRAY_TUN_FD", "0");
    }
    command.spawn()
}

#[cfg(all(test, target_os = "macos"))]
mod packet_launch_tests;

#[cfg(target_os = "macos")]
pub fn tunnel_probe_directory() -> io::Result<tempfile::TempDir> {
    let owner_only = std::fs::Permissions::from_mode(0o700);
    let directory = tempfile::Builder::new()
        .permissions(owner_only.clone())
        .prefix("moth-tun-")
        .tempdir_in("/private/tmp")?;
    // The detached daemon's 0177 umask strips owner search permission at mkdir.
    // Both Xray and the worker need it to reach the private DNS socket.
    std::fs::set_permissions(directory.path(), owner_only)?;
    Ok(directory)
}

/// The caller owns the authenticated helper connection and releases it after
/// this runner has reaped the packet process and its preflight children.
#[cfg(target_os = "macos")]
pub async fn run_tunnel<C: Future<Output = Result<(), Fault>>>(
    input: Input,
    effects: Effects,
    acquire: impl Future<Output = Result<std::os::fd::OwnedFd, Fault>>,
    commit: impl FnOnce(std::net::IpAddr) -> C,
) {
    let mut stop = effects.stop.clone();
    let mut session = Session::new(effects, input.directory.clone());
    let launch = async {
        let packet = config::tunnel::PacketConfig::new(&input)?;
        let exe = executable()?;
        let fault = Fault::TunnelForwardingUnverified;
        let (address, underlay) = timeout(PREFLIGHT, async {
            for address in
                tunnel_probe::lookup(&mut session, packet.server()?, Fault::TunnelOuterPath).await?
            {
                if let Ok(path) = tunnel_probe::route(&mut session, address, None).await {
                    return Ok((address, path));
                }
                session.release_helper().await.map_err(|_| Fault::Cleanup)?;
            }
            Err(Fault::TunnelOuterPath)
        })
        .await
        .map_err(|_| Fault::TunnelOuterPath)??;
        let probe = std::env::current_dir().map_err(|_| fault)?.join("dns");
        let bytes = packet.bind(&underlay.0, address, &probe, input.tunnel_dns)?;
        let path = session.preflight(&exe, &bytes).await?;
        session.effects.budget(PREFLIGHT, Fault::DiscoveryTimeout);
        let fd = acquire.await?;
        let paths = tunnel_probe::Paths {
            tunnel: tunnel_probe::tunnel_name(&fd)?,
            underlay,
            server: address,
            resolver: input.tunnel_dns,
        };
        let mut cmd = session.command(&exe);
        cmd.args(["run", "-config"]).arg(&path);
        session.report(Event::Acquired(Resource::Spawn));
        match spawn_packet_process(cmd, Some(fd)) {
            Ok(child) => session.child = Some(child),
            Err(_) => {
                session.report(Event::Released(Resource::Spawn));
                return Err(Fault::Spawn);
            }
        }
        session.report(Event::Spawned);
        let child = session.child.as_mut().expect("owned packet child");
        let pid = child
            .id()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or(Fault::Exited)?;
        let deadline = Instant::now() + PREFLIGHT;
        loop {
            if child.try_wait().map_err(|_| Fault::Exited)?.is_some() {
                return Err(Fault::Exited);
            }
            unsafe extern "C" {
                fn moth_packet_attached(pid: i32) -> i32;
            }
            // SAFETY: the C query consumes a scalar PID. The child handle keeps
            // this PID reserved until the child is observed to have exited.
            if unsafe { moth_packet_attached(pid) } == 1 {
                break;
            }
            if Instant::now() >= deadline {
                return Err(Fault::TunnelAttachmentTimeout);
            }
            sleep(Duration::from_millis(20)).await;
        }
        session.effects.budget(READINESS, Fault::TunnelOuterPath);
        timeout(PREFLIGHT, tunnel_probe::outer_dns(&probe))
            .await
            .map_err(|_| Fault::TunnelOuterPath)??;
        session.release_snapshot().map_err(|_| Fault::Cleanup)?;
        commit(address).await?;
        session.effects.budget(READINESS, fault);
        timeout(READINESS, async {
            loop {
                session.check_alive()?;
                if paths.check(&mut session).await.is_ok() {
                    break;
                }
                session.release_helper().await.map_err(|_| Fault::Cleanup)?;
                sleep(Duration::from_millis(100)).await;
            }
            paths.forwarding(&mut session).await?;
            paths.check(&mut session).await
        })
        .await
        .map_err(|_| fault)??;
        session.report(Event::Ready(
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_err(|_| fault)?,
        ));
        let mut next_forwarding = Instant::now() + Duration::from_secs(30);
        loop {
            let child = session.child.as_mut().expect("owned ready packet child");
            tokio::select! {
                _ = child.wait() => return Err(Fault::Exited),
                _ = sleep(Duration::from_secs(1)) => (),
            }
            paths.check(&mut session).await?;
            if Instant::now() >= next_forwarding {
                timeout(READINESS, paths.forwarding(&mut session))
                    .await
                    .map_err(|_| fault)??;
                next_forwarding = Instant::now() + Duration::from_secs(30);
            }
        }
    };
    let result = tokio::select! { biased; _=stop.changed()=>Ok(()), r=launch=>r };
    session.finish(result, stop).await;
}

#[cfg(target_os = "macos")]
mod tunnel_probe;
