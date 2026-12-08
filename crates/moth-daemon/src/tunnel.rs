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
    let status = loop {
        tokio::select! {
            result=child.wait()=>break result,
            result=channel.read_u8(), if reading => match result {
                Ok(b'C') => effects.report(Event::CleanupFailed),
                _ => reading=false,
            },
            _=stop.changed()=>{ let _=channel.shutdown().await; }
        }
    };
    effects.report(Event::Released(Resource::Helper));
    let fault = match status.ok().and_then(|s| s.code()) {
        Some(0) => return,
        Some(66) => Fault::MissingBinary,
        Some(76) => Fault::UnsupportedVersion,
        Some(78) => Fault::Validation,
        Some(75) => Fault::Conflict,
        Some(69) => Fault::TunnelForwardingUnverified,
        Some(71) => Fault::Exited,
        Some(72) => Fault::TunnelHelperLost,
        Some(73) => Fault::TunnelAttachmentTimeout,
        _ => Fault::Spawn,
    };
    effects.report(Event::Failure(fault));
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
    let controller = Controller::with_runner(move |input, effects| {
        let lease = worker_lease.clone();
        let notify = notify.take();
        moth_xray::run_tunnel(input, effects, async move {
            let (session, fd) = Lease::acquire().await?;
            let monitor = session.monitor().map_err(|_| Fault::Cleanup);
            *lease.lock().expect("tunnel lease") = Some(session);
            notify
                .ok_or(Fault::Conflict)?
                .send(monitor?)
                .map_err(|_| Fault::Cancelled)?;
            Ok(fd)
        })
    });
    let start = controller.start(input);
    let lost = async {
        if let Ok(mut monitor) = watch.await {
            let _ = monitor.read_u8().await;
        } else {
            std::future::pending::<()>().await;
        }
    };
    let result = tokio::select! {
        result=start=>result.unwrap_or(Err(Fault::ControllerClosed)),
        _=parent.read_u8()=>Err(Fault::Cancelled),
        _=lost=>Err(Fault::TunnelHelperLost),
    };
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
    match result {
        Err(Fault::MissingBinary) => 66,
        Err(Fault::UnsupportedVersion) => 76,
        Err(Fault::Conflict) => 75,
        Err(Fault::Validation | Fault::InvalidConfig) => 78,
        Err(Fault::TunnelForwardingUnverified) => 69,
        Err(Fault::Exited) => 71,
        Err(Fault::TunnelHelperLost) => 72,
        Err(Fault::TunnelAttachmentTimeout | Fault::DiscoveryTimeout) => 73,
        Err(Fault::Cancelled) => 0,
        _ => 70,
    }
}
