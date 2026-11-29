use moth_core::{lifecycle::Phase, observations::Observations};
use moth_transport::ipc::Status;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Activity {
    Disconnected,
    Connecting,
    Stopping,
    Failed,
    Unknown,
    Active,
    Sending,
    Receiving,
    Idle,
}

impl Activity {
    pub(super) fn at(status: &Status, now: Option<u64>) -> Self {
        if status.failure.is_some() || status.cleanup_failed {
            return Self::Failed;
        }
        match status.phase {
            Phase::Disconnected => Self::Disconnected,
            Phase::Connecting => Self::Connecting,
            Phase::Disconnecting => Self::Stopping,
            Phase::Failed => Self::Failed,
            Phase::Connected if status.ready_at_unix_ms.is_some() => {
                Self::from_samples(status.observations, now).unwrap_or(Self::Unknown)
            }
            Phase::Connected => Self::Unknown,
        }
    }

    fn from_samples(observations: Option<Observations>, now: Option<u64>) -> Option<Self> {
        const FRESHNESS_MS: u64 = 3000;
        let observations = observations?;
        let previous = observations.previous_traffic?;
        let current = observations.traffic?;
        let now = now?;
        if current.discontinuity
            || current.observed_at_unix_ms > now
            || now.checked_sub(previous.observed_at_unix_ms)? > FRESHNESS_MS
            || current.observed_at_unix_ms <= previous.observed_at_unix_ms
        {
            return None;
        }
        let previous = previous.bytes?;
        let current = current.bytes?;
        let sent = current.sent.checked_sub(previous.sent)?;
        let received = current.received.checked_sub(previous.received)?;
        Some(match (sent > 0, received > 0) {
            (true, true) => Self::Active,
            (true, false) => Self::Sending,
            (false, true) => Self::Receiving,
            (false, false) => Self::Idle,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moth_core::{
        lifecycle::{Event, Input, Model, Resource},
        observations::Bytes,
    };
    use std::time::Duration;

    fn ready(model: &mut Model) {
        model.up(Input::new(Vec::new(), "/".into()));
        let generation = model.status().generation;
        model.observe(generation, Event::Spawned);
        model.observe(generation, Event::Ready(Duration::from_millis(1)));
    }

    fn sample(model: &mut Model, at: u64, bytes: Option<(u64, u64)>) {
        model.observe(
            model.status().generation,
            Event::Sample(at, bytes.map(|(received, sent)| Bytes { received, sent })),
        );
    }

    fn at(model: &Model, now: u64) -> Activity {
        Activity::at(&Status::observed(model.status().clone()), Some(now))
    }

    #[test]
    fn adjacent_directional_samples_expire_and_recover_after_a_gap_or_reset() {
        let mut model = Model::default();
        ready(&mut model);
        for (time, bytes, expected) in [
            (1000, Some((5, 7)), Activity::Unknown),
            (2000, Some((8, 10)), Activity::Active),
            (3000, Some((8, 10)), Activity::Idle),
            (4000, Some((8, 11)), Activity::Sending),
            (5000, Some((9, 11)), Activity::Receiving),
            (6000, Some((1, 12)), Activity::Unknown),
            (7000, Some((2, 13)), Activity::Active),
            (8000, None, Activity::Unknown),
            (9000, Some((3, 14)), Activity::Unknown),
            (10000, Some((5, 15)), Activity::Active),
            (11000, Some((5, 15)), Activity::Idle),
        ] {
            sample(&mut model, time, bytes);
            assert_eq!(at(&model, time), expected, "sample at {time} ms");
        }
        assert_eq!(at(&model, 13000), Activity::Idle);
        assert_eq!(at(&model, 13001), Activity::Unknown);
        assert_eq!(at(&model, 10999), Activity::Unknown);
        sample(&mut model, 15000, Some((6, 16)));
        assert_eq!(at(&model, 15000), Activity::Unknown);
        sample(&mut model, 15000, Some((7, 17)));
        assert_eq!(at(&model, 15000), Activity::Unknown);

        let old = model.status().generation;
        model.down();
        model.observe(old, Event::Released(Resource::Child));
        model.observe(old, Event::Released(Resource::Worker));
        ready(&mut model);
        sample(&mut model, 16000, Some((7, 19)));
        model.observe(
            old,
            Event::Sample(
                16100,
                Some(Bytes {
                    received: 8,
                    sent: 20,
                }),
            ),
        );
        assert_eq!(at(&model, 16100), Activity::Unknown);
        sample(&mut model, 17000, Some((8, 20)));
        assert_eq!(at(&model, 17000), Activity::Active);
    }
}
