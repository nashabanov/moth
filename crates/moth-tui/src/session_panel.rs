use crate::{SessionField, activity::Activity};
use moth_core::{
    lifecycle::Fault,
    observations::{
        CheckOutcome, InputSource, Observations, OutboundProtocol, Protocol, Security, Transport,
    },
};
use moth_transport::ipc::Status;
use ratatui::{
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Paragraph, Wrap},
};

pub(super) struct SessionPanel<'a>(Vec<Line<'a>>);

impl<'a> SessionPanel<'a> {
    pub(super) fn new(
        status: Option<&Status>,
        availability: &'a str,
        now: Option<u64>,
        fields: &[SessionField],
    ) -> Self {
        Self(match status {
            Some(status) => session_lines(status, now, fields),
            None => vec![Line::from(availability)],
        })
    }

    pub(super) fn height(&self, width: u16) -> u16 {
        let inner_width = usize::from(width.saturating_sub(2).max(1));
        let rows = self
            .0
            .iter()
            .map(|line| line.width().max(1).div_ceil(inner_width));
        (rows.sum::<usize>() + 2).min(u16::MAX as usize) as u16
    }

    pub(super) fn widget(self) -> Paragraph<'a> {
        Paragraph::new(self.0)
            .block(Block::bordered().title("Session"))
            .wrap(Wrap { trim: true })
    }
}

fn session_lines(status: &Status, now: Option<u64>, fields: &[SessionField]) -> Vec<Line<'static>> {
    let (label, color) = match Activity::at(status, now) {
        Activity::Disconnected => ("Disconnected", Color::Gray),
        Activity::Connecting => ("Connecting", AMBER),
        Activity::Stopping => ("Stopping", AMBER),
        Activity::Failed => ("Failed", Color::Red),
        Activity::Unknown => ("Activity unknown", Color::Gray),
        Activity::Active => ("Active", Color::Green),
        Activity::Sending => ("Sending", AMBER),
        Activity::Receiving => ("Receiving", AMBER),
        Activity::Idle => ("Idle", AMBER),
    };
    let profile = status.profile.map_or_else(
        || "—".into(),
        |profile| format!("{} rev {}", profile.id, profile.revision),
    );
    let mut rows = vec![Line::from(vec![
        Span::raw("Session: "),
        Span::styled(label, Style::default().fg(color)),
        Span::raw(format!(
            "   generation {}   profile {profile}",
            status.generation
        )),
    ])];
    if let Some(fault) = status.failure
        && !(status.cleanup_failed && fault == Fault::Cleanup)
    {
        rows.push(Line::styled(
            format!("Failure: {fault:?}. {}", fault.guidance()),
            Style::default().fg(Color::Red),
        ));
    }
    if status.cleanup_failed {
        rows.push(Line::styled(
            "Cleanup failed. Retry shutdown using Stop.",
            Style::default().fg(Color::Red),
        ));
    }

    let ready = status
        .ready_at_unix_ms
        .map_or_else(|| "Unverified".into(), |ms| ms.to_string());
    let observations = status.observations.unwrap_or_else(|| Observations {
        check_progress: None,
        ..Default::default()
    });
    let inbound = match observations.protocol {
        Some(Protocol::Socks5) => "SOCKS5",
        Some(Protocol::Http) => "HTTP",
        None => "Unknown",
    };
    let identity = status.identity.unwrap_or_default();
    let source = match identity.source {
        Some(InputSource::Json) => "JSON",
        Some(InputSource::ShareLink) => "Manual share link",
        Some(InputSource::Subscription) => "Subscription",
        None => "Unknown",
    };
    let (outbound, transport, security) =
        identity
            .outbound
            .map_or(("Unknown", "Unknown", "Unknown"), |outbound| {
                let protocol = match outbound.protocol {
                    OutboundProtocol::Trojan => "Trojan",
                    OutboundProtocol::Vless => "VLESS",
                };
                let transport = match outbound.transport {
                    Transport::Tcp => "TCP",
                    Transport::Raw => "RAW",
                    Transport::Ws => "WebSocket",
                    Transport::Httpupgrade => "HTTPUpgrade",
                    Transport::Grpc => "gRPC",
                    Transport::Xhttp => "XHTTP",
                };
                let security = match outbound.security {
                    Security::None => "None",
                    Security::Tls => "TLS",
                    Security::Reality => "REALITY",
                };
                (protocol, transport, security)
            });
    let check_failed = observations
        .check
        .is_some_and(|check| check.outcome != CheckOutcome::Reachable);
    let show_check = fields.contains(&SessionField::LastCheck);
    if check_failed {
        rows.push(Line::styled(
            "Destination check failed",
            Style::default().fg(AMBER),
        ));
    }
    rows.push(Line::from(format!("Local ready: {ready}")));
    for group in [
        [
            (SessionField::Inbound, "Local inbound", inbound),
            (SessionField::Source, "Input", source),
        ]
        .as_slice(),
        &[
            (SessionField::Protocol, "Outbound", outbound),
            (SessionField::Transport, "Transport", transport),
            (SessionField::Security, "Security", security),
        ],
    ] {
        let shown: Vec<_> = group
            .iter()
            .filter(|(field, ..)| fields.contains(field))
            .map(|(_, label, value)| format!("{label}: {value}"))
            .collect();
        if !shown.is_empty() {
            rows.push(Line::from(shown.join("   ")));
        }
    }
    if show_check {
        let check = observations.display_check_at(now);
        rows.push(Line::from(format!("Check: {check}")));
        let progress = observations.display_check_progress();
        rows.push(Line::from(format!("Check progress: {progress}")));
    }
    if fields.contains(&SessionField::Traffic) {
        let traffic = observations
            .traffic
            .map_or_else(|| "Unavailable".into(), |traffic| traffic.to_string());
        rows.push(Line::from(format!("Traffic: {traffic}")));
    }
    rows
}

const AMBER: Color = Color::Rgb(255, 191, 0);

#[cfg(test)]
mod tests {
    use super::*;
    use moth_core::{
        lifecycle::{Phase, Snapshot},
        observations::{Bytes, Traffic},
    };
    use std::time::Duration;

    #[test]
    fn lifecycle_faults_take_precedence_over_the_activity_color() {
        let mut snapshot = Snapshot {
            phase: Phase::Connected,
            ready_at: Some(Duration::from_millis(1)),
            ..Default::default()
        };
        let sample = |at, received, sent| Traffic {
            observed_at_unix_ms: at,
            bytes: Some(Bytes { received, sent }),
            discontinuity: false,
        };
        let indicator = |snapshot| {
            session_lines(&Status::observed(snapshot), Some(100), &[])[0].spans[1].clone()
        };
        assert_eq!(
            indicator(snapshot.clone()),
            Span::styled("Activity unknown", Color::Gray)
        );
        snapshot.observations.previous_traffic = Some(sample(10, 1, 1));
        snapshot.observations.traffic = Some(sample(20, 2, 2));
        assert_eq!(
            indicator(snapshot.clone()),
            Span::styled("Active", Color::Green)
        );
        snapshot.observations.traffic = Some(sample(20, 1, 1));
        assert_eq!(indicator(snapshot.clone()), Span::styled("Idle", AMBER));
        snapshot.phase = Phase::Disconnecting;
        assert_eq!(indicator(snapshot.clone()), Span::styled("Stopping", AMBER));
        snapshot.cleanup_failed = true;
        assert_eq!(indicator(snapshot), Span::styled("Failed", Color::Red));
    }
}
