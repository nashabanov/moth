use crate::lifecycle::*;
use std::{future::Future, time::Duration};
use tokio::sync::{broadcast, mpsc, oneshot, watch};
use tokio::time::Instant;

type ResultSnapshot = Result<Snapshot, Fault>;
type Reply = oneshot::Sender<ResultSnapshot>;
type CheckFuture = std::pin::Pin<Box<dyn Future<Output = crate::observations::Check> + Send>>;
type CheckOperation = Box<dyn Fn(url::Url) -> CheckFuture + Send>;

struct PendingCheck {
    id: CheckId,
    future: CheckFuture,
    reply: Reply,
}

enum Message {
    Up(Input, Reply),
    Down(Reply),
    Observation(Generation, Event),
    Finished(Generation),
    Budget(Generation, Instant, Fault),
    Checker(Generation, CheckOperation),
    Check(url::Url, Option<(ProfileRef, Generation)>, Reply),
    CancelCheck(ProfileRef, Generation, Reply),
    Checked(CheckId, crate::observations::Check),
    HostGone,
}

/// Generation-bound channel from a runner to its controller. Acquired handles stay
/// with the runner until it confirms release, including after cancellation.
pub struct Effects {
    observer: Option<Box<dyn Fn(Event) + Send + Sync>>,
    generation: Generation,
    events: mpsc::UnboundedSender<Message>,
    /// Each change requests cancellation or another attempt at outstanding cleanup.
    pub stop: watch::Receiver<u64>,
}

impl Effects {
    /// Install the reachability operation owned by this runner generation.
    pub fn set_checker<F, Fut>(&self, check: F)
    where
        F: Fn(url::Url) -> Fut + Send + 'static,
        Fut: Future<Output = crate::observations::Check> + Send + 'static,
    {
        let operation: CheckOperation = Box::new(move |origin| Box::pin(check(origin)));
        let _ = self
            .events
            .send(Message::Checker(self.generation, operation));
    }
    pub fn budget(&self, duration: Duration, cause: Fault) {
        self.budget_until(Instant::now() + duration, cause);
    }
    pub fn budget_until(&self, deadline: Instant, cause: Fault) {
        let _ = self
            .events
            .send(Message::Budget(self.generation, deadline, cause));
    }
    pub fn observe_events(&mut self, observer: impl Fn(Event) + Send + Sync + 'static) {
        self.observer = Some(Box::new(observer));
    }
    pub fn report(&self, event: Event) {
        if let Some(observer) = &self.observer {
            observer(event);
        }
        let _ = self
            .events
            .send(Message::Observation(self.generation, event));
    }
}

pub struct Controller {
    commands: mpsc::UnboundedSender<Message>,
    status: watch::Receiver<Snapshot>,
    transitions: broadcast::Sender<Snapshot>,
}

impl Controller {
    pub fn status(&self) -> Snapshot {
        self.status.borrow().clone()
    }
    /// Observe resource releases even when cleanup keeps the same lifecycle phase.
    pub fn watch_status(&self) -> watch::Receiver<Snapshot> {
        self.status.clone()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Snapshot> {
        self.transitions.subscribe()
    }
    pub fn start(&self, input: Input) -> oneshot::Receiver<ResultSnapshot> {
        let (reply, rx) = oneshot::channel();
        let _ = self.commands.send(Message::Up(input, reply));
        rx
    }
    pub fn check(&self, origin: url::Url) -> oneshot::Receiver<ResultSnapshot> {
        self.submit_check(origin, None)
    }
    pub fn check_profile(
        &self,
        origin: url::Url,
        profile: ProfileRef,
        generation: Generation,
    ) -> oneshot::Receiver<ResultSnapshot> {
        self.submit_check(origin, Some((profile, generation)))
    }
    fn submit_check(
        &self,
        origin: url::Url,
        expected: Option<(ProfileRef, Generation)>,
    ) -> oneshot::Receiver<ResultSnapshot> {
        let (reply, rx) = oneshot::channel();
        let _ = self.commands.send(Message::Check(origin, expected, reply));
        rx
    }
    pub fn cancel_check(
        &self,
        profile: ProfileRef,
        generation: Generation,
    ) -> oneshot::Receiver<ResultSnapshot> {
        let (tx, rx) = oneshot::channel();
        let _ = self
            .commands
            .send(Message::CancelCheck(profile, generation, tx));
        rx
    }
    pub fn stop(&self) -> oneshot::Receiver<ResultSnapshot> {
        let (reply, rx) = oneshot::channel();
        let _ = self.commands.send(Message::Down(reply));
        rx
    }

    pub fn with_runner<F, Fut>(run: F) -> Self
    where
        F: FnMut(Input, Effects) -> Fut + Send + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        Self::after(Generation::default(), run)
    }
    pub fn after<F, Fut>(generation: Generation, mut run: F) -> Self
    where
        F: FnMut(Input, Effects) -> Fut + Send + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        let model = Model::after(generation);
        let (tx, mut rx) = mpsc::unbounded_channel();
        let events = tx.clone();
        let (published, status) = watch::channel(model.status().clone());
        let (transitions, _) = broadcast::channel(32);
        let phases = transitions.clone();
        tokio::spawn(async move {
            let mut model = model;
            let mut starts = Vec::new();
            let mut stops = Vec::new();
            let mut cancel: Option<watch::Sender<u64>> = None;
            let mut deadline = None;
            let mut timeout_cause = Fault::Cleanup;
            let mut checker: Option<CheckOperation> = None;
            let mut check: Option<PendingCheck> = None;
            let mut host_gone = false;
            loop {
                let message = tokio::select! {
                    biased;
                    _ = wait_for_deadline(deadline) => {
                        deadline = None;
                        let event = if timeout_cause == Fault::Cleanup {
                            Event::CleanupFailed
                        } else {
                            if let Some(signal) = &cancel {
                                signal.send_modify(|attempt| *attempt += 1);
                            }
                            Event::Failure(timeout_cause)
                        };
                        Message::Observation(model.status().generation, event)
                    }
                    Some(message) = rx.recv() => message,
                    completed = async {
                        let check = check.as_mut().expect("pending check");
                        Message::Checked(check.id, check.future.as_mut().await)
                    }, if check.is_some() => completed,
                };
                let was = model.status().phase;
                let mut check_reply = None;
                match message {
                    Message::Checker(g, operation) => {
                        if model.status().generation == g {
                            checker = Some(operation);
                        }
                    }
                    Message::Check(origin, expected, reply) => {
                        let status = model.status();
                        if expected.is_some_and(|(profile, generation)| {
                            status.profile != Some(profile) || status.generation != generation
                        }) {
                            let _ = reply.send(Err(Fault::Conflict));
                        } else if let Some(operation) = &checker {
                            match model.begin_check() {
                                Ok(id) => {
                                    check = Some(PendingCheck {
                                        id,
                                        future: operation(origin),
                                        reply,
                                    })
                                }
                                Err(fault) => {
                                    let _ = reply.send(Err(fault));
                                }
                            }
                        } else {
                            let _ = reply.send(Err(Fault::Conflict));
                        }
                    }
                    Message::CancelCheck(profile, generation, reply) => {
                        if model.status().profile == Some(profile)
                            && model.status().generation == generation
                            && let Some(pending) = check.take()
                        {
                            model.clear_pending_check();
                            let _ = pending.reply.send(Err(Fault::Cancelled));
                        }
                        let _ = reply.send(Ok(model.status().clone()));
                    }
                    Message::Checked(id, result) => {
                        if model.complete_check(id, result)
                            && let Some(completed) = check.take()
                        {
                            check_reply = Some((completed.reply, Ok(model.status().clone())));
                        }
                    }
                    Message::Up(input, reply) => match model.up(input.clone()) {
                        Up::Start => {
                            checker = None;
                            starts.push(reply);
                            let generation = model.status().generation;
                            let (signal, stop) = watch::channel(0);
                            cancel = Some(signal);
                            deadline = Some(Instant::now() + Duration::from_secs(5));
                            timeout_cause = Fault::DiscoveryTimeout;
                            let runtime = tokio::runtime::Handle::current();
                            let future = run(
                                input,
                                Effects {
                                    observer: None,
                                    generation,
                                    events: events.clone(),
                                    stop,
                                },
                            );
                            // OS spawn and filesystem calls may block. Keep them off the controller reactor.
                            let worker =
                                tokio::task::spawn_blocking(move || runtime.block_on(future));
                            let events = events.clone();
                            tokio::spawn(async move {
                                let event = if worker.await.is_ok() {
                                    Message::Finished(generation)
                                } else {
                                    Message::Observation(generation, Event::CleanupFailed)
                                };
                                let _ = events.send(event);
                            });
                        }
                        Up::Join => {
                            starts.retain(|waiter| !waiter.is_closed());
                            starts.push(reply);
                        }
                        Up::Ready => {
                            let _ = reply.send(Ok(model.status().clone()));
                        }
                        Up::Conflict => {
                            let _ = reply.send(Err(Fault::Conflict));
                        }
                    },
                    Message::Budget(g, at, cause) => {
                        if model.status().phase == Phase::Connecting
                            && model.status().generation == g
                        {
                            deadline = Some(at);
                            timeout_cause = cause;
                        }
                    }
                    Message::Finished(g) => model.observe(g, Event::Released(Resource::Worker)),
                    Message::Observation(g, e) => model.observe(g, e),
                    Message::Down(_) | Message::HostGone => {
                        if let Message::Down(reply) = message {
                            stops.retain(|waiter: &Reply| !waiter.is_closed());
                            stops.push(reply)
                        } else {
                            host_gone = true
                        }
                        match model.down() {
                            Down::Drain { cancel_up } => {
                                published.send_replace(model.status().clone());
                                if cancel_up {
                                    resolve(&mut starts, Err(Fault::Cancelled));
                                }
                                if let Some(tx) = &cancel {
                                    tx.send_modify(|v| *v += 1);
                                }
                            }
                            Down::Done => resolve(&mut stops, Ok(model.status().clone())),
                            Down::Join => {}
                        }
                    }
                }
                let snapshot = model.status();
                if was == Phase::Connected && snapshot.phase != Phase::Connected {
                    checker = None;
                }
                if snapshot.phase != Phase::Connected
                    && let Some(cancelled) = check.take()
                {
                    drop(cancelled.future);
                    check_reply = Some((cancelled.reply, Err(Fault::Cancelled)));
                }
                published.send_replace(snapshot.clone());
                if let Some((reply, result)) = check_reply {
                    let _ = reply.send(result);
                }
                if was != snapshot.phase {
                    let _ = phases.send(snapshot.clone());
                }
                if snapshot.phase == Phase::Disconnecting && was != Phase::Disconnecting {
                    timeout_cause = Fault::Cleanup;
                    deadline = Some(Instant::now() + Duration::from_secs(5));
                }
                if snapshot.phase == Phase::Connected {
                    deadline = None;
                    resolve(&mut starts, Ok(snapshot.clone()));
                }
                if matches!(snapshot.phase, Phase::Disconnected | Phase::Failed) {
                    deadline = None;
                    resolve(&mut starts, Err(snapshot.failure.unwrap_or(Fault::Cleanup)));
                    let outcome = if snapshot.cleanup_failed {
                        Err(Fault::Cleanup)
                    } else {
                        Ok(snapshot.clone())
                    };
                    resolve(&mut stops, outcome);
                    if snapshot.owned.is_empty() {
                        cancel = None;
                        if host_gone {
                            break;
                        }
                    }
                }
            }
        });
        Self {
            commands: tx,
            status,
            transitions,
        }
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        let _ = self.commands.send(Message::HostGone);
    }
}

async fn wait_for_deadline(deadline: Option<Instant>) {
    match deadline {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

fn resolve(waiters: &mut Vec<Reply>, result: ResultSnapshot) {
    for waiter in waiters.drain(..) {
        let _ = waiter.send(result.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lifecycle::{Phase, Resource};
    use tokio::sync::oneshot;

    #[tokio::test]
    async fn stage_deadline_cancels_a_suspended_effect() {
        let c = Controller::with_runner(|_, mut effects| async move {
            effects.budget(Duration::ZERO, Fault::Validation);
            effects.stop.changed().await.unwrap();
        });
        assert_eq!(
            c.start(Input::new(vec![], "/".into())).await.unwrap(),
            Err(Fault::Validation)
        );
        assert!(c.status().owned.is_empty());
    }
    #[tokio::test]
    async fn late_child_is_drained_after_all_start_waiters_are_cancelled() {
        let (started, entered) = oneshot::channel();
        let (release, held) = oneshot::channel();
        let (reap, reaping) = oneshot::channel();
        let mut fixture = Some((started, held, reaping));
        let c = Controller::with_runner(move |_, effects| {
            let (started, held, reaping) = fixture.take().unwrap();
            async move {
                effects.report(Event::Acquired(Resource::Spawn));
                started.send(()).unwrap();
                held.await.unwrap();
                effects.report(Event::Spawned);
                reaping.await.unwrap();
                effects.report(Event::Released(Resource::Child));
            }
        });
        let input = Input::new(vec![1], "/".into());
        let first = c.start(input.clone());
        entered.await.unwrap();
        drop(c.start(input.clone()));
        let second = c.start(input);
        let stop = c.stop();
        let joined = c.stop();
        assert_eq!(first.await.unwrap(), Err(Fault::Cancelled));
        assert_eq!(second.await.unwrap(), Err(Fault::Cancelled));
        assert_eq!(c.status().phase, Phase::Disconnecting);
        release.send(()).unwrap();
        reap.send(()).unwrap();
        assert!(stop.await.unwrap().is_ok());
        assert!(joined.await.unwrap().is_ok());
        assert_eq!(c.status().phase, Phase::Disconnected);
    }
}

#[cfg(test)]
mod diagnostic_tests {
    use super::*;
    use crate::observations::{Check, CheckOutcome, CheckProgress};
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn profile_check_admission_requires_the_exact_generation_and_revision() {
        let invocations = std::sync::Arc::new(AtomicUsize::new(0));
        let count = invocations.clone();
        let controller = Controller::with_runner(move |_, mut effects| {
            let count = count.clone();
            async move {
                effects.set_checker(move |_| {
                    count.fetch_add(1, Ordering::Relaxed);
                    async {
                        Check {
                            observed_at_unix_ms: 5,
                            outcome: CheckOutcome::Reachable,
                            elapsed_ms: Some(2),
                        }
                    }
                });
                effects.report(Event::Spawned);
                effects.report(Event::Ready(Duration::ZERO));
                effects.stop.changed().await.unwrap();
                effects.report(Event::Released(Resource::Child));
            }
        });
        let profile = ProfileRef {
            id: uuid::Uuid::from_u128(1),
            revision: 7,
        };
        let mut input = Input::new(vec![], "/".into());
        input.profile = Some(profile);
        let started = controller.start(input).await.unwrap().unwrap();
        let origin = crate::observations::origin("https://localhost").unwrap();
        for (profile, generation) in [
            (profile, Generation::default()),
            (
                ProfileRef {
                    revision: 6,
                    ..profile
                },
                started.generation,
            ),
            (
                ProfileRef {
                    id: uuid::Uuid::from_u128(2),
                    ..profile
                },
                started.generation,
            ),
        ] {
            assert_eq!(
                controller
                    .check_profile(origin.clone(), profile, generation)
                    .await
                    .unwrap(),
                Err(Fault::Conflict),
            );
        }
        assert_eq!(invocations.load(Ordering::Relaxed), 0);
        let observed = controller
            .check_profile(origin, profile, started.generation)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(observed.observations.check.unwrap().elapsed_ms, Some(2));
        assert_eq!(invocations.load(Ordering::Relaxed), 1);
        controller.stop().await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn admitted_check_is_visible_after_its_waiter_exits() {
        let invocations = std::sync::Arc::new(AtomicUsize::new(0));
        let (admitted, mut checks) = mpsc::unbounded_channel();
        let c = Controller::with_runner({
            let invocations = invocations.clone();
            move |_, mut effects| {
                let admitted = admitted.clone();
                let invocations = invocations.clone();
                async move {
                    effects.set_checker(move |_| {
                        invocations.fetch_add(1, Ordering::Relaxed);
                        let (complete, result) = oneshot::channel();
                        admitted.send(complete).unwrap();
                        async move { result.await.unwrap() }
                    });
                    effects.report(Event::Spawned);
                    effects.report(Event::Ready(Duration::ZERO));
                    effects.stop.changed().await.unwrap();
                    effects.report(Event::Released(Resource::Child));
                }
            }
        });
        let origin = crate::observations::origin("https://localhost").unwrap();
        let started = c
            .start(Input::new(vec![], "/".into()))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(c.status(), started);
        assert_eq!(invocations.load(Ordering::Relaxed), 0);

        let first = c.check(origin.clone());
        let previous = Check {
            observed_at_unix_ms: 7,
            outcome: CheckOutcome::Reachable,
            elapsed_ms: Some(1),
        };
        checks.recv().await.unwrap().send(previous).unwrap();
        assert_eq!(
            first.await.unwrap().unwrap().observations.check,
            Some(previous)
        );

        let second = c.check(origin.clone());
        let pending = checks.recv().await.unwrap();
        drop(second);
        assert_eq!(c.check(origin).await.unwrap(), Err(Fault::CheckInProgress));
        let snapshot = c.status();
        assert_eq!(
            snapshot.observations.check_progress,
            Some(CheckProgress::Checking)
        );
        assert_eq!(snapshot.observations.check, Some(previous));
        assert_eq!(c.status(), snapshot);
        assert_eq!(invocations.load(Ordering::Relaxed), 2);

        let stopped = c.stop().await.unwrap().unwrap();
        assert_eq!(
            stopped.observations.check_progress,
            Some(CheckProgress::Idle)
        );
        assert!(pending.send(previous).is_err());
    }

    #[tokio::test]
    async fn serialized_admission_cancels_one_check_and_rejects_overlap() {
        let c = Controller::with_runner(|_, mut effects| async move {
            effects.set_checker(|_| std::future::pending());
            effects.report(Event::Spawned);
            effects.report(Event::Ready(Duration::ZERO));
            effects.stop.changed().await.unwrap();
            effects.report(Event::Released(Resource::Child));
        });
        let origin = crate::observations::origin("https://localhost").unwrap();
        let input = Input::new(vec![], "/".into());
        c.start(input.clone()).await.unwrap().unwrap();
        let first = c.check(origin.clone());
        let overlap = c.check(origin);
        assert_eq!(overlap.await.unwrap(), Err(Fault::CheckInProgress));
        let down = c.stop();
        assert_eq!(first.await.unwrap(), Err(Fault::Cancelled));
        down.await.unwrap().unwrap();
        assert!(
            c.start(input)
                .await
                .unwrap()
                .unwrap()
                .observations
                .check
                .is_none()
        );
        c.stop().await.unwrap().unwrap();
    }
}
