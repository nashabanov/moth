use crate::{
    config,
    endpoint::{Bound, Endpoint, verify_peer},
    ipc::{self, Error, FRAME_TIME, Request, Status},
};
use std::{sync::Arc, time::Duration};
use tokio::{
    io::AsyncReadExt,
    net::UnixStream,
    signal::unix::{SignalKind, signal},
    task::JoinSet,
    time::timeout,
};

use crate::{
    controller::Controller,
    lifecycle::{Fault, Input, Snapshot},
};
use std::sync::Mutex;
use tokio::sync::oneshot;

type Pending = oneshot::Receiver<Result<Snapshot, Fault>>;
struct Host {
    controller: Controller,
    draining: Mutex<bool>,
}
impl Host {
    fn new(controller: Controller) -> Self {
        Self {
            controller,
            draining: Mutex::new(false),
        }
    }
    fn up(&self, input: Input) -> ipc::Result<Pending> {
        let draining = self.draining.lock().expect("daemon admission");
        if *draining {
            return Err(Error::Busy);
        }
        Ok(self.controller.start(input))
    }
    fn terminate(&self) -> Pending {
        let mut draining = self.draining.lock().expect("daemon admission");
        *draining = true;
        self.controller.stop()
    }
}

const HANDLERS: usize = 32;

async fn serve_request(mut stream: UnixStream, host: Arc<Host>) {
    if verify_peer(&stream).is_err() {
        return;
    }
    let request = match timeout(FRAME_TIME, ipc::read_request(&mut stream)).await {
        Ok(Ok(request)) => request,
        Ok(Err(error)) => {
            let _ = timeout(FRAME_TIME, ipc::write_reply(&mut stream, Err(error))).await;
            return;
        }
        Err(_) => return,
    };
    let deadline = request.reply_time();
    let response = async {
        let pending = match request {
            Request::Status => return Ok(host.controller.status().into()),
            Request::Up(input) => {
                config::endpoint(&input.bytes).map_err(Error::Lifecycle)?;
                host.up(input)?
            }
            Request::Down => host.controller.stop(),
        };
        pending
            .await
            .map_err(|_| Error::Unavailable)?
            .map(Status::from)
            .map_err(Error::Lifecycle)
    };
    let mut extra = [0u8; 1];
    let result = tokio::select! {
        biased;
        result = timeout(deadline, response) => result.unwrap_or(Err(Error::Timeout)),
        _ = stream.read(&mut extra) => return,
    };
    let _ = timeout(FRAME_TIME, ipc::write_reply(&mut stream, result)).await;
}

pub async fn serve() -> ipc::Result<()> {
    let term = signal(SignalKind::terminate()).map_err(|_| Error::Unavailable)?;
    let interrupt = signal(SignalKind::interrupt()).map_err(|_| Error::Unavailable)?;
    let Some(bound) = Endpoint::discover()?.bind()? else {
        return Ok(());
    };
    let host = Arc::new(Host::new(Controller::foreground()));
    listen(bound, host, term, interrupt).await
}

async fn listen(
    mut bound: Bound,
    host: Arc<Host>,
    mut term: tokio::signal::unix::Signal,
    mut interrupt: tokio::signal::unix::Signal,
) -> ipc::Result<()> {
    let mut changes = host.controller.subscribe();
    let mut clients = JoinSet::new();
    let mut drain: Option<Pending> = None;
    let mut shutdown = false;
    loop {
        tokio::select! {
            _ = term.recv() => {
                shutdown = true;
                drain = Some(host.terminate());
            }
            _ = interrupt.recv() => {
                shutdown = true;
                drain = Some(host.terminate());
            }
            outcome = async { drain.as_mut().expect("pending shutdown").await }, if drain.is_some() => {
                drain = None;
                if outcome.map_err(|_| Error::Unavailable)?.is_ok() {
                    break;
                }
            }
            _ = changes.recv(), if shutdown && drain.is_none() => {
                let snapshot = host.controller.status();
                if snapshot.owned.is_empty() && !snapshot.cleanup_failed {
                    break;
                }
            }
            Some(_) = clients.join_next(), if !clients.is_empty() => {}
            result = bound.listener.accept(), if clients.len() < HANDLERS => {
                match result {
                    Ok((stream, _)) => { clients.spawn(serve_request(stream, host.clone())); }
                    Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
                }
            }
        }
    }
    // Give accepted down waiters their terminal reply before closing the endpoint.
    if timeout(FRAME_TIME, async {
        while clients.join_next().await.is_some() {}
    })
    .await
    .is_err()
    {
        clients.shutdown().await;
    }
    bound.unlink()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lifecycle::{Event, Phase, Resource};
    use tokio::sync::oneshot;
    #[tokio::test]
    async fn shutdown_closes_up_admission_before_pending_spawn_settles() {
        let (started, enter) = oneshot::channel();
        let (release, pending) = oneshot::channel();
        let mut fixture = Some((started, pending));
        let host = Host::new(Controller::with_runner(move |_, effects| {
            let (started, pending) = fixture.take().unwrap();
            async move {
                effects.report(Event::Acquired(Resource::Spawn));
                started.send(()).unwrap();
                pending.await.unwrap();
                effects.report(Event::Spawned);
                effects.report(Event::Released(Resource::Child));
            }
        }));
        let input = Input::new(vec![], "/".into());
        let up = host.up(input.clone()).unwrap();
        enter.await.unwrap();
        let mut down = host.terminate();
        assert!(host.up(input).is_err());
        assert_eq!(up.await.unwrap(), Err(Fault::Cancelled));
        assert!(matches!(
            down.try_recv(),
            Err(oneshot::error::TryRecvError::Empty)
        ));
        release.send(()).unwrap();
        assert!(down.await.unwrap().unwrap().owned.is_empty());
    }
    #[tokio::test]
    async fn requests_share_ownership_after_the_first_client_leaves() {
        let (release, waiting) = oneshot::channel();
        let (started, entered) = oneshot::channel();
        let mut fixture = Some((waiting, started));
        let host = Host::new(Controller::with_runner(move |_, mut effects| {
            let (waiting, started) = fixture.take().unwrap();
            async move {
                started.send(()).unwrap();
                waiting.await.unwrap();
                effects.report(Event::Spawned);
                effects.report(Event::Ready(std::time::Duration::ZERO));
                effects.stop.changed().await.unwrap();
                effects.report(Event::Released(Resource::Child));
            }
        }));
        let input = Input::new(vec![1], "/".into());
        let first = host.up(input.clone()).unwrap();
        entered.await.unwrap();
        drop(first);
        let joined = host.up(input.clone()).unwrap();
        let pending = host.controller.status();
        assert_eq!(pending.phase, Phase::Connecting);
        for different in [
            Input::new(vec![2], "/".into()),
            Input::new(vec![1], "/tmp".into()),
        ] {
            assert_eq!(
                host.up(different).unwrap().await.unwrap(),
                Err(Fault::Conflict)
            );
        }
        release.send(()).unwrap();
        assert_eq!(
            joined.await.unwrap().unwrap().generation,
            pending.generation
        );
        assert_eq!(host.controller.status().phase, Phase::Connected);
        let stop = host.controller.stop();
        let joined = host.controller.stop();
        assert_eq!(stop.await.unwrap().unwrap(), joined.await.unwrap().unwrap());
        assert_eq!(host.controller.status().phase, Phase::Disconnected);
    }
}
