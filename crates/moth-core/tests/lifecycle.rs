use moth_core::lifecycle::*;
use std::{path::PathBuf, time::Duration};

fn input(bytes: &[u8], context: &str) -> Input {
    Input::new(bytes.to_vec(), PathBuf::from(context))
}

#[test]
fn stop_during_spawn_settles_the_late_child_before_replying() {
    let mut model = Model::default();
    assert_eq!(model.up(input(b"{}", "/a")), Up::Start);
    let g = model.status().generation;
    model.observe(g, Event::Acquired(Resource::Snapshot));
    model.observe(g, Event::Acquired(Resource::Spawn));
    assert_eq!(model.down(), Down::Drain { cancel_up: true });
    assert_eq!(model.status().phase, Phase::Disconnecting);
    model.observe(g, Event::Spawned);
    model.observe(g, Event::Ready(Duration::from_secs(1)));
    assert_eq!(model.status().ready_at, None);
    assert!(model.status().owned.contains(&Resource::Child));
    model.observe(g, Event::Released(Resource::Child));
    model.observe(g, Event::Released(Resource::Snapshot));
    assert_eq!(model.status().phase, Phase::Disconnecting);
    model.observe(g, Event::Released(Resource::Worker));
    assert_eq!(model.status().phase, Phase::Disconnected);
}

#[test]
fn equivalent_starts_share_one_generation() {
    let mut m = Model::default();
    m.up(input(b"a", "/a"));
    let g = m.status().generation;
    assert_eq!(m.up(input(b"a", "/a")), Up::Join);
    for different in [input(b"b", "/a"), input(b"a", "/b")] {
        assert_eq!(m.up(different), Up::Conflict);
    }
    m.observe(g, Event::Spawned);
    m.observe(g, Event::Ready(Duration::from_secs(4)));
    assert_eq!(m.up(input(b"a", "/a")), Up::Ready);
    assert_eq!(m.status().generation, g);
}

#[test]
fn down_joins_drain_and_idle_down_succeeds() {
    let mut m = Model::default();
    assert_eq!(m.down(), Down::Done);
    m.up(input(b"a", "/a"));
    m.down();
    assert_eq!(m.down(), Down::Join);
    assert_eq!(m.up(input(b"a", "/a")), Up::Conflict);
}

#[test]
fn exit_and_deadline_invalidate_readiness_in_either_order() {
    for error in [Fault::Exited, Fault::ReadinessTimeout] {
        for success_first in [true, false] {
            let mut m = Model::default();
            m.up(input(b"a", "/a"));
            let g = m.status().generation;
            m.observe(g, Event::Spawned);
            if success_first {
                m.observe(g, Event::Ready(Duration::ZERO));
            }
            m.observe(g, Event::Failure(error));
            m.observe(g, Event::Ready(Duration::ZERO));
            assert_eq!(m.status().ready_at, None);
            m.observe(g, Event::Released(Resource::Child));
            m.observe(g, Event::Released(Resource::Worker));
            assert_eq!(m.status().phase, Phase::Failed);
            m.up(input(b"b", "/a"));
            m.observe(g, Event::Ready(Duration::ZERO));
            assert_eq!(m.status().phase, Phase::Connecting);
        }
    }
}

#[test]
fn failed_cleanup_retains_primary_cause_and_only_pending_resources() {
    let mut m = Model::default();
    m.up(input(b"a", "/a"));
    let g = m.status().generation;
    m.observe(g, Event::Spawned);
    m.observe(g, Event::Failure(Fault::Exited));
    m.observe(g, Event::Released(Resource::Child));
    m.observe(g, Event::CleanupFailed);
    assert_eq!(m.status().failure, Some(Fault::Exited));
    assert_eq!(
        m.status().owned.iter().copied().collect::<Vec<_>>(),
        vec![Resource::Worker]
    );
    assert_eq!(m.up(input(b"a", "/a")), Up::Conflict);
    assert_eq!(m.down(), Down::Drain { cancel_up: false });
    m.observe(g, Event::Released(Resource::Worker));
    assert_eq!(m.status().phase, Phase::Failed);
}

#[test]
fn diagnostic_failures_and_late_samples_cannot_change_session_readiness() {
    use moth_core::observations::{Bytes, Check, CheckOutcome, CheckProgress};
    let mut model = Model::default();
    let input = Input::new(Vec::new(), "/".into());
    assert_eq!(model.up(input.clone()), Up::Start);
    let old = model.status().generation;
    model.observe(old, Event::Spawned);
    model.observe(old, Event::Ready(Duration::ZERO));
    let timed_out = Check {
        observed_at_unix_ms: 7,
        outcome: CheckOutcome::Timeout,
        elapsed_ms: None,
    };
    let first = model.begin_check().unwrap();
    assert!(model.complete_check(first, timed_out));
    let next = model.begin_check().unwrap();
    assert_eq!(model.status().observations.check, Some(timed_out));
    assert_eq!(
        model.status().observations.check_progress,
        Some(CheckProgress::Checking)
    );
    let recovered = Check {
        observed_at_unix_ms: 9,
        outcome: CheckOutcome::Reachable,
        elapsed_ms: Some(1),
    };
    assert!(!model.complete_check(first, timed_out));
    assert!(model.complete_check(next, recovered));
    assert!(!model.complete_check(first, timed_out));
    assert_eq!(model.status().observations.check, Some(recovered));
    assert_eq!(
        model.status().observations.check_progress,
        Some(CheckProgress::Idle)
    );
    let cancelled = model.begin_check().unwrap();
    assert_eq!(model.status().phase, Phase::Connected);
    model.down();
    model.observe(old, Event::Released(Resource::Child));
    model.observe(old, Event::Released(Resource::Worker));
    model.up(input);
    let current = model.status().generation;
    model.observe(current, Event::Spawned);
    model.observe(current, Event::Ready(Duration::ZERO));
    assert!(!model.complete_check(cancelled, timed_out));
    model.observe(
        old,
        Event::Sample(
            8,
            Some(Bytes {
                received: 72,
                sent: 82,
            }),
        ),
    );
    assert_eq!(model.status().observations, Default::default());
}
