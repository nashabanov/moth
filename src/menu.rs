mod bridge;
pub(super) use bridge::run;
use moth_core::lifecycle::{Phase, ProfileRef};
use moth_transport::ipc::{Measurement, Status};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
enum State {
    Disconnected,
    Connecting,
    Connected,
    Disconnecting,
    Error,
    #[serde(rename = "Runtime unavailable")]
    Unavailable,
}

#[derive(Serialize)]
struct Row {
    name: String,
    profile: ProfileRef,
    active: bool,
    latency: Option<Measurement>,
}

#[derive(Serialize)]
struct View {
    busy: bool,
    version: u8,
    state: State,
    active: Option<Row>,
    rows: Vec<Row>,
    disconnect: bool,
    selectable: bool,
    message: Option<&'static str>,
}

impl Model {
    fn render(
        &mut self,
        control: Result<Option<&Status>, ()>,
        catalog: Option<Vec<(String, ProfileRef)>>,
        message: Option<&'static str>,
    ) -> View {
        let state = self.update(control);
        let status = control.ok().flatten();
        let ready = status.filter(|s| s.phase == Phase::Connected);
        let selected = ready.and_then(|s| s.profile);
        let row = |name, profile| Row {
            name,
            profile,
            active: selected == Some(profile),
            latency: status
                .and_then(|s| s.menu.as_ref())
                .and_then(|m| m.measurements.iter().find(|v| v.profile == profile))
                .copied(),
        };
        let active = ready.and_then(|s| Some(row(s.name.clone()?, s.profile?)));
        let tunnel = status.is_some_and(|s| s.tunnel);
        let message = message.or_else(|| match state {
            State::Unavailable => Some("Cannot reach Moth. Check moth status."),
            State::Error => Some("Connection failed. Check moth status."),
            _ if tunnel => Some("Manage the system tunnel with moth tunnel."),
            _ if catalog.is_none() => Some("Cannot read profiles. Check moth edit."),
            _ => None,
        });
        View {
            version: 1,
            busy: false,
            state,
            active,
            rows: catalog
                .unwrap_or_default()
                .into_iter()
                .map(|(name, p)| row(name, p))
                .collect(),
            disconnect: ready.is_some() && !tunnel,
            selectable: !tunnel
                && matches!(state, State::Connected | State::Disconnected | State::Error),
            message,
        }
    }
}

#[derive(Default)]
struct Model {
    uncertain: bool,
}

impl Model {
    fn update(&mut self, status: Result<Option<&Status>, ()>) -> State {
        match status {
            Ok(Some(s)) => {
                self.uncertain = s.phase != Phase::Disconnected;
                match s.phase {
                    Phase::Connected => State::Connected,
                    Phase::Disconnected => State::Disconnected,
                    Phase::Connecting => State::Connecting,
                    Phase::Disconnecting => State::Disconnecting,
                    Phase::Failed => State::Error,
                }
            }
            Ok(None) if !self.uncertain => State::Disconnected,
            _ => {
                self.uncertain = true;
                State::Unavailable
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use moth_core::lifecycle::Snapshot;
    use moth_transport::ipc::MenuData;
    #[test]
    fn control_loss_invalidates_a_ready_session_until_recovery() {
        let mut model = Model::default();
        let mut status = Status::from(Snapshot {
            phase: Phase::Connected,
            ..Default::default()
        });
        assert_eq!(model.update(Ok(Some(&status))), State::Connected);
        assert_eq!(model.update(Err(())), State::Unavailable);
        assert_eq!(model.update(Ok(None)), State::Unavailable);
        status.phase = Phase::Disconnected;
        assert_eq!(model.update(Ok(Some(&status))), State::Disconnected);
    }

    #[test]
    fn six_states_and_revision_specific_observations() {
        let mut model = Model::default();
        let a = ProfileRef {
            id: uuid::Uuid::new_v4(),
            revision: 1,
        };
        let b = ProfileRef { revision: 2, ..a };
        let mut status = Status::from(Snapshot {
            name: Some("Captured".into()),
            profile: Some(a),
            ..Default::default()
        });
        for (phase, label) in [
            (Phase::Disconnected, State::Disconnected),
            (Phase::Connecting, State::Connecting),
            (Phase::Connected, State::Connected),
            (Phase::Disconnecting, State::Disconnecting),
            (Phase::Failed, State::Error),
        ] {
            status.phase = phase;
            assert_eq!(model.update(Ok(Some(&status))), label);
        }
        status.phase = Phase::Connected;
        let rows = vec![("Saved".into(), a), ("Replacement".into(), b)];
        let empty = model.render(Ok(Some(&status)), Some(rows.clone()), None);
        assert!(empty.active.unwrap().latency.is_none());
        status.menu = Some(MenuData {
            instance: uuid::Uuid::new_v4(),
            measurements: vec![Measurement {
                profile: a,
                elapsed_ms: 17,
                completed_at_ms: 123,
            }],
        });
        for _ in 0..2 {
            let view = model.render(Ok(Some(&status)), Some(rows.clone()), Some("Switch failed"));
            let active = view.active.unwrap();
            assert_eq!(active.name, "Captured");
            assert_eq!(active.latency.unwrap().completed_at_ms, 123);
            assert!(view.rows[0].active);
            assert_eq!(view.rows[0].latency.unwrap().elapsed_ms, 17);
            assert!(!view.rows[1].active);
            assert!(view.rows[1].latency.is_none());
            assert_eq!(view.message, Some("Switch failed"));
        }
        let lost = model.render(Err(()), Some(rows), None);
        assert!(lost.active.is_none() && !lost.disconnect && lost.rows.iter().all(|r| !r.active));
    }
}
