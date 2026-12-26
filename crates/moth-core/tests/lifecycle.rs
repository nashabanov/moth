use moth_core::{lifecycle::*, observations::InputSource};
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
fn connected_generation_keeps_its_pinned_profile_revision_until_replacement() {
    let mut model = Model::default();
    let pinned = ProfileRef {
        id: uuid::Uuid::from_u128(1),
        revision: 7,
    };
    let mut original = input(b"{}", "/a");
    original.profile = Some(pinned);
    original.source = Some(InputSource::Json);
    let mut legacy = original.clone();
    legacy.source = None;
    let mut replacement = original.clone();
    let updated = ProfileRef {
        revision: 8,
        ..pinned
    };
    replacement.profile = Some(updated);
    replacement.source = Some(InputSource::ShareLink);

    assert_eq!(model.up(original.clone()), Up::Start);
    assert_eq!(model.up(legacy.clone()), Up::Join);
    let generation = model.status().generation;
    assert_eq!(model.status().profile, Some(pinned));
    model.observe(generation, Event::Spawned);
    model.observe(generation, Event::Ready(Duration::ZERO));
    assert_eq!(model.up(original), Up::Ready);
    assert_eq!(model.up(legacy), Up::Ready);
    assert_eq!(model.up(replacement.clone()), Up::Conflict);
    assert_eq!(model.status().profile, Some(pinned));
    assert_eq!(model.status().identity.source, Some(InputSource::Json));
    assert_eq!(model.status().generation, generation);

    assert_eq!(model.down(), Down::Drain { cancel_up: false });
    model.observe(generation, Event::Released(Resource::Child));
    model.observe(generation, Event::Released(Resource::Worker));
    assert_eq!(model.up(replacement), Up::Start);
    assert_ne!(model.status().generation, generation);
    assert_eq!(model.status().profile, Some(updated));
    assert_eq!(model.status().identity.source, Some(InputSource::ShareLink));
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
fn diagnostic_failures_and_late_results_cannot_change_session_readiness() {
    use moth_core::observations::{Check, CheckOutcome, CheckProgress, Protocol};
    let mut model = Model::default();
    let input = Input::new(Vec::new(), "/".into());
    assert_eq!(model.up(input.clone()), Up::Start);
    let old = model.status().generation;
    model.observe(old, Event::Protocol(Protocol::Socks5));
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
    assert_ne!(current, old);
    assert_eq!(model.status().observations, Default::default());

    let completed = model.begin_check().unwrap();
    let current_result = Check {
        observed_at_unix_ms: 21,
        outcome: CheckOutcome::Reachable,
        elapsed_ms: Some(3),
    };
    assert!(model.complete_check(completed, current_result));
    let pending = model.begin_check().unwrap();
    let expected = model.status().observations;
    assert_eq!(expected.check, Some(current_result));
    assert_eq!(expected.check_progress, Some(CheckProgress::Checking));

    assert!(!model.complete_check(cancelled, timed_out));
    assert_eq!(model.status().observations, expected);
    assert!(model.complete_check(pending, recovered));
}

#[test]
fn named_activation_publishes_only_the_ready_listener() {
    let mut model = Model::default();
    let mut chosen = input(b"fixture", "/");
    chosen.name = Some("office".into());
    assert_eq!(model.up(chosen), Up::Start);
    let generation = model.status().generation;
    let address = "127.0.0.1:19234".parse().unwrap();
    model.observe(generation, Event::Spawned);
    model.observe(generation, Event::Listener(address));
    model.observe(generation, Event::Ready(std::time::Duration::ZERO));
    assert_eq!(model.status().name.as_deref(), Some("office"));
    assert_eq!(model.status().endpoint, Some(address));
    model.down();
    assert!(model.status().endpoint.is_none());
}

#[test]
fn fault_guidance_names_the_failed_stage_and_a_next_check() {
    for (fault, observation, next) in [
        (Fault::Cancelled, "cancelled", "Check moth status"),
        (Fault::Conflict, "conflicts", "Wait for cleanup"),
        (
            Fault::InvalidConfig,
            "prepare the profile configuration",
            "Check the file",
        ),
        (
            Fault::DiscoveryTimeout,
            "discovery timed out",
            "locally accessible",
        ),
        (
            Fault::UnsupportedVersion,
            "verify the Xray version",
            "xray version",
        ),
        (Fault::Validation, "configuration check", "xray run -test"),
        (Fault::Spawn, "Could not start Xray", "permissions"),
        (
            Fault::ReadinessRejected,
            "proxy handshake failed",
            "listener speaks",
        ),
        (
            Fault::ReadinessTimeout,
            "confirm proxy readiness",
            "loopback listener",
        ),
        (Fault::Exited, "Xray stopped", "local engine and port"),
        (Fault::Cleanup, "Cleanup is incomplete", "Retry shutdown"),
        (
            Fault::ControllerClosed,
            "session controller closed",
            "restart",
        ),
    ] {
        let guidance = fault.guidance();
        assert!(
            guidance.contains(observation) && guidance.contains(next),
            "{fault:?}: {guidance}"
        );
    }
}

#[test]
fn captured_input_lives_until_the_last_resource_is_released() {
    let mut model = Model::default();
    let mut saved = input(b"original", "/private-fixture");
    let captured = std::sync::Arc::downgrade(&saved.bytes);
    saved.name = Some("office".into());
    saved.profile = Some(ProfileRef {
        id: uuid::Uuid::from_u128(1),
        revision: 1,
    });
    let mut replacement = saved.clone();
    replacement.profile.as_mut().unwrap().revision = 2;
    replacement.bytes = b"replacement".as_slice().into();
    assert_eq!(model.up(saved), Up::Start);
    let generation = model.status().generation;
    model.observe(generation, Event::Spawned);
    model.observe(generation, Event::Ready(Duration::ZERO));
    assert_eq!(model.up(replacement), Up::Conflict);
    assert_eq!(model.status().profile.unwrap().revision, 1);
    assert_eq!(&*captured.upgrade().unwrap(), b"original");
    assert_eq!(model.down(), Down::Drain { cancel_up: false });
    model.observe(generation, Event::Released(Resource::Child));
    assert!(captured.upgrade().is_some());
    model.observe(generation, Event::Released(Resource::Worker));
    assert!(captured.upgrade().is_none());
}

#[test]
fn worker_loss_during_drain_preserves_failure_and_late_acquisitions() {
    let mut m = Model::default();
    let stale = m.status().generation;
    m.up(input(b"x", "/a"));
    let g = m.status().generation;
    m.observe(g, Event::Acquired(Resource::Spawn));
    m.down();
    m.observe(g, Event::WorkerLost);
    m.observe(g, Event::Spawned);
    m.observe(g, Event::Ready(Duration::ZERO));
    m.observe(stale, Event::Released(Resource::Child));
    assert_eq!(m.status().ready_at, None);
    assert!(m.status().owned.contains(&Resource::Child));
    assert_eq!(m.status().failure, Some(Fault::Exited));
    m.observe(g, Event::CleanupFailed);
    assert_eq!(m.up(input(b"y", "/b")), Up::Conflict);
    m.down();
    m.observe(g, Event::Released(Resource::Child));
    m.observe(g, Event::Released(Resource::Worker));
    assert!(m.status().owned.is_empty());
}

#[test]
fn invalid_config_links_to_the_profile_guide() {
    assert!(Fault::InvalidConfig.guidance().contains("docs/profiles.md"));
}
