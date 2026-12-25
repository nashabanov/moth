pub mod history;
mod proxy;
mod worker;
pub use proxy::worker as proxy_worker;
#[cfg(target_os = "macos")]
mod tunnel;
#[cfg(target_os = "macos")]
pub use tunnel::worker as tunnel_worker;
mod verification;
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
type SwitchWaiter = oneshot::Sender<Result<Snapshot, Fault>>;
struct Admission {
    tunnel: Option<Arc<Controller>>,
    proxy_requests: usize,
    probe: Option<verification::Probe>,
    recent: std::collections::VecDeque<ipc::Verification>,
    active: Arc<Controller>,
    candidate: Option<Arc<Controller>>,
    joining: Option<(Input, Vec<SwitchWaiter>)>,
    cancelled: bool,
    terminating: bool,
    stops: usize,
}
impl Admission {
    fn snapshot(&self) -> Snapshot {
        if let Some(tunnel) = &self.tunnel {
            return tunnel.status();
        }
        let mut status = self.active.status();
        if let Some(candidate) = &self.candidate
            && !Arc::ptr_eq(candidate, &self.active)
        {
            let staged = candidate.status();
            status.cleanup_failed |= staged.cleanup_failed;
            status.owned.extend(staged.owned);
        }
        if let Some(controller) = self.probe.as_ref().and_then(|p| p.isolated.as_ref()) {
            let temporary = controller.status();
            if temporary.cleanup_failed || self.verification_cleanup_failed() {
                status.cleanup_failed = true;
                status.owned.extend(temporary.owned);
            }
        }
        status
    }
    fn verification_cleanup_failed(&self) -> bool {
        self.probe
            .as_ref()
            .is_some_and(|p| p.info.failure == Some(Fault::Cleanup))
    }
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
    instance: uuid::Uuid,
    history: Option<history::History>,
    state: Mutex<Admission>,
}
async fn outcome(pending: Pending) -> Result<Snapshot, Fault> {
    pending.await.unwrap_or(Err(Fault::ControllerClosed))
}
struct ProxyRequest(Arc<Host>);
impl Drop for ProxyRequest {
    fn drop(&mut self) {
        self.0
            .state
            .lock()
            .expect("daemon admission")
            .proxy_requests -= 1;
    }
}
impl Host {
    fn reserve_proxy(self: &Arc<Self>) -> ipc::Result<ProxyRequest> {
        let mut state = self.state.lock().expect("daemon admission");
        if state.tunnel.is_some() {
            return Err(Error::Lifecycle(Fault::Conflict));
        }
        state.proxy_requests += 1;
        Ok(ProxyRequest(self.clone()))
    }
    #[cfg(target_os = "macos")]
    fn start_tunnel_with<F>(
        self: &Arc<Self>,
        input: Input,
        runner: impl FnOnce(Input, moth_core::controller::Effects) -> F + Send + 'static,
    ) -> ipc::Result<Pending>
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let mut state = self.state.lock().expect("daemon admission");
        if state.tunnel.is_some()
            || state.proxy_requests != 0
            || state.terminating
            || state.stops != 0
            || state.probe.is_some()
            || state.candidate.is_some()
            || !state.active.status().owned.is_empty()
        {
            return Err(Error::Lifecycle(Fault::Conflict));
        }
        let history = self.history.clone();
        let mut runner = Some(runner);
        let controller = Arc::new(Controller::with_runner(move |input, mut effects| {
            let runner = runner.take().expect("one tunnel generation");
            let history = history.clone();
            async move {
                let log = record_connection(
                    &input,
                    &mut effects,
                    history.as_ref(),
                    history::Kind::Tunnel,
                );
                runner(input, effects).await;
                if let Some(log) = log {
                    let _ = log.record(history::Stage::Released);
                }
            }
        }));
        let pending = controller.start(input);
        state.tunnel = Some(controller.clone());
        Ok(self.track_tunnel(controller, pending, true))
    }
    fn track_tunnel(
        self: &Arc<Self>,
        controller: Arc<Controller>,
        pending: Pending,
        follow_release: bool,
    ) -> Pending {
        let host = self.clone();
        let (tx, rx) = oneshot::channel();
        tokio::spawn(async move {
            let result = outcome(pending).await;
            let retire = || {
                let mut state = host.state.lock().expect("daemon admission");
                if state
                    .tunnel
                    .as_ref()
                    .is_some_and(|s| Arc::ptr_eq(s, &controller))
                {
                    state.tunnel = None;
                }
            };
            let mut updates = controller.watch_status();
            if updates.borrow().owned.is_empty() {
                retire();
                let _ = tx.send(result);
            } else {
                let _ = tx.send(result);
                if follow_release && updates.wait_for(|s| s.owned.is_empty()).await.is_ok() {
                    retire();
                }
            }
        });
        rx
    }
    fn stop_tunnel(self: &Arc<Self>) -> ipc::Result<Pending> {
        let state = self.state.lock().expect("daemon admission");
        let controller = state
            .tunnel
            .as_ref()
            .ok_or(Error::Lifecycle(Fault::Conflict))?
            .clone();
        let pending = controller.stop();
        Ok(self.track_tunnel(controller, pending, false))
    }
    fn new(controller: Controller) -> Self {
        Self {
            instance: uuid::Uuid::new_v4(),
            history: None,
            state: Mutex::new(Admission {
                proxy_requests: 0,
                tunnel: None,
                active: Arc::new(controller),
                probe: None,
                recent: Default::default(),
                candidate: None,
                joining: None,
                cancelled: false,
                terminating: false,
                stops: 0,
            }),
        }
    }
    fn status(&self) -> Snapshot {
        let state = self.state.lock().expect("daemon admission");
        state.snapshot()
    }
    fn up(&self, input: Input) -> ipc::Result<Pending> {
        let state = self.state.lock().expect("daemon admission");
        if state.terminating || state.verification_cleanup_failed() {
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
        self.activate_with(input, false, prepare)
    }
    fn activate_with(
        self: &Arc<Self>,
        input: Input,
        allow_start: bool,
        prepare: impl FnOnce(
            moth_core::lifecycle::Generation,
        ) -> (Controller, oneshot::Receiver<()>, oneshot::Sender<()>),
    ) -> ipc::Result<Pending> {
        let mut state = self.state.lock().expect("daemon admission");
        let old = state.active.clone();
        let snapshot = old.status();
        if allow_start
            && !state.cancelled
            && !state.terminating
            && state.stops == 0
            && let Some((target, waiters)) = &mut state.joining
            && target == &input
        {
            let (tx, rx) = oneshot::channel();
            waiters.retain(|w| !w.is_closed());
            waiters.push(tx);
            return Ok(rx);
        }
        if state.terminating
            || state.verification_cleanup_failed()
            || state.stops != 0
            || state.candidate.is_some()
            || (!allow_start && snapshot.phase != moth_core::lifecycle::Phase::Connected)
        {
            return Err(Error::Lifecycle(Fault::Conflict));
        }
        if snapshot.phase != moth_core::lifecycle::Phase::Connected
            || snapshot.profile == input.profile
        {
            return Ok(old.start(input));
        }
        let (candidate, ready, launch) = prepare(snapshot.generation);
        let candidate = Arc::new(candidate);
        state.joining = Some((input.clone(), Vec::new()));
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
                && let Some((_, waiters)) = state.joining.take()
            {
                for waiter in waiters {
                    let _ = waiter.send(result.clone());
                }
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
        if terminate && let Some(tunnel) = state.tunnel.clone() {
            let pending = tunnel.stop();
            return self.track_tunnel(tunnel, pending, false);
        }
        state.cancelled = true;
        state.stops += 1;
        let probe = state.probe.as_ref().map(|p| {
            p.cancel.send_replace(true);
            let retry = p
                .result
                .borrow()
                .is_some()
                .then(|| p.isolated.as_ref().map(|c| c.stop()))
                .flatten();
            (p.info.attempt, p.result.clone(), retry)
        });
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
            if let Some((token, done, retry)) = probe {
                if let Some(retry) = retry {
                    match outcome(retry).await {
                        Ok(_) => {
                            let mut state = host.state.lock().expect("daemon admission");
                            if state
                                .probe
                                .as_ref()
                                .is_some_and(|p| p.info.attempt == token)
                            {
                                state.probe = None;
                            }
                        }
                        Err(fault) => result = Err(fault),
                    }
                } else if !matches!(verification::finished(done).await, Ok(info) if info.failure!=Some(Fault::Cleanup))
                {
                    result = Err(Fault::Cleanup);
                }
            }
            let mut state = host.state.lock().expect("daemon admission");
            state.stops -= 1;
            if state
                .candidate
                .as_ref()
                .is_some_and(|c| c.status().owned.is_empty())
            {
                state.candidate = None;
                if let Some((_, waiters)) = state.joining.take() {
                    for waiter in waiters {
                        let _ = waiter.send(Err(Fault::Cancelled));
                    }
                }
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
    if matches!(
        request,
        Request::Up(_)
            | Request::Activate(_)
            | Request::Switch(_)
            | Request::Down
            | Request::Verify(_)
    ) {
        let guard = host.reserve_proxy()?;
        // Keep admission through the actual reply, even if the submitting client detaches.
        return tokio::spawn(async move {
            let _guard = guard;
            dispatch_inner(request, host).await
        })
        .await
        .map_err(|_| Error::Unavailable)?;
    }
    dispatch_inner(request, host).await
}

async fn dispatch_inner(request: Request, host: Arc<Host>) -> ipc::Result<Status> {
    let pending = match request {
        Request::DaemonReady => {
            if host.state.lock().expect("daemon admission").terminating {
                return Err(Error::Busy);
            }
            return Ok(Snapshot::default().into());
        }
        Request::DaemonHello | Request::Shutdown | Request::TunnelHello => {
            return Err(Error::InvalidFrame);
        }
        #[cfg(target_os = "macos")]
        Request::TunnelUp(input) => {
            config::tunnel::prepare(&input).map_err(Error::Lifecycle)?;
            let pending = host.start_tunnel_with(input, tunnel::run)?;
            return outcome(pending)
                .await
                .map(Status::from)
                .map_err(Error::Lifecycle);
        }
        #[cfg(not(target_os = "macos"))]
        Request::TunnelUp(_) => return Err(Error::InvalidFrame),
        Request::TunnelDown => host.stop_tunnel()?,
        Request::Verify(input) => {
            config::endpoint(&input.bytes).map_err(Error::Lifecycle)?;
            return host.verify(input);
        }
        Request::VerificationResult { attempt, cancel } => {
            return host.verification_result(attempt, cancel).await;
        }
        Request::Hello => return Err(Error::InvalidFrame),
        Request::Activate(input) => {
            config::endpoint(&input.bytes).map_err(Error::Lifecycle)?;
            host.activate_with(input, true, |generation| {
                staged_with_history(generation, host.history.clone())
            })?
        }
        Request::Observe => return Ok(Status::observed(host.status())),
        Request::Check(_) | Request::ProfileCheck { .. } => {
            let pending = {
                let state = host.state.lock().expect("daemon admission");
                if state.stops != 0 || state.terminating || state.probe.is_some() {
                    return Err(Error::Busy);
                }
                match request {
                    Request::Check(origin) => state.active.check(origin),
                    Request::ProfileCheck {
                        origin,
                        profile,
                        generation,
                    } => state.active.check_profile(origin, profile, generation),
                    _ => unreachable!(),
                }
            };
            return outcome(pending)
                .await
                .map(Status::observed)
                .map_err(Error::Lifecycle);
        }
        Request::Status => return Ok(host.inspect()),
        Request::Menu => return Ok(host.menu()),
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

async fn run_session(
    input: Input,
    mut effects: moth_core::controller::Effects,
    gate: Option<(oneshot::Sender<()>, oneshot::Receiver<()>)>,
    history: Option<history::History>,
) {
    let recorder = record_connection(
        &input,
        &mut effects,
        history.as_ref(),
        history::Kind::Connect,
    );
    proxy::run(input, effects, gate).await;
    if let Some(log) = recorder {
        let _ = log.record(history::Stage::Released);
    }
}

fn record_connection(
    input: &Input,
    effects: &mut moth_core::controller::Effects,
    history: Option<&history::History>,
    kind: history::Kind,
) -> Option<Arc<history::Recorder>> {
    use history::{Kind, Stage};
    use moth_core::lifecycle::{Event, Resource};
    let recorder = input
        .name
        .as_ref()
        .and_then(|name| {
            history?
                .begin(name, input.profile, kind, Stage::Validated)
                .ok()
        })
        .map(Arc::new);
    if let Some(log) = recorder.clone() {
        effects.observe_events(move |event| {
            let stage = match event {
                Event::Acquired(Resource::Snapshot) => Stage::Preflight,
                Event::Acquired(Resource::Spawn) => Stage::Starting,
                Event::Listener(address) => Stage::Ready(address),
                Event::Ready(_) if kind == Kind::Tunnel => Stage::TunnelReady,
                Event::WorkerLost => Stage::Failed(Fault::Exited),
                Event::Failure(fault) => Stage::Failed(fault),
                Event::Releasing => Stage::Stopping,
                Event::EngineRefusedConnection => Stage::EngineRefusedConnection,
                Event::EngineBindConflict => Stage::EngineBindConflict,
                Event::CleanupFailed if kind == Kind::Tunnel => Stage::TunnelCleanupFailed,
                Event::CleanupFailed => Stage::CleanupFailed,
                _ => return,
            };
            let _ = log.record(stage);
        });
    }
    recorder
}

fn staged(
    generation: moth_core::lifecycle::Generation,
) -> (
    Controller,
    tokio::sync::oneshot::Receiver<()>,
    tokio::sync::oneshot::Sender<()>,
) {
    staged_with_history(generation, None)
}

fn staged_with_history(
    generation: moth_core::lifecycle::Generation,
    history: Option<history::History>,
) -> (Controller, oneshot::Receiver<()>, oneshot::Sender<()>) {
    let (ready_tx, ready) = tokio::sync::oneshot::channel();
    let (launch, permission) = tokio::sync::oneshot::channel();
    let mut gate = Some((ready_tx, permission));
    (
        Controller::after(generation, move |input, effects| {
            run_session(input, effects, gate.take(), history.clone())
        }),
        ready,
        launch,
    )
}

pub async fn serve(history: Option<history::History>) -> ipc::Result<()> {
    let term = signal(SignalKind::terminate()).map_err(|_| Error::Unavailable)?;
    let interrupt = signal(SignalKind::interrupt()).map_err(|_| Error::Unavailable)?;
    let Some(bound) = server::bind()? else {
        return Ok(());
    };
    let log = history.clone();
    let mut host = Host::new(Controller::with_runner(move |input, effects| {
        run_session(input, effects, None, log.clone())
    }));
    host.history = history;
    let host = Arc::new(host);
    listen(bound, host, term, interrupt).await
}

async fn listen(
    mut bound: Bound,
    host: Arc<Host>,
    mut term: tokio::signal::unix::Signal,
    mut interrupt: tokio::signal::unix::Signal,
) -> ipc::Result<()> {
    let mut changes = tokio::time::interval(Duration::from_millis(100));
    let mut clients = JoinSet::<Option<server::ShutdownReply>>::new();
    let mut waiters = Vec::new();
    let mut drain: Option<Pending> = None;
    let mut shutdown = false;
    loop {
        tokio::select! {
            _ = term.recv() => {}
            _ = interrupt.recv() => {}
            Some(completed) = clients.join_next(), if !clients.is_empty() => {
                let Ok(Some(reply)) = completed else { continue };
                if waiters.len() >= HANDLERS {
                    reply.complete(Err(Error::Busy)).await;
                    continue;
                }
                waiters.push(reply);
            }
            outcome = async { drain.as_mut().expect("pending shutdown").await }, if drain.is_some() => {
                drain = None;
                match outcome.unwrap_or(Err(Fault::ControllerClosed)) {
                    Ok(_) => break,
                    Err(fault) => finish_shutdown(&mut waiters, Err(Error::Lifecycle(fault))).await,
                }
                continue;
            }
            _ = changes.tick(), if shutdown && drain.is_none() => {
                let snapshot = host.status();
                if snapshot.owned.is_empty() && !snapshot.cleanup_failed {
                    break;
                }
                continue;
            }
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
                continue;
            }
        }
        // Signals and negotiated requests join one listener-owned drain.
        shutdown = true;
        drain.get_or_insert_with(|| host.terminate());
    }
    // Give accepted down waiters their terminal reply before closing the endpoint.
    if timeout(server::DRAIN_TIME, async {
        while let Some(completed) = clients.join_next().await {
            if let Ok(Some(reply)) = completed {
                waiters.push(reply);
            }
        }
    })
    .await
    .is_err()
    {
        clients.shutdown().await;
    }
    let result = bound.unlink();
    drop(bound);
    finish_shutdown(&mut waiters, result).await;
    result
}

async fn finish_shutdown(waiters: &mut Vec<server::ShutdownReply>, result: ipc::Result<()>) {
    let mut replies = JoinSet::new();
    for reply in waiters.drain(..) {
        replies.spawn(reply.complete(result));
    }
    while replies.join_next().await.is_some() {}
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
        assert!(matches!(
            dispatch(Request::DaemonReady, host.clone()).await,
            Err(Error::Busy)
        ));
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
    use moth_core::lifecycle::{Event, Phase, ProfileRef, Resource};
    use moth_core::observations::{Check, CheckOutcome, CheckProgress, origin};
    use tokio::sync::{mpsc, watch};

    fn profile() -> Input {
        let mut input = Input::new(vec![], "/".into());
        input.profile = Some(ProfileRef {
            id: uuid::Uuid::new_v4(),
            revision: 1,
        });
        input
    }

    async fn connected(
        fail_cleanup: bool,
        mut cleanup: Option<oneshot::Receiver<()>>,
    ) -> (Arc<Host>, mpsc::UnboundedReceiver<oneshot::Sender<Check>>) {
        let (check_started, checks) = mpsc::unbounded_channel();
        let host = Arc::new(Host::new(Controller::with_runner(move |_, mut effects| {
            let check_started = check_started.clone();
            let cleanup = cleanup.take();
            async move {
                effects.set_checker(move |_| {
                    let (reply, result) = oneshot::channel();
                    let _ = check_started.send(reply);
                    async move { result.await.unwrap() }
                });
                effects.report(Event::Spawned);
                effects.report(Event::Ready(Duration::from_millis(123)));
                effects.stop.changed().await.unwrap();
                if fail_cleanup {
                    effects.report(Event::CleanupFailed);
                    effects.stop.changed().await.unwrap();
                }
                if let Some(cleanup) = cleanup {
                    let _ = cleanup.await;
                }
                effects.report(Event::Released(Resource::Child));
            }
        })));
        outcome(host.up(profile()).unwrap()).await.unwrap();
        (host, checks)
    }

    #[tokio::test]
    async fn cancel_borrowed_verification_keeps_primary_ready() {
        let (host, mut started) = connected(false, None).await;
        let active = host.status();
        let mut input = profile();
        input.profile = active.profile;
        input.name = Some("office".into());
        let accepted = host.verify(input).unwrap();
        let token = accepted.verification.unwrap().attempt;
        let _response = started.recv().await.unwrap();
        assert!(host.verification_result(token, true).await.is_ok());
        assert_eq!(host.status().phase, Phase::Connected);
        assert_eq!(host.status().generation, active.generation);
        outcome(host.stop(false)).await.unwrap();
    }

    #[tokio::test]
    async fn down_retries_an_isolated_owner_after_late_spawn_and_failed_release() {
        let (host, _) = connected(false, None).await;
        let mut input = profile();
        input.name = Some("home".into());
        input.bytes = br#"{"inbounds":[{"protocol":"socks","listen":"127.0.0.1","port":1080}],"outbounds":[{"protocol":"trojan","settings":{"address":"localhost","port":443,"password":"synthetic"}}]}"#.as_slice().into();
        let (began, entered) = oneshot::channel();
        let mut stage = Some(began);
        let accepted = host
            .verify_with(input, || {
                Controller::with_runner(move |_, mut effects| {
                    let began = stage.take().unwrap();
                    async move {
                        effects.report(Event::Acquired(Resource::Spawn));
                        began.send(()).unwrap();
                        effects.stop.changed().await.unwrap();
                        effects.report(Event::Spawned);
                        effects.report(Event::CleanupFailed);
                        effects.stop.changed().await.unwrap();
                        effects.report(Event::Released(Resource::Child));
                    }
                })
            })
            .unwrap();
        entered.await.unwrap();
        let token = accepted.verification.unwrap().attempt;
        assert_eq!(
            host.verification_result(token, true)
                .await
                .unwrap()
                .verification
                .unwrap()
                .failure,
            Some(Fault::Cleanup)
        );
        assert!(host.inspect().cleanup_failed);
        let stopped = outcome(host.terminate()).await.unwrap();
        assert!(stopped.owned.is_empty() && !host.inspect().cleanup_failed);
    }

    #[tokio::test]
    async fn cancellation_during_isolated_cleanup_withholds_success() {
        let (host, _) = connected(false, None).await;
        let mut input = profile();
        input.name = Some("home".into());
        input.bytes = br#"{"inbounds":[{"protocol":"socks","listen":"127.0.0.1","port":1080}],"outbounds":[{"protocol":"trojan","settings":{"address":"localhost","port":443,"password":"synthetic"}}]}"#.as_slice().into();
        let (cleanup, reached) = oneshot::channel();
        let (release, gate) = oneshot::channel();
        let mut gates = Some((cleanup, gate));
        let accepted = host
            .verify_with(input, || {
                Controller::with_runner(move |_, mut effects| {
                    let (cleanup, gate) = gates.take().unwrap();
                    async move {
                        effects.set_checker(|_| async {
                            Check {
                                observed_at_unix_ms: 1,
                                elapsed_ms: Some(1),
                                outcome: CheckOutcome::Reachable,
                            }
                        });
                        effects.report(Event::Spawned);
                        effects.report(Event::Ready(Duration::ZERO));
                        effects.stop.changed().await.unwrap();
                        cleanup.send(()).unwrap();
                        gate.await.unwrap();
                        effects.report(Event::Released(Resource::Child));
                    }
                })
            })
            .unwrap();
        reached.await.unwrap();
        let token = accepted.verification.unwrap().attempt;
        let cancelled = host.verification_result(token, true);
        tokio::pin!(cancelled);
        assert!(
            tokio::time::timeout(Duration::from_millis(10), &mut cancelled)
                .await
                .is_err()
        );
        release.send(()).unwrap();
        let result = cancelled.await.unwrap().verification.unwrap();
        assert_eq!(result.failure, Some(Fault::Cancelled));
        assert_eq!(result.outcome, None);
        assert_eq!(host.status().phase, Phase::Connected);
        outcome(host.stop(false)).await.unwrap();
    }

    #[derive(Clone, Copy)]
    enum CandidateOutcome {
        Ready,
        PreflightRejected,
        SpawnFailed,
    }

    struct Fixture {
        candidate: Controller,
        ready: oneshot::Receiver<()>,
        permit: oneshot::Sender<()>,
        prepare: oneshot::Sender<()>,
        launches: watch::Receiver<Option<Snapshot>>,
    }
    impl Fixture {
        fn new(host: &Host, outcome: CandidateOutcome) -> Self {
            let old = host.state.lock().unwrap().active.clone();
            let (prepare, preparing) = oneshot::channel();
            let (prepared, ready) = oneshot::channel();
            let (permit, go) = oneshot::channel();
            let (launched, launches) = watch::channel(None);
            let mut gates = Some((preparing, prepared, go, launched));
            let candidate = Controller::after(old.status().generation, move |_, mut effects| {
                let (preparing, prepared, go, launched) = gates.take().unwrap();
                let old = old.clone();
                async move {
                    let prepared_result = tokio::select! {
                        biased;
                        _ = effects.stop.changed() => return,
                        result = preparing => result
                    };
                    if prepared_result.is_err() {
                        return;
                    }
                    if matches!(outcome, CandidateOutcome::PreflightRejected) {
                        effects.report(Event::Failure(Fault::Validation));
                        return;
                    }
                    let _ = prepared.send(());
                    tokio::select! {
                        biased;
                        _ = effects.stop.changed() => return,
                        permit = go => {
                            if permit.is_err() {
                                return;
                            }
                        }
                    }
                    launched.send_replace(Some(old.status()));
                    if matches!(outcome, CandidateOutcome::SpawnFailed) {
                        effects.report(Event::Failure(Fault::Spawn));
                        return;
                    }
                    effects.report(Event::Spawned);
                    effects.report(Event::Ready(Duration::ZERO));
                    effects.stop.changed().await.unwrap();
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
    async fn menu_distinguishes_reused_generations_without_disclosing_the_pin() {
        let mut saved = profile();
        saved.bytes = b"fixture-secret".as_slice().into();
        saved.directory = "/fixture-directory".into();
        saved.name = Some("office".into());
        let mut first = None;
        for _ in 0..2 {
            let host = Arc::new(Host::new(Controller::with_runner(
                |_, mut effects| async move {
                    effects.report(Event::Spawned);
                    effects.report(Event::Ready(Duration::ZERO));
                    effects.stop.changed().await.unwrap();
                    effects.report(Event::Released(Resource::Child));
                },
            )));
            outcome(host.up(saved.clone()).unwrap()).await.unwrap();
            let status = dispatch(Request::Menu, host.clone()).await.unwrap();
            let frame = serde_json::to_string(&status).unwrap();
            assert!(!frame.contains("fixture-secret") && !frame.contains("fixture-directory"));
            assert_eq!(status.profile, saved.profile);
            let instance = status.menu.unwrap().instance;
            if let Some((old_generation, old_instance)) = first {
                assert_eq!(status.generation, old_generation);
                assert_ne!(instance, old_instance);
            }
            first = Some((status.generation, instance));
            dispatch(Request::Down, host).await.unwrap();
        }
    }

    #[tokio::test]
    async fn preflight_rejection_preserves_ready_profile() {
        let (host, _) = connected(false, None).await;
        let old = dispatch(Request::Status, host.clone()).await.unwrap();
        let instance = host.menu().menu.unwrap().instance;
        let mut target = profile();
        target.profile.as_mut().unwrap().revision = 2;
        assert_ne!(old.profile.unwrap().id, target.profile.unwrap().id);
        let fixture = Fixture::new(&host, CandidateOutcome::PreflightRejected);
        let replacement = host
            .switch_with(target, |_| {
                (fixture.candidate, fixture.ready, fixture.permit)
            })
            .unwrap();
        fixture.prepare.send(()).unwrap();

        assert_eq!(outcome(replacement).await, Err(Fault::Validation));
        assert!(fixture.launches.borrow().is_none());
        let active = dispatch(Request::Status, host.clone()).await.unwrap();
        let menu = dispatch(Request::Menu, host.clone()).await.unwrap();
        assert_eq!(menu.menu.unwrap().instance, instance);
        assert_eq!(menu.profile, active.profile);
        assert_eq!(menu.generation, active.generation);
        assert_eq!(active.generation, old.generation);
        assert_eq!(active.profile, old.profile);
        assert_eq!(active.phase, Phase::Connected);
        assert_eq!(active.ready_at_unix_ms, Some(123));
        assert_eq!(active.ready_at_unix_ms, old.ready_at_unix_ms);
        assert_eq!(active.failure, None);
        assert_eq!(active.outstanding, old.outstanding);
        dispatch(Request::Down, host).await.unwrap();
    }

    #[tokio::test]
    async fn successful_switch_settles_pending_check_before_replacement() {
        let (release, cleanup) = oneshot::channel();
        let (host, mut checks) = connected(false, Some(cleanup)).await;
        let old = host.status().generation;
        let endpoint = origin("https://localhost").unwrap();
        let previous = Check {
            observed_at_unix_ms: 456,
            outcome: CheckOutcome::Reachable,
            elapsed_ms: Some(5),
        };
        let completed = tokio::spawn(dispatch(Request::Check(endpoint.clone()), host.clone()));
        checks.recv().await.unwrap().send(previous).unwrap();
        assert_eq!(
            completed
                .await
                .unwrap()
                .unwrap()
                .observations
                .unwrap()
                .check,
            Some(previous)
        );

        let checking = tokio::spawn(dispatch(Request::Check(endpoint.clone()), host.clone()));
        let mut pending_result = checks.recv().await.unwrap();
        checking.abort();
        assert!(checking.await.unwrap_err().is_cancelled());
        let observed = dispatch(Request::Observe, host.clone()).await.unwrap();
        let observations = observed.observations.unwrap();
        assert_eq!(observed.generation, old);
        assert_eq!(observed.phase, Phase::Connected);
        assert_eq!(observations.check, Some(previous));
        assert_eq!(observations.check_progress, Some(CheckProgress::Checking));
        assert_eq!(
            dispatch(Request::Check(endpoint), host.clone())
                .await
                .unwrap_err(),
            Error::Lifecycle(Fault::CheckInProgress)
        );
        assert!(matches!(
            checks.try_recv(),
            Err(mpsc::error::TryRecvError::Empty)
        ));

        let fixture = Fixture::new(&host, CandidateOutcome::Ready);
        let replacement = host
            .switch_with(profile(), |_| {
                (fixture.candidate, fixture.ready, fixture.permit)
            })
            .unwrap();
        fixture.prepare.send(()).unwrap();
        pending_result.closed().await;
        let draining = dispatch(Request::Observe, host.clone()).await.unwrap();
        assert_eq!(draining.generation, old);
        assert_eq!(draining.phase, Phase::Disconnecting);
        assert!(draining.outstanding.contains(&Resource::Child));
        assert!(fixture.launches.borrow().is_none());
        release.send(()).unwrap();

        let active = outcome(replacement).await.unwrap();
        let old_at_launch = fixture.launches.borrow().clone().unwrap();
        assert_eq!(old_at_launch.generation, old);
        assert_eq!(old_at_launch.phase, Phase::Disconnected);
        assert!(old_at_launch.owned.is_empty());
        assert_ne!(active.generation, old);
        assert_eq!(active.phase, Phase::Connected);
        assert!(pending_result.send(previous).is_err());
        let replacement = dispatch(Request::Observe, host.clone()).await.unwrap();
        assert_eq!(replacement.generation, active.generation);
        let observations = replacement.observations.unwrap();
        assert_eq!(observations.check_progress, Some(CheckProgress::Idle));
        assert!(observations.check.is_none());
        assert!(
            dispatch(Request::Down, host.clone())
                .await
                .unwrap()
                .outstanding
                .is_empty()
        );
        assert!(host.status().owned.is_empty());
    }

    #[tokio::test]
    async fn equivalent_named_switch_joins_the_handoff() {
        let (host, _) = connected(false, None).await;
        let f = Fixture::new(&host, CandidateOutcome::Ready);
        let target = profile();
        let pending = host
            .activate_with(target.clone(), true, |_| (f.candidate, f.ready, f.permit))
            .unwrap();
        let joined = host
            .activate_with(target, true, |_| panic!("duplicate runner"))
            .unwrap();
        f.prepare.send(()).unwrap();
        let first = outcome(pending).await.unwrap();
        assert_eq!(outcome(joined).await.unwrap(), first);
        outcome(host.stop(false)).await.unwrap();
    }
    #[tokio::test]
    async fn down_fences_pending_switch_and_conflicts() {
        let (host, mut checks) = connected(false, None).await;
        let check = tokio::spawn(dispatch(
            Request::Check(origin("https://localhost").unwrap()),
            host.clone(),
        ));
        let pending_result = checks.recv().await.unwrap();
        let f = Fixture::new(&host, CandidateOutcome::Ready);
        let pending = host
            .switch_with(profile(), |_| (f.candidate, f.ready, f.permit))
            .unwrap();
        assert_eq!(
            host.switch(profile()).unwrap_err(),
            Error::Lifecycle(Fault::Conflict)
        );
        assert_eq!(
            host.up(profile()).unwrap_err(),
            Error::Lifecycle(Fault::Conflict)
        );
        let down = dispatch(Request::Down, host.clone()).await.unwrap();
        assert!(down.outstanding.is_empty());
        assert_eq!(
            check.await.unwrap().unwrap_err(),
            Error::Lifecycle(Fault::Cancelled)
        );
        assert!(pending_result.is_closed());
        let _ = f.prepare.send(());
        assert_eq!(outcome(pending).await, Err(Fault::Cancelled));
        assert!(f.launches.borrow().is_none());
        assert_eq!(host.status().phase, Phase::Disconnected);
    }
    #[tokio::test]
    async fn incomplete_old_drain_blocks_launch_until_explicit_recovery() {
        let (host, _) = connected(true, None).await;
        let old = host.status().generation;
        let f = Fixture::new(&host, CandidateOutcome::Ready);
        let pending = host
            .switch_with(profile(), |_| (f.candidate, f.ready, f.permit))
            .unwrap();
        f.prepare.send(()).unwrap();
        assert_eq!(outcome(pending).await, Err(Fault::Cleanup));
        assert!(f.launches.borrow().is_none());
        let failed = dispatch(Request::Observe, host.clone()).await.unwrap();
        assert_eq!(failed.generation, old);
        assert_eq!(failed.phase, Phase::Failed);
        assert!(failed.cleanup_failed);
        assert!(failed.outstanding.contains(&Resource::Child));
        assert_eq!(
            host.up(profile()).unwrap().await.unwrap(),
            Err(Fault::Conflict)
        );
        let down = dispatch(Request::Down, host.clone()).await.unwrap();
        assert_eq!(down.phase, Phase::Disconnected);
        assert!(down.outstanding.is_empty());
        assert!(host.status().owned.is_empty());
        assert!(f.launches.borrow().is_none());
    }
    #[tokio::test]
    async fn client_loss_does_not_cancel_accepted_launch_or_hide_start_failure() {
        let (host, _) = connected(false, None).await;
        let f = Fixture::new(&host, CandidateOutcome::SpawnFailed);
        let target = profile();
        let id = target.profile;
        let mut states = f.candidate.subscribe();
        drop(
            host.switch_with(target, |_| (f.candidate, f.ready, f.permit))
                .unwrap(),
        );
        f.prepare.send(()).unwrap();
        while states.recv().await.unwrap().phase != Phase::Failed {}
        let active = dispatch(Request::Status, host.clone()).await.unwrap();
        assert_eq!(active.profile, id);
        assert_eq!(active.phase, Phase::Failed);
        assert_eq!(active.failure, Some(Fault::Spawn));
        let old_at_launch = f.launches.borrow().clone().unwrap();
        assert_ne!(active.generation, old_at_launch.generation);
        assert!(old_at_launch.owned.is_empty());
        assert!(
            dispatch(Request::Down, host)
                .await
                .unwrap()
                .outstanding
                .is_empty()
        );
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tunnel_admission_tests {
    use super::*;
    use moth_core::lifecycle::{Event, Phase};

    #[tokio::test]
    async fn tunnel_failure_remains_visible_after_retirement() {
        let root = tempfile::tempdir().unwrap();
        let log = history::History::new(root.path().into());
        log.begin(
            "lab",
            None,
            history::Kind::Connect,
            history::Stage::Released,
        )
        .unwrap();
        let mut host = Host::new(Controller::with_runner(|_, _| async {}));
        host.history = Some(log.clone());
        let host = Arc::new(host);
        let mut input = Input::new(b"fixture-secret".to_vec(), "/".into());
        input.name = Some("lab".into());
        let runner = |_, effects: moth_core::controller::Effects| async move {
            effects.report(Event::Failure(Fault::TunnelHelperLost));
        };
        let result = host
            .start_tunnel_with(input, runner)
            .unwrap()
            .await
            .unwrap();
        assert_eq!(result, Err(Fault::TunnelHelperLost));
        assert!(!host.inspect().tunnel);
        let latest = log.render(None).unwrap();
        assert!(
            latest.contains("Tunnel") && latest.contains(Fault::TunnelHelperLost.guidance()),
            "{latest}"
        );
        assert!(latest.contains("Cleanup complete") && !latest.contains("fixture-secret"));
    }

    #[tokio::test]
    async fn shutdown_cancels_pending_tunnel_and_fences_reentry() {
        let host = Arc::new(Host::new(Controller::with_runner(|_, _| async {})));
        let input = Input::new(vec![1], "/".into());
        let runner = |_, mut effects: moth_core::controller::Effects| async move {
            effects.stop.changed().await.unwrap();
            effects.report(Event::Releasing);
        };
        let start = host.start_tunnel_with(input.clone(), runner).unwrap();
        let stop = host.terminate();
        assert!(outcome(stop).await.unwrap().owned.is_empty());
        assert!(outcome(start).await.is_err());
        assert!(!host.inspect().tunnel);
        assert!(host.start_tunnel_with(input, |_, _| async {}).is_err());
    }
    #[tokio::test]
    async fn concurrent_proxy_and_tunnel_cannot_steal_each_others_generation() {
        let host = Arc::new(Host::new(Controller::with_runner(|_, _| async {})));
        let input = Input::new(vec![1], "/".into());
        let proxy = host.reserve_proxy().unwrap();
        assert!(
            host.start_tunnel_with(input.clone(), |_, _| async {})
                .is_err()
        );
        drop(proxy);
        let runner = |_, mut effects: moth_core::controller::Effects| async move {
            effects.stop.changed().await.unwrap();
            effects.report(Event::Releasing);
        };
        let start = host.start_tunnel_with(input, runner).unwrap();
        assert!(host.reserve_proxy().is_err());
        assert!(host.inspect().tunnel);
        assert!(host.stop_tunnel().unwrap().await.unwrap().is_ok());
        assert!(start.await.unwrap().is_err());
        assert_eq!(host.status().phase, Phase::Disconnected);
        assert!(host.reserve_proxy().is_ok());
    }
    #[tokio::test]
    async fn late_cleanup_releases_admission_without_another_down() {
        let host = Arc::new(Host::new(Controller::with_runner(|_, _| async {})));
        let (tx, rx) = oneshot::channel();
        let mut rx = Some(rx);
        let runner = move |_, effects: moth_core::controller::Effects| {
            let rx = rx.take().unwrap();
            async move {
                effects.report(Event::CleanupFailed);
                rx.await.unwrap();
            }
        };
        let start = host
            .start_tunnel_with(Input::new(vec![1], "/".into()), runner)
            .unwrap();
        assert_eq!(start.await.unwrap(), Err(Fault::Cleanup));
        assert!(host.inspect().tunnel);
        tx.send(()).unwrap();
        timeout(Duration::from_secs(2), async {
            while host.inspect().tunnel {
                tokio::task::yield_now().await
            }
        })
        .await
        .unwrap();
        assert!(host.reserve_proxy().is_ok());
    }
}
