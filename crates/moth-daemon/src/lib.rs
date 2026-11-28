use moth_transport::{
    ipc::{self, Error, Request, Status},
    server::{self, Bound},
};
use moth_xray::config;
use std::{sync::Arc, time::Duration};
use tokio::{
    signal::unix::{SignalKind, signal},
    task::JoinSet,
    time::timeout,
};

use moth_core::{
    controller::Controller,
    lifecycle::{Fault, Input, Snapshot},
};
use std::sync::Mutex;
use tokio::sync::oneshot;

type Pending = oneshot::Receiver<Result<Snapshot, Fault>>;
struct Admission {
    active: Arc<Controller>,
    candidate: Option<Arc<Controller>>,
    cancelled: bool,
    terminating: bool,
    stops: usize,
}
impl Admission {
    fn owns_candidate(&self, candidate: &Arc<Controller>) -> bool {
        self.candidate
            .as_ref()
            .is_some_and(|c| Arc::ptr_eq(c, candidate))
    }
    fn permits_launch(&self, candidate: &Arc<Controller>) -> bool {
        !self.cancelled && self.owns_candidate(candidate)
    }
}
struct Host {
    state: Mutex<Admission>,
}
async fn outcome(pending: Pending) -> Result<Snapshot, Fault> {
    pending.await.unwrap_or(Err(Fault::ControllerClosed))
}
impl Host {
    fn new(controller: Controller) -> Self {
        Self {
            state: Mutex::new(Admission {
                active: Arc::new(controller),
                candidate: None,
                cancelled: false,
                terminating: false,
                stops: 0,
            }),
        }
    }
    fn status(&self) -> Snapshot {
        let state = self.state.lock().expect("daemon admission");
        let mut status = state.active.status();
        if let Some(candidate) = &state.candidate
            && !Arc::ptr_eq(candidate, &state.active)
        {
            let staged = candidate.status();
            status.cleanup_failed |= staged.cleanup_failed;
            status.owned.extend(staged.owned);
        }
        status
    }
    fn up(&self, input: Input) -> ipc::Result<Pending> {
        let state = self.state.lock().expect("daemon admission");
        if state.terminating {
            return Err(Error::Busy);
        }
        if state.candidate.is_some() || state.stops != 0 {
            return Err(Error::Lifecycle(Fault::Conflict));
        }
        Ok(state.active.start(input))
    }
    fn switch(self: &Arc<Self>, input: Input) -> ipc::Result<Pending> {
        self.switch_with(input, staged)
    }
    fn switch_with(
        self: &Arc<Self>,
        input: Input,
        prepare: impl FnOnce(
            moth_core::lifecycle::Generation,
        ) -> (Controller, oneshot::Receiver<()>, oneshot::Sender<()>),
    ) -> ipc::Result<Pending> {
        let mut state = self.state.lock().expect("daemon admission");
        let old = state.active.clone();
        let snapshot = old.status();
        if state.terminating
            || state.stops != 0
            || state.candidate.is_some()
            || snapshot.phase != moth_core::lifecycle::Phase::Connected
        {
            return Err(Error::Lifecycle(Fault::Conflict));
        }
        if snapshot.profile == input.profile {
            return Ok(old.start(input));
        }
        let (candidate, ready, launch) = prepare(snapshot.generation);
        let candidate = Arc::new(candidate);
        let start = candidate.start(input);
        state.candidate = Some(candidate.clone());
        state.cancelled = false;
        let (tx, rx) = oneshot::channel();
        let host = self.clone();
        tokio::spawn(async move {
            let handoff = async {
                // The start waiter carries the engine's specific preflight failure.
                if ready.await.is_err() {
                    return Ok(());
                }
                let drain = {
                    let state = host.state.lock().expect("daemon admission");
                    if !state.permits_launch(&candidate) {
                        return Err(Fault::Cancelled);
                    }
                    old.stop()
                };
                outcome(drain).await?;
                let mut state = host.state.lock().expect("daemon admission");
                if !state.permits_launch(&candidate) {
                    return Err(Fault::Cancelled);
                }
                launch.send(()).map_err(|_| Fault::Cancelled)?;
                state.active = candidate.clone();
                Ok(())
            }
            .await;
            let mut result = handoff.and(outcome(start).await);
            let mut state = host.state.lock().expect("daemon admission");
            if !state.permits_launch(&candidate) {
                result = Err(Fault::Cancelled);
            }
            if state.owns_candidate(&candidate)
                && (Arc::ptr_eq(&state.active, &candidate) || candidate.status().owned.is_empty())
            {
                state.candidate = None;
            }
            let _ = tx.send(result);
        });
        Ok(rx)
    }
    fn stop(self: &Arc<Self>, terminate: bool) -> Pending {
        let mut state = self.state.lock().expect("daemon admission");
        state.terminating |= terminate;
        state.cancelled = true;
        state.stops += 1;
        let active = state.active.stop();
        let candidate = state
            .candidate
            .as_ref()
            .filter(|c| !Arc::ptr_eq(c, &state.active))
            .map(|c| c.stop());
        let (tx, rx) = oneshot::channel();
        let host = self.clone();
        tokio::spawn(async move {
            let mut result = outcome(active).await;
            if let Some(wait) = candidate
                && let Err(e) = outcome(wait).await
            {
                result = Err(e);
            }
            let mut state = host.state.lock().expect("daemon admission");
            state.stops -= 1;
            if state
                .candidate
                .as_ref()
                .is_some_and(|c| c.status().owned.is_empty())
            {
                state.candidate = None;
            }
            let _ = tx.send(result);
        });
        rx
    }
    fn terminate(self: &Arc<Self>) -> Pending {
        self.stop(true)
    }
}

const HANDLERS: usize = 32;

async fn dispatch(request: Request, host: Arc<Host>) -> ipc::Result<Status> {
    let pending = match request {
        Request::Observe => return Ok(Status::observed(host.status())),
        Request::Check(origin) => {
            let pending = {
                let state = host.state.lock().expect("daemon admission");
                if state.stops != 0 || state.terminating {
                    return Err(Error::Busy);
                }
                state.active.check(origin)
            };
            return outcome(pending)
                .await
                .map(Status::observed)
                .map_err(Error::Lifecycle);
        }
        Request::Status => return Ok(host.status().into()),
        Request::Up(input) => {
            config::endpoint(&input.bytes).map_err(Error::Lifecycle)?;
            host.up(input)?
        }
        Request::Switch(input) => {
            config::endpoint(&input.bytes).map_err(Error::Lifecycle)?;
            host.switch(input)?
        }
        Request::Down => host.stop(false),
    };
    pending
        .await
        .map_err(|_| Error::Unavailable)?
        .map(Status::from)
        .map_err(Error::Lifecycle)
}

fn foreground() -> Controller {
    Controller::with_runner(|input, effects| moth_xray::run(input, effects, None))
}

fn staged(
    generation: moth_core::lifecycle::Generation,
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
            moth_xray::run(input, effects, gate.take())
        }),
        ready,
        launch,
    )
}

pub async fn serve() -> ipc::Result<()> {
    let term = signal(SignalKind::terminate()).map_err(|_| Error::Unavailable)?;
    let interrupt = signal(SignalKind::interrupt()).map_err(|_| Error::Unavailable)?;
    let Some(bound) = server::bind()? else {
        return Ok(());
    };
    let host = Arc::new(Host::new(foreground()));
    listen(bound, host, term, interrupt).await
}

async fn listen(
    mut bound: Bound,
    host: Arc<Host>,
    mut term: tokio::signal::unix::Signal,
    mut interrupt: tokio::signal::unix::Signal,
) -> ipc::Result<()> {
    let mut changes = tokio::time::interval(Duration::from_millis(100));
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
            _ = changes.tick(), if shutdown && drain.is_none() => {
                let snapshot = host.status();
                if snapshot.owned.is_empty() && !snapshot.cleanup_failed {
                    break;
                }
            }
            Some(_) = clients.join_next(), if !clients.is_empty() => {}
            result = bound.accept(), if clients.len() < HANDLERS => {
                match result {
                    Ok(stream) => {
                        let host = host.clone();
                        clients.spawn(server::serve_request(stream, async move |request| {
                            dispatch(request, host).await
                        }));
                    }
                    Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
                }
            }
        }
    }
    // Give accepted down waiters their terminal reply before closing the endpoint.
    if timeout(server::DRAIN_TIME, async {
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
    use moth_core::lifecycle::{Event, Phase, Resource};
    use tokio::sync::oneshot;
    #[tokio::test]
    async fn shutdown_closes_up_admission_before_pending_spawn_settles() {
        let (started, enter) = oneshot::channel();
        let (release, pending) = oneshot::channel();
        let mut fixture = Some((started, pending));
        let host = Arc::new(Host::new(Controller::with_runner(move |_, effects| {
            let (started, pending) = fixture.take().unwrap();
            async move {
                effects.report(Event::Acquired(Resource::Spawn));
                started.send(()).unwrap();
                pending.await.unwrap();
                effects.report(Event::Spawned);
                effects.report(Event::Released(Resource::Child));
            }
        })));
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
        let host = Arc::new(Host::new(Controller::with_runner(move |_, mut effects| {
            let (waiting, started) = fixture.take().unwrap();
            async move {
                started.send(()).unwrap();
                waiting.await.unwrap();
                effects.report(Event::Spawned);
                effects.report(Event::Ready(std::time::Duration::ZERO));
                effects.stop.changed().await.unwrap();
                effects.report(Event::Released(Resource::Child));
            }
        })));
        let input = Input::new(vec![1], "/".into());
        let first = host.up(input.clone()).unwrap();
        entered.await.unwrap();
        drop(first);
        let joined = host.up(input.clone()).unwrap();
        let pending = host.status();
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
        assert_eq!(host.status().phase, Phase::Connected);
        let stop = host.stop(false);
        let joined = host.stop(false);
        assert_eq!(stop.await.unwrap().unwrap(), joined.await.unwrap().unwrap());
        assert_eq!(host.status().phase, Phase::Disconnected);
    }
}

#[cfg(test)]
mod switch_tests {
    use super::*;
    use moth_core::lifecycle::{Event, Generation, Phase, ProfileRef, Resource};
    use moth_core::observations::{CheckProgress, origin};
    use tokio::sync::watch;

    fn profile() -> Input {
        let mut input = Input::new(vec![], "/".into());
        input.profile = Some(ProfileRef {
            id: uuid::Uuid::new_v4(),
            revision: 1,
        });
        input
    }

    async fn connected(fail_cleanup: bool) -> Arc<Host> {
        let host = Arc::new(Host::new(Controller::with_runner(
            move |_, mut effects| async move {
                effects.set_checker(|_| std::future::pending());
                effects.report(Event::Spawned);
                effects.report(Event::Ready(Duration::ZERO));
                effects.stop.changed().await.unwrap();
                if fail_cleanup {
                    effects.report(Event::CleanupFailed);
                    effects.stop.changed().await.unwrap();
                }
                effects.report(Event::Released(Resource::Child));
            },
        )));
        outcome(host.up(profile()).unwrap()).await.unwrap();
        host
    }
    struct Fixture {
        candidate: Controller,
        ready: oneshot::Receiver<()>,
        permit: oneshot::Sender<()>,
        prepare: oneshot::Sender<()>,
        launches: watch::Receiver<bool>,
    }
    impl Fixture {
        fn new(seed: Generation, fail_start: bool) -> Self {
            let (prepare, preparing) = oneshot::channel();
            let (prepared, ready) = oneshot::channel();
            let (permit, go) = oneshot::channel();
            let (launched, launches) = watch::channel(false);
            let mut gates = Some((preparing, prepared, go, launched));
            let candidate = Controller::after(seed, move |_, mut effects| {
                let (preparing, prepared, go, launched) = gates.take().unwrap();
                async move {
                    let allowed = tokio::select! {
                        biased;
                        _=effects.stop.changed()=>false,
                        permission=async{
                            preparing.await.ok();
                            prepared.send(()).ok();
                            go.await
                        }=>permission.is_ok()
                    };
                    if !allowed {
                        return;
                    }
                    launched.send_replace(true);
                    effects.report(Event::Spawned);
                    if fail_start {
                        effects.report(Event::Failure(Fault::Spawn));
                    } else {
                        effects.report(Event::Ready(Duration::ZERO));
                        effects.stop.changed().await.unwrap();
                    }
                    effects.report(Event::Released(Resource::Child));
                }
            });
            Self {
                candidate,
                ready,
                permit,
                prepare,
                launches,
            }
        }
    }
    #[tokio::test]
    async fn successful_switch_settles_pending_check_before_replacement() {
        let host = connected(false).await;
        let old = host.status().generation;
        let endpoint = origin("https://localhost").unwrap();
        let check = host.state.lock().unwrap().active.check(endpoint.clone());
        let overlap = host.state.lock().unwrap().active.check(endpoint);
        assert_eq!(outcome(overlap).await, Err(Fault::CheckInProgress));
        assert_eq!(
            host.status().observations.check_progress,
            Some(CheckProgress::Checking)
        );
        let fixture = Fixture::new(old, false);
        let replacement = host
            .switch_with(profile(), |_| {
                (fixture.candidate, fixture.ready, fixture.permit)
            })
            .unwrap();
        fixture.prepare.send(()).unwrap();
        assert_eq!(outcome(check).await, Err(Fault::Cancelled));
        let active = outcome(replacement).await.unwrap();
        assert_ne!(active.generation, old);
        assert_eq!(active.phase, Phase::Connected);
        assert_eq!(
            active.observations.check_progress,
            Some(CheckProgress::Idle)
        );
        assert!(active.observations.check.is_none());
        outcome(host.stop(false)).await.unwrap();
    }

    #[tokio::test]
    async fn down_fences_pending_switch_and_conflicts() {
        let host = connected(false).await;
        let f = Fixture::new(host.status().generation, false);
        let pending = host
            .switch_with(profile(), |_| (f.candidate, f.ready, f.permit))
            .unwrap();
        assert!(host.switch(profile()).is_err());
        assert!(host.up(profile()).is_err());
        outcome(host.stop(false)).await.unwrap();
        let _ = f.prepare.send(());
        assert_eq!(outcome(pending).await, Err(Fault::Cancelled));
        assert!(!*f.launches.borrow());
        assert_eq!(host.status().phase, Phase::Disconnected);
    }
    #[tokio::test]
    async fn incomplete_old_drain_blocks_launch_until_explicit_recovery() {
        let host = connected(true).await;
        let f = Fixture::new(host.status().generation, false);
        let pending = host
            .switch_with(profile(), |_| (f.candidate, f.ready, f.permit))
            .unwrap();
        f.prepare.send(()).unwrap();
        assert_eq!(outcome(pending).await, Err(Fault::Cleanup));
        assert!(!*f.launches.borrow());
        assert!(host.status().cleanup_failed);
        outcome(host.stop(false)).await.unwrap();
        assert!(host.status().owned.is_empty());
    }
    #[tokio::test]
    async fn client_loss_does_not_cancel_accepted_launch_or_hide_start_failure() {
        let host = connected(false).await;
        let f = Fixture::new(host.status().generation, true);
        let target = profile();
        let id = target.profile;
        let mut states = f.candidate.subscribe();
        drop(
            host.switch_with(target, |_| (f.candidate, f.ready, f.permit))
                .unwrap(),
        );
        f.prepare.send(()).unwrap();
        while states.recv().await.unwrap().phase != Phase::Failed {}
        assert_eq!(host.status().profile, id);
        assert_eq!(host.status().failure, Some(Fault::Spawn));
        outcome(host.stop(false)).await.unwrap();
    }
}
