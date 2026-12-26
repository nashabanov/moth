//! Each admitted tunnel gets an ordinary-user worker with a private lifetime
//! socket. On daemon death the kernel closes the socket and the worker still
//! owns, reaps and releases the engine before acknowledging the helper lease.
use moth_core::{
    controller::{Controller, Effects},
    lifecycle::{Event, Fault, Input, Resource},
};
use moth_transport::{ipc, tunnel::Lease};
use std::{
    io,
    os::{fd::AsFd, unix::net::UnixStream as StdStream},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixStream,
    time::{sleep, timeout},
};

const BUDGET: Duration = Duration::from_secs(30);

pub(super) async fn run(input: Input, effects: Effects) {
    let Ok(exe) = std::env::current_exe() else {
        effects.report(Event::Failure(Fault::Spawn));
        return;
    };
    let mut command = tokio::process::Command::new(exe);
    command.arg("__tunnel-worker");
    run_with(
        input,
        effects,
        command,
        moth_transport::tunnel::confirm_idle,
    )
    .await
}
async fn run_with<F: Future<Output = io::Result<()>>>(
    input: Input,
    effects: Effects,
    mut command: tokio::process::Command,
    idle: impl Fn() -> F,
) {
    let mut stop = effects.stop.clone();
    effects.budget(BUDGET, Fault::ReadinessTimeout);
    let Ok(dir) = moth_xray::tunnel_probe_directory() else {
        effects.report(Event::Failure(Fault::Spawn));
        return;
    };
    let Ok(probe) = Probe::open(dir.path()) else {
        effects.report(Event::Failure(Fault::Spawn));
        return;
    };
    command.current_dir(dir.path());
    let Ok((mut channel, child)) = super::worker::Worker::spawn(command) else {
        effects.report(Event::Failure(Fault::Spawn));
        return;
    };
    let _ = dir.keep();
    effects.report(Event::Acquired(Resource::Helper));
    let submitted = matches!(
        timeout(
            Duration::from_secs(3),
            ipc::send_tunnel_input(&mut channel, input)
        )
        .await,
        Ok(Ok(()))
    );
    if !submitted {
        effects.report(Event::Failure(Fault::InvalidConfig));
        let _ = channel.shutdown().await;
    }
    let mut ready = false;
    let drained = loop {
        tokio::select! {
            result=channel.read_u8() => match result {
                Ok(b'R') if !ready => {
                    ready = true;
                    effects.report(Event::Spawned);
                    effects.report(Event::Ready(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default()));
                }
                Ok(b'D') => break true,
                Ok(b'C') => effects.report(Event::CleanupFailed),
                Ok(code @ (66 | 69..=73 | 75 | 76 | 78..=80)) => effects.report(Event::Failure(worker_fault(code))),
                _ => break false,
            },
            _=stop.changed()=>{ let _=channel.shutdown().await; }
        }
    };
    child.finish(drained, &effects).await;
    while probe.release().is_err() {
        effects.report(Event::CleanupFailed);
        if stop.changed().await.is_err() {
            return;
        }
    }
    if !drained {
        // The helper may still be reconciling EOF after the engine exits.
        while timeout(Duration::from_secs(3), async {
            while idle().await.is_err() {
                sleep(Duration::from_millis(80)).await;
            }
        })
        .await
        .is_err()
        {
            effects.report(Event::CleanupFailed);
            if stop.changed().await.is_err() {
                return;
            }
        }
    } else if ready {
        effects.report(Event::Released(Resource::Child));
    }
    effects.report(Event::Released(Resource::Helper));
}

// The daemon and worker pin the same private directory. Either survivor
// can remove the DNS socket after the packet group has stopped.
struct Probe(std::path::PathBuf, std::fs::File);
impl Probe {
    fn open(path: &std::path::Path) -> io::Result<Self> {
        if path.parent() != Some(std::path::Path::new("/private/tmp"))
            || !path
                .file_name()
                .is_some_and(|s| s.to_string_lossy().starts_with("moth-tun-"))
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(Self(path.into(), std::fs::File::open(path)?))
    }
    fn release(&self) -> io::Result<()> {
        use std::{
            fs,
            os::unix::fs::{FileTypeExt, MetadataExt},
        };
        let original = self.1.metadata()?;
        let current = match self.0.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            other => other?,
        };
        if (original.dev(), original.ino()) != (current.dev(), current.ino()) {
            return Err(io::Error::other("probe directory replaced"));
        }
        // Xray leaves an empty lock beside its Unix listener on SIGKILL.
        // Only remove an unlocked regular file in this pinned directory.
        use std::os::unix::fs::OpenOptionsExt;
        let lock_path = self.0.join("dns.lock");
        let lock = match fs::File::options()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&lock_path)
        {
            Ok(file) => {
                let meta = file.metadata()?;
                if !meta.is_file()
                    || meta.uid() != original.uid()
                    || meta.nlink() != 1
                    || meta.len() != 0
                {
                    return Err(io::Error::other("unexpected probe lock"));
                }
                file.try_lock().map_err(io::Error::other)?;
                Some(file)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        let path = self.0.join("dns");
        match path.symlink_metadata() {
            Ok(meta) if meta.file_type().is_socket() => fs::remove_file(path)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            _ => return Err(io::Error::other("unexpected probe entry")),
        }
        if let Some(file) = lock {
            let meta = file.metadata()?;
            let entry = lock_path.symlink_metadata()?;
            if (entry.dev(), entry.ino()) != (meta.dev(), meta.ino()) {
                return Err(io::Error::other("probe lock replaced"));
            }
            fs::remove_file(lock_path)?;
        }
        fs::remove_dir(&self.0)
    }
}

/// Invoked only by the user daemon. The worker never inherits a utun and never
/// reads configuration from its command line or environment.
pub async fn worker() -> u8 {
    // SAFETY: geteuid reads process credentials.
    if unsafe { libc::geteuid() } == 0 {
        return 77;
    }
    let Ok(fd) = std::io::stdin().as_fd().try_clone_to_owned() else {
        return 78;
    };
    let socket = StdStream::from(fd);
    if socket.set_nonblocking(true).is_err() {
        return 78;
    }
    let Ok(mut parent) = UnixStream::from_std(socket) else {
        return 78;
    };
    let Ok(Ok(input)) = timeout(
        Duration::from_secs(3),
        ipc::receive_tunnel_input(&mut parent),
    )
    .await
    else {
        return 78;
    };
    let Ok(probe) = std::env::current_dir().and_then(|path| Probe::open(&path)) else {
        return 78;
    };
    let lease = std::sync::Arc::new(std::sync::Mutex::new(None));
    let worker_lease = lease.clone();
    let (notify, watch) = tokio::sync::oneshot::channel();
    let mut notify = Some(notify);
    let resolver = input.tunnel_dns;
    let (commit_tx, commit_rx) = tokio::sync::oneshot::channel();
    let mut commit_tx = Some(commit_tx);
    let controller = Controller::with_runner(move |input, effects| {
        let lease = worker_lease.clone();
        let notify = notify.take();
        let commit_tx = commit_tx.take();
        moth_xray::run_tunnel(
            input,
            effects,
            async move {
                let (session, fd) = Lease::acquire().await?;
                let monitor = session.monitor().map_err(|_| Fault::Cleanup);
                *lease.lock().expect("tunnel lease") = Some(session);
                notify
                    .ok_or(Fault::Conflict)?
                    .send(monitor?)
                    .map_err(|_| Fault::Cancelled)?;
                Ok(fd)
            },
            move |server| async move {
                let (ack, result) = tokio::sync::oneshot::channel();
                commit_tx
                    .ok_or(Fault::Conflict)?
                    .send((server, ack))
                    .map_err(|_| Fault::TunnelHelperLost)?;
                result.await.map_err(|_| Fault::TunnelHelperLost)?
            },
        )
    });
    let start = controller.start(input);
    let lost = async {
        if let Ok(mut monitor) = watch.await {
            tokio::select! {
                _ = monitor.lost() => return,
                request = commit_rx => if let Ok((server, ack)) = request {
                    let result = monitor.commit(resolver, server).await;
                    let failed = result.is_err();
                    let _ = ack.send(result);
                    // The runner owns the commit failure and will drain the lease.
                    if failed { std::future::pending::<()>().await; }
                },
            }
            monitor.lost().await;
        } else {
            std::future::pending::<()>().await;
        }
    };
    tokio::pin!(lost);
    let mut state = controller.watch_status();
    let result = tokio::select! {
        result=start=>result.unwrap_or(Err(Fault::ControllerClosed)),
        _=parent.read_u8()=>Err(Fault::Cancelled),
        _=&mut lost=>Err(Fault::TunnelHelperLost),
    };
    let was_ready = result.is_ok() && parent.write_all(b"R").await.is_ok();
    let result: Result<(), Fault> = match result {
        Ok(_) if was_ready => {
            tokio::select! {
                _=parent.read_u8()=>Err(Fault::Cancelled),
                _=&mut lost=>Err(Fault::TunnelHelperLost),
                status=state.wait_for(|s| s.phase != moth_core::lifecycle::Phase::Connected) =>
                    Err(status.ok().and_then(|s| s.failure).unwrap_or(Fault::Exited)),
            }
        }
        Ok(_) => Err(Fault::Cancelled),
        Err(fault) => Err(fault),
    };
    let exit = worker_exit(result);
    if exit != 0 {
        let _ = parent.write_all(&[exit]).await;
    }
    loop {
        if matches!(controller.stop().await, Ok(Ok(_))) {
            break;
        }
        let _ = parent.write_all(b"C").await;
        sleep(Duration::from_millis(250)).await;
    }
    let held = lease.lock().expect("tunnel lease").take();
    if let Some(mut lease) = held {
        while lease.release().await.is_err() {
            let _ = parent.write_all(b"C").await;
            sleep(Duration::from_millis(250)).await;
        }
    }
    let _ = probe.release();
    let _ = parent.write_all(b"D").await;
    exit
}

fn worker_fault(code: u8) -> Fault {
    match code {
        66 => Fault::MissingBinary,
        76 => Fault::UnsupportedVersion,
        78 => Fault::Validation,
        75 => Fault::Conflict,
        79 => Fault::TunnelOuterPath,
        80 => Fault::TunnelNetworkCommit,
        69 => Fault::TunnelForwardingUnverified,
        71 => Fault::Exited,
        72 => Fault::TunnelHelperLost,
        73 => Fault::TunnelAttachmentTimeout,
        _ => Fault::Spawn,
    }
}

fn worker_exit(result: Result<(), Fault>) -> u8 {
    match result {
        Err(Fault::MissingBinary) => 66,
        Err(Fault::UnsupportedVersion) => 76,
        Err(Fault::Conflict) => 75,
        Err(Fault::Validation | Fault::InvalidConfig) => 78,
        Err(Fault::TunnelOuterPath) => 79,
        Err(Fault::TunnelNetworkCommit) => 80,
        Err(Fault::TunnelForwardingUnverified) => 69,
        Err(Fault::Exited) => 71,
        Err(Fault::TunnelHelperLost) => 72,
        Err(Fault::TunnelAttachmentTimeout | Fault::DiscoveryTimeout) => 73,
        Err(Fault::Cancelled) => 0,
        _ => 70,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn early_failure_preserves_the_worker_exit_reason() {
        for cause in [
            Fault::Exited,
            Fault::TunnelHelperLost,
            Fault::TunnelForwardingUnverified,
        ] {
            assert_eq!(worker_fault(worker_exit(Err(cause))), cause);
        }
    }
}

#[tokio::test]
async fn tunnel_worker_loss_cannot_leave_live_descriptor() {
    let dir = tempfile::tempdir().unwrap();
    let file = std::fs::File::create(dir.path().join("holder")).unwrap();
    let cwd = dir.path().to_owned();
    let controller = Controller::with_runner(move |input, effects| {
        let cwd = cwd.clone();
        async move {
            let mut command = tokio::process::Command::new("/usr/bin/python3");
            command.env("FIXTURE", cwd).args([
                "-c",
                r#"
import fcntl, os, signal, socket, subprocess
dns=socket.socket(socket.AF_UNIX)
dns.bind(os.path.join(os.getcwd(),"dns"))
lock=open("dns.lock","w")
fcntl.flock(lock,fcntl.LOCK_EX)
open(os.path.join(os.environ["FIXTURE"],"probe"),"w").write(os.getcwd())
peer=socket.socket(fileno=0)
peer.settimeout(3)
n=int.from_bytes(peer.recv(4,socket.MSG_WAITALL),"big")
peer.recv(n,socket.MSG_WAITALL)
peer.recv(1)
f=open(os.path.join(os.environ["FIXTURE"],"holder"),"r")
fcntl.flock(f,fcntl.LOCK_EX)
subprocess.Popen(["/bin/sleep","4"],stdin=f,close_fds=True)
peer.sendall(b"R")
peer.recv(1)
os.kill(os.getpid(),signal.SIGKILL)
"#,
            ]);
            run_with(input, effects, command, || async { Ok(()) }).await;
        }
    });
    let mut input = Input::new(vec![1], "/".into());
    input.name = Some("test".into());
    input.profile = Some(moth_core::lifecycle::ProfileRef {
        id: uuid::Uuid::new_v4(),
        revision: 1,
    });
    controller.start(input).await.unwrap().unwrap();
    assert!(matches!(
        file.try_lock(),
        Err(std::fs::TryLockError::WouldBlock)
    ));
    let stop = timeout(Duration::from_secs(2), controller.stop())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(stop.owned.is_empty());
    assert!(
        !std::path::Path::new(&std::fs::read_to_string(dir.path().join("probe")).unwrap()).exists()
    );
    file.try_lock()
        .expect("engine descriptor survived shutdown");
}

#[tokio::test]
async fn early_worker_loss_without_descendants_settles() {
    let c = Controller::with_runner(|input, effects| async move {
        run_with(
            input,
            effects,
            tokio::process::Command::new("/usr/bin/false"),
            || async { Ok(()) },
        )
        .await;
    });
    let outcome = timeout(
        Duration::from_secs(3),
        c.start(Input::new(vec![1], "/".into())),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(outcome.is_err());
    assert!(c.status().owned.is_empty());
}

#[test]
fn release_removes_only_unlocked_private_dns_artifacts() {
    let dir = moth_xray::tunnel_probe_directory().unwrap();
    let probe = Probe::open(dir.path()).unwrap();
    let path = dir.path().join("dns.lock");
    let other = dir.path().join("other");
    std::fs::write(&other, b"preserve").unwrap();
    std::os::unix::fs::symlink(&other, &path).unwrap();
    assert!(probe.release().is_err());
    assert!(path.is_symlink());
    assert_eq!(std::fs::read(&other).unwrap(), b"preserve");
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_file(&other).unwrap();
    let file = std::fs::File::create(&path).unwrap();
    file.lock().unwrap();
    assert!(probe.release().is_err());
    assert!(path.exists());
    // A concurrent test can fork while this descriptor is open. Release the
    // fixture lock explicitly instead of waiting for the child to exec.
    file.unlock().unwrap();
    drop(file);
    probe.release().unwrap();
    assert!(!dir.path().exists());
}
