use crate::lifecycle::*;
use std::{future::Future, time::Duration};
use tokio::sync::{broadcast, mpsc, oneshot, watch};
use tokio::time::Instant;

type ResultSnapshot = Result<Snapshot, Fault>;
type Reply = oneshot::Sender<ResultSnapshot>;
enum Message {
    Up(Input, Reply),
    Down(Reply),
    Observation(Generation, Event),
    Finished(Generation),
    Budget(Generation, Instant, Fault),
    Client(Generation, Option<reqwest::Client>),
    Check(url::Url, Reply),
    Checked(Generation, crate::observations::Check),
    HostGone,
}

pub(crate) struct Effects {
    generation: Generation,
    events: mpsc::UnboundedSender<Message>,
    pub(crate) stop: watch::Receiver<u64>,
}

impl Effects {
    pub(crate) fn client(&self, client: Option<reqwest::Client>) {
        let _ = self.events.send(Message::Client(self.generation, client));
    }
    pub(crate) fn budget(&self, duration: Duration, cause: Fault) {
        let _ = self.events.send(Message::Budget(
            self.generation,
            Instant::now() + duration,
            cause,
        ));
    }
    pub(crate) fn report(&self, event: Event) {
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
    pub fn subscribe(&self) -> broadcast::Receiver<Snapshot> {
        self.transitions.subscribe()
    }
    pub fn start(&self, input: Input) -> oneshot::Receiver<ResultSnapshot> {
        let (reply, rx) = oneshot::channel();
        let _ = self.commands.send(Message::Up(input, reply));
        rx
    }
    pub fn check(&self, origin: url::Url) -> oneshot::Receiver<ResultSnapshot> {
        let (reply, rx) = oneshot::channel();
        let _ = self.commands.send(Message::Check(origin, reply));
        rx
    }
    pub fn stop(&self) -> oneshot::Receiver<ResultSnapshot> {
        let (reply, rx) = oneshot::channel();
        let _ = self.commands.send(Message::Down(reply));
        rx
    }

    pub(crate) fn with_runner<F, Fut>(run: F) -> Self
    where
        F: FnMut(Input, Effects) -> Fut + Send + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        Self::after(Generation::default(), run)
    }
    pub(crate) fn after<F, Fut>(generation: Generation, mut run: F) -> Self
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
            let mut client = None;
            let mut check = None;
            let mut waiter: Option<Reply> = None;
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
                    result=async{check.as_mut().expect("pending check").await},if check.is_some()=>Message::Checked(model.status().generation,result),
                };
                let was = model.status().phase;
                match message {
                    Message::Client(g, c) => {
                        if model.status().generation == g {
                            client = c;
                        }
                    }
                    Message::Check(origin, reply) => {
                        if model.status().phase != Phase::Connected || waiter.is_some() {
                            let _ = reply.send(Err(Fault::Conflict));
                        } else {
                            waiter = Some(reply);
                            check =
                                Some(Box::pin(crate::observations::check(client.clone(), origin)));
                        }
                    }
                    Message::Checked(g, result) => {
                        check = None;
                        model.observe(g, Event::Check(result));
                        if let Some(reply) = waiter.take() {
                            let _ = reply.send(Ok(model.status().clone()));
                        }
                    }
                    Message::Up(input, reply) => match model.up(input.clone()) {
                        Up::Start => {
                            client = None;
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
                    client = None;
                }
                if snapshot.phase != Phase::Connected
                    && let Some(reply) = waiter.take()
                {
                    check = None;
                    let _ = reply.send(Err(Fault::Cancelled));
                }
                published.send_replace(snapshot.clone());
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
    #[tokio::test]
    async fn serialized_admission_cancels_one_check_and_rejects_overlap() {
        let c = Controller::with_runner(|_, mut effects| async move {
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
        let down = c.stop();
        assert_eq!(overlap.await.unwrap(), Err(Fault::Conflict));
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
