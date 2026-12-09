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
    os::{
        fd::{AsFd, OwnedFd},
        unix::net::UnixStream as StdStream,
    },
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixStream,
    time::{sleep, timeout},
};

fn pair() -> io::Result<(UnixStream, OwnedFd)> {
    let (parent, worker) = StdStream::pair()?;
    parent.set_nonblocking(true)?;
    Ok((UnixStream::from_std(parent)?, worker.into()))
}

const BUDGET: Duration = Duration::from_secs(30);

pub(super) async fn run(input: Input, effects: Effects) {
    let mut stop = effects.stop.clone();
    effects.budget(BUDGET, Fault::ReadinessTimeout);
    let launch = || -> io::Result<_> {
        let (channel, worker) = pair()?;
        let child = tokio::process::Command::new(std::env::current_exe()?)
            .arg("__tunnel-worker")
            .stdin(Stdio::from(worker))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok((channel, child))
    };
    let Ok((mut channel, mut child)) = launch() else {
        effects.report(Event::Failure(Fault::Spawn));
        return;
    };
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
    let mut reading = true;
    let mut ready = false;
    let status = loop {
        tokio::select! {
            result=child.wait()=>break result,
            result=channel.read_u8(), if reading => match result {
                Ok(b'R') if !ready => {
                    ready = true;
                    effects.report(Event::Spawned);
                    effects.report(Event::Ready(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default()));
                }
                Ok(code @ (66 | 69..=73 | 75 | 76 | 78..=80)) => effects.report(Event::Failure(worker_fault(code))),
                Ok(b'C') => effects.report(Event::CleanupFailed),
                _ => reading=false,
            },
            _=stop.changed()=>{ let _=channel.shutdown().await; }
        }
    };
    match status
        .ok()
        .and_then(|s| s.code())
        .and_then(|c| u8::try_from(c).ok())
    {
        Some(0) => (),
        Some(code) => effects.report(Event::Failure(worker_fault(code))),
        None => effects.report(Event::Failure(Fault::Spawn)),
    }
    if ready {
        effects.report(Event::Released(Resource::Child));
    }
    effects.report(Event::Released(Resource::Helper));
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
    if was_ready && exit != 0 {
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
