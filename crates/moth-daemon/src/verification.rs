use super::*;
use history::{Kind, Stage};
use ipc::Verification;
use moth_core::{
    lifecycle::{Generation, Phase},
    observations::VERIFY_URL,
};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::{
    sync::watch,
    time::{Instant, timeout_at},
};
use uuid::Uuid;

pub(super) struct Probe {
    pub info: Verification,
    pub cancel: watch::Sender<bool>,
    pub result: watch::Receiver<Option<Verification>>,
    pub isolated: Option<Arc<Controller>>,
}
pub(super) async fn finished(
    mut rx: watch::Receiver<Option<Verification>>,
) -> ipc::Result<Verification> {
    let result = rx
        .wait_for(Option::is_some)
        .await
        .map_err(|_| Error::Unavailable)?;
    result.clone().ok_or(Error::Unavailable)
}

impl Host {
    pub(super) fn verify(self: &Arc<Self>, input: Input) -> ipc::Result<Status> {
        self.verify_with(input, || {
            Controller::with_runner(|input, effects| moth_xray::run(input, effects, None))
        })
    }
    pub(super) fn verify_with(
        self: &Arc<Self>,
        input: Input,
        isolated: impl FnOnce() -> Controller,
    ) -> ipc::Result<Status> {
        let profile = input.profile.ok_or(Error::InvalidFrame)?;
        let name = input.name.clone().ok_or(Error::InvalidFrame)?;
        let mut state = self.state.lock().expect("daemon admission");
        if state.terminating
            || state.stops != 0
            || state.probe.is_some()
            || state.candidate.is_some()
        {
            return Err(Error::Busy);
        }
        let active = state.active.status();
        if active.cleanup_failed
            || active.observations.check_progress
                == Some(moth_core::observations::CheckProgress::Checking)
        {
            return Err(Error::Busy);
        }
        let borrowed = active.phase == Phase::Connected && active.profile == Some(profile);
        let controller = if borrowed {
            state.active.clone()
        } else {
            Arc::new(isolated())
        };
        let info = Verification {
            attempt: Uuid::new_v4(),
            name,
            profile,
            elapsed_ms: 0,
            completed_at_ms: None,
            outcome: None,
            failure: None,
        };
        let (cancel, interrupt) = watch::channel(false);
        let (done, result) = watch::channel(None);
        state.probe = Some(Probe {
            info: info.clone(),
            cancel,
            result,
            isolated: (!borrowed).then(|| controller.clone()),
        });
        let accepted = Status::from(active.clone()).with_verification(info.clone());
        let host = self.clone();
        let runtime = tokio::runtime::Handle::current();
        tokio::task::spawn_blocking(move || {
            runtime.block_on(async move {
                host.run_probe(
                    input,
                    controller,
                    borrowed.then_some(active.generation),
                    info,
                    interrupt,
                    done,
                )
                .await;
            })
        });
        Ok(accepted)
    }

    async fn run_probe(
        self: Arc<Self>,
        input: Input,
        controller: Arc<Controller>,
        borrowed: Option<Generation>,
        mut info: Verification,
        mut interrupt: watch::Receiver<bool>,
        done: watch::Sender<Option<Verification>>,
    ) {
        let start = Instant::now();
        let deadline = start + Duration::from_secs(30);
        let log = self.history.as_ref().and_then(|h| {
            h.begin_attempt(
                info.attempt,
                &info.name,
                Some(info.profile),
                Kind::Verify,
                Stage::Validated,
            )
            .ok()
        });
        let record = |stage| {
            if let Some(log) = &log {
                let _ = log.record(stage);
            }
        };
        let operation = async {
            let generation = if let Some(g) = borrowed {
                g
            } else {
                record(Stage::Starting);
                let mut retried = false;
                loop {
                    let temporary = config::temporary_input(input.clone())?;
                    let state = outcome(controller.start(temporary)).await;
                    match state {
                        Ok(snapshot) => {
                            if let Some(address) = snapshot.endpoint {
                                record(Stage::Ready(address));
                            }
                            break snapshot.generation;
                        }
                        Err(Fault::ProxyPortOccupied) if !retried => {
                            outcome(controller.stop()).await?;
                            retried = true;
                        }
                        Err(fault) => return Err(fault),
                    }
                }
            };
            record(Stage::Checking);
            let origin = VERIFY_URL.parse().map_err(|_| Fault::InvalidConfig)?;
            let checked =
                outcome(controller.check_profile(origin, info.profile, generation)).await?;
            checked.observations.check.ok_or(Fault::ControllerClosed)
        };
        let result = tokio::select! {
            biased;
            _=interrupt.wait_for(|cancel|*cancel)=>Err(Fault::Cancelled),
            value=timeout_at(deadline,operation)=>value.unwrap_or(Err(Fault::ReadinessTimeout)),
        };
        match result {
            Ok(check) => {
                info.outcome = Some(check.outcome);
                record(Stage::Checked(
                    check.outcome,
                    check.elapsed_ms.unwrap_or_default(),
                ));
            }
            Err(fault) => {
                info.failure = Some(fault);
                if fault != Fault::Cancelled {
                    record(Stage::Failed(fault));
                }
            }
        }
        let settled = if let Some(generation) = borrowed {
            if info.failure.is_some() {
                outcome(controller.cancel_check(info.profile, generation))
                    .await
                    .map(|_| ())
            } else {
                Ok(())
            }
        } else {
            record(Stage::Stopping);
            timeout(Duration::from_secs(5), outcome(controller.stop()))
                .await
                .unwrap_or(Err(Fault::Cleanup))
                .map(|_| ())
        };
        if settled.is_err() {
            info.failure = Some(Fault::Cleanup);
            record(Stage::CleanupFailed);
        } else if borrowed.is_none() {
            record(Stage::Released);
        }
        info.elapsed_ms = start.elapsed().as_millis() as u64;
        info.completed_at_ms = Some(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
        );
        let mut state = self.state.lock().expect("daemon admission");
        if settled.is_ok() && *interrupt.borrow() {
            info.failure = Some(Fault::Cancelled);
            info.outcome = None;
        }
        if settled.is_ok() {
            state.probe = None;
        } else if let Some(probe) = &mut state.probe {
            probe.info = info.clone();
        }
        if state.recent.len() == 32 {
            state.recent.pop_front();
        }
        state.recent.push_back(info.clone());
        drop(state);
        if settled.is_ok() {
            record(if info.failure == Some(Fault::Cancelled) {
                Stage::Cancelled
            } else {
                Stage::Finished(
                    info.outcome
                        .unwrap_or(moth_core::observations::CheckOutcome::Setup),
                )
            });
        }
        done.send_replace(Some(info));
    }
    pub(super) async fn verification_result(
        &self,
        token: Uuid,
        cancel: bool,
    ) -> ipc::Result<Status> {
        let waiting = {
            let state = self.state.lock().expect("daemon admission");
            if let Some(info) = state.recent.iter().find(|info| info.attempt == token) {
                return Ok(Status::from(state.snapshot()).with_verification(info.clone()));
            }
            let probe = state
                .probe
                .as_ref()
                .filter(|p| p.info.attempt == token)
                .ok_or(Error::InvalidFrame)?;
            if cancel {
                probe.cancel.send_replace(true);
            }
            probe.result.clone()
        };
        let verification = finished(waiting).await?;
        Ok(Status::from(self.status()).with_verification(verification))
    }
    pub(super) fn menu(&self) -> Status {
        let state = self.state.lock().expect("daemon admission");
        let mut status = self.inspect_locked(&state);
        let mut measurements = Vec::<ipc::Measurement>::new();
        for v in state.recent.iter().rev() {
            if let Some(completed_at_ms) = v.completed_at_ms
                && v.failure.is_none()
                && v.outcome == Some(moth_core::observations::CheckOutcome::Reachable)
                && !measurements.iter().any(|m| m.profile == v.profile)
            {
                measurements.push(ipc::Measurement {
                    profile: v.profile,
                    elapsed_ms: v.elapsed_ms,
                    completed_at_ms,
                });
            }
        }
        status.version = 8;
        status.menu = Some(ipc::MenuData {
            instance: self.instance,
            measurements,
        });
        status
    }
    pub(super) fn inspect(&self) -> Status {
        self.inspect_locked(&self.state.lock().expect("daemon admission"))
    }
    fn inspect_locked(&self, state: &Admission) -> Status {
        let mut status: Status = state.snapshot().into();
        status.tunnel = state.tunnel.is_some();
        status.switching_to = state
            .candidate
            .as_ref()
            .and_then(|candidate| candidate.status().name);
        status.history_unavailable = self
            .history
            .as_ref()
            .is_some_and(history::History::unavailable);
        status.verification = state
            .probe
            .as_ref()
            .map(|p| p.info.clone())
            .or_else(|| state.recent.back().cloned());
        status
    }
}

#[cfg(test)]
mod menu_tests {
    use super::*;
    use moth_core::{lifecycle::ProfileRef, observations::CheckOutcome};
    #[tokio::test]
    async fn passive_read_preserves_pending_check_and_retained_successes() {
        let host = Host::new(Controller::with_runner(|_, _| async {}));
        let mut v = Verification {
            attempt: Uuid::new_v4(),
            profile: ProfileRef {
                id: Uuid::new_v4(),
                revision: 1,
            },
            name: "A".into(),
            elapsed_ms: 15,
            completed_at_ms: Some(100),
            outcome: Some(CheckOutcome::Reachable),
            failure: None,
        };
        {
            let mut state = host.state.lock().unwrap();
            state.recent.push_back(v.clone());
            v.profile.revision = 2;
            state.recent.push_back(v.clone());
            v.outcome = Some(CheckOutcome::Timeout);
            state.recent.push_back(v.clone());
            v.completed_at_ms = None;
            v.outcome = None;
            state.probe = Some(Probe {
                info: v.clone(),
                cancel: watch::channel(false).0,
                result: watch::channel(None).1,
                isolated: None,
            });
        }
        let menu = host.menu().menu.unwrap();
        assert_eq!(menu.measurements.len(), 2);
        assert_eq!(menu.measurements[0].completed_at_ms, 100);
        assert_eq!(host.menu().menu.unwrap().instance, menu.instance);
        assert_eq!(host.inspect().verification.unwrap().attempt, v.attempt);
        assert!(
            !serde_json::to_string(&host.inspect())
                .unwrap()
                .contains("menu")
        );
        host.state.lock().unwrap().recent.pop_front();
        assert_eq!(host.menu().menu.unwrap().measurements.len(), 1);
    }
}
