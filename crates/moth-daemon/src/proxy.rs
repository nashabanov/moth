//! A private socket ties one proxy runner to its daemon. Only the worker owns
//! engine handles and the snapshot, so daemon death requests the same drain
//! as an explicit stop without rediscovering processes by name or PID.
use moth_core::{
    controller::{Controller, Effects},
    lifecycle::{Event, Fault, Input},
};
use moth_transport::ipc::{self, ProxyUpdate};
use std::{
    io,
    os::{
        fd::{AsFd, OwnedFd},
        unix::net::UnixStream as Socket,
    },
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixStream,
    process::{Child, Command},
    sync::{mpsc, oneshot},
    time::timeout,
};

type Gate = (oneshot::Sender<()>, oneshot::Receiver<()>);
const HANDSHAKE: Duration = Duration::from_secs(3);
const LAUNCH: u8 = 1;
const STOP: u8 = 2;

fn spawn() -> io::Result<(UnixStream, Child)> {
    let (parent, worker) = Socket::pair()?;
    parent.set_nonblocking(true)?;
    let parent = UnixStream::from_std(parent)?;
    let child = Command::new(std::env::current_exe()?)
        .arg("__proxy-worker")
        .stdin(Stdio::from(OwnedFd::from(worker)))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok((parent, child))
}

pub(super) async fn run(input: Input, effects: Effects, gate: Option<Gate>) {
    if let Err(fault) = moth_xray::install_checker(&input, &effects) {
        effects.report(Event::Failure(fault));
        return;
    }
    let Ok((mut channel, mut child)) = spawn() else {
        effects.report(Event::Failure(Fault::Spawn));
        return;
    };
    // The worker enforces the individual version, validation, gate and probe
    // deadlines. The outer budget also covers a stalled worker handshake.
    effects.budget(Duration::from_secs(33), Fault::ReadinessTimeout);
    let submitted = matches!(
        timeout(HANDSHAKE, ipc::send_proxy_input(&mut channel, input)).await,
        Ok(Ok(()))
    );
    let drained = submitted && supervise(channel, &effects, gate).await;
    if !drained {
        effects.report(Event::Failure(Fault::Exited));
    }
    // A timed-out drain stays outstanding. Never kill the only process
    // that can still reap the engine.
    if !matches!(child.wait().await, Ok(status) if status.success()) && drained {
        effects.report(Event::Failure(Fault::Exited));
    }
}

async fn supervise(channel: UnixStream, effects: &Effects, mut gate: Option<Gate>) -> bool {
    let (mut reader, mut writer) = channel.into_split();
    let mut stop = effects.stop.clone();
    let mut stopping = false;
    loop {
        // A stop can arrive in the middle of a length-prefixed event.
        // Keep the same read future until its frame is complete.
        let read = ipc::receive_proxy_update(&mut reader);
        tokio::pin!(read);
        let update = loop {
            tokio::select! {
                changed = stop.changed() => {
                    stopping = true;
                    if changed.is_err() || writer.write_u8(STOP).await.is_err() {
                        return false;
                    }
                }
                result = &mut read => break result,
            }
        };
        match update {
            Ok(ProxyUpdate::Preflight) if !stopping => {
                let allowed = if let Some((ready, permission)) = gate.take() {
                    ready.send(()).is_ok()
                        && tokio::select! {
                            biased;
                            _ = stop.changed() => false,
                            result = permission => result.is_ok(),
                        }
                } else {
                    true
                };
                stopping = !allowed;
                if writer
                    .write_u8(if allowed { LAUNCH } else { STOP })
                    .await
                    .is_err()
                {
                    return false;
                }
            }
            Ok(ProxyUpdate::Preflight) => (),
            Ok(ProxyUpdate::Event(event)) => effects.report(event),
            Ok(ProxyUpdate::Drained) => return true,
            Err(_) => return false,
        }
    }
}

pub async fn worker() -> u8 {
    let connect = || -> io::Result<UnixStream> {
        let socket = Socket::from(std::io::stdin().as_fd().try_clone_to_owned()?);
        socket.set_nonblocking(true)?;
        UnixStream::from_std(socket)
    };
    let Ok(mut parent) = connect() else { return 78 };
    let Ok(Ok(input)) = timeout(HANDSHAKE, ipc::receive_proxy_input(&mut parent)).await else {
        return 78;
    };
    let (ready, mut preflight) = oneshot::channel();
    let (allow, permission) = oneshot::channel();
    let mut gate = Some((ready, permission));
    let mut allow = Some(allow);
    let (events, mut updates) = mpsc::unbounded_channel();
    let mut sender = Some(events);
    let controller = Controller::with_runner(move |input, mut effects| {
        let events = sender.take().expect("one proxy generation");
        effects.observe_events(move |event| {
            let _ = events.send(event);
        });
        moth_xray::run(input, effects, gate.take())
    });
    let mut start = controller.start(input);
    let mut prepared = false;
    let mut reported_failure = false;
    loop {
        let update = tokio::select! {
            command = parent.read_u8() => match command {
                Ok(LAUNCH) if prepared => {
                    if let Some(permit) = allow.take() { let _ = permit.send(()); }
                    continue;
                }
                Ok(STOP) => {
                    allow = None;
                    drop(controller.stop());
                    continue;
                }
                _ => break,
            },
            result = &mut preflight, if !prepared => {
                prepared = true;
                if result.is_err() { continue; }
                ProxyUpdate::Preflight
            }
            event = updates.recv() => match event {
                Some(event) => {
                    reported_failure |= matches!(event, Event::Failure(_) | Event::CleanupFailed);
                    ProxyUpdate::Event(event)
                }
                None => {
                    // Controller deadlines may fire without a runner failure event.
                    if !reported_failure && let Ok(Err(fault)) = (&mut start).await {
                        let failure = ProxyUpdate::Event(Event::Failure(fault));
                        let _ = timeout(HANDSHAKE, ipc::send_proxy_update(&mut parent, failure)).await;
                    }
                    ProxyUpdate::Drained
                }
            }
        };
        let drained = matches!(update, ProxyUpdate::Drained);
        if !matches!(
            timeout(HANDSHAKE, ipc::send_proxy_update(&mut parent, update)).await,
            Ok(Ok(()))
        ) {
            break;
        }
        if drained {
            return 0;
        }
    }
    for _ in 0..2 {
        if matches!(
            timeout(Duration::from_secs(6), controller.stop()).await,
            Ok(Ok(Ok(_)))
        ) {
            return 0;
        }
    }
    1
}
