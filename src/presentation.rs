use moth_core::{
    lifecycle::{Fault, Phase, Reachability, Resource},
    observations::{CheckOutcome, CheckProgress, Protocol},
};
use moth_transport::ipc::Status;
use std::io::{self, IsTerminal, Write};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;
use uuid::Uuid;

#[derive(Clone, Copy, Default)]
pub(crate) struct Output {
    pub width: Option<usize>,
    pub color: bool,
    pub now: Option<u64>,
}

pub(crate) struct ListRow {
    pub label: String,
    pub id: Uuid,
    pub source: Option<String>,
}

impl Output {
    pub fn stdout() -> Self {
        let terminal = io::stdout().is_terminal();
        Self {
            width: terminal.then(|| {
                rustix::termios::tcgetwinsize(io::stdout())
                    .ok()
                    .map(|size| usize::from(size.ws_col))
                    .filter(|width| *width > 0)
                    .unwrap_or(80)
            }),
            color: terminal
                && std::env::var_os("NO_COLOR").is_none()
                && std::env::var_os("TERM").is_some_and(|term| term != "dumb"),
            now: None,
        }
    }

    pub fn status(
        self,
        mut out: impl Write,
        status: &Status,
        name: Option<&str>,
    ) -> io::Result<()> {
        let (phase, color) = match status.phase {
            Phase::Disconnected => ("Disconnected", 90),
            Phase::Connecting => ("Connecting", 33),
            Phase::Connected => ("Connected", 32),
            Phase::Disconnecting => ("Disconnecting", 33),
            Phase::Failed => ("Failed", 31),
        };
        let name = name.map(safe_label).filter(|name| !name.trim().is_empty());
        let profile = status.profile.map(|profile| profile.id.to_string());
        let identity = name.as_deref().or(profile.as_deref());
        if self.color {
            write!(out, "\x1b[{color}m{phase}\x1b[0m")?;
        } else {
            write!(out, "{phase}")?;
        }
        if let Some(identity) = identity {
            if self.fits(phase.width() + 3 + identity.width()) {
                writeln!(out, " · {identity}")?;
            } else {
                writeln!(out)?;
                if name.is_some() {
                    self.label(&mut out, "  ", identity)?;
                } else {
                    writeln!(out, "  {identity}")?;
                }
            }
        } else {
            writeln!(out)?;
        }

        if status.phase != Phase::Disconnected || !status.outstanding.is_empty() {
            self.detail(&mut out, "Generation", &status.generation.to_string())?;
        }
        if name.is_some()
            && let Some(profile) = &profile
        {
            self.detail(&mut out, "Profile ID", profile)?;
        }
        if let Some(fault) = status.failure {
            self.detail(
                &mut out,
                "Failure",
                &format!("{} {}", fault_label(fault), fault.guidance()),
            )?;
        }
        if status.cleanup_failed
            || (status.phase == Phase::Failed && !status.outstanding.is_empty())
        {
            let action = if status.cleanup_failed {
                "Cleanup failed. Retry moth down to release outstanding resources."
            } else {
                "Run moth down to release outstanding resources."
            };
            self.detail(&mut out, "Cleanup", action)?;
            if !status.outstanding.is_empty() {
                let resources: Vec<_> = status
                    .outstanding
                    .iter()
                    .copied()
                    .map(resource_label)
                    .collect();
                self.detail(&mut out, "Outstanding", &resources.join(", "))?;
            }
        } else if status.phase == Phase::Disconnecting {
            self.detail(&mut out, "Cleanup", "In progress")?;
        }

        let observations = status.observations;
        if status.phase != Phase::Disconnected || status.ready_at_unix_ms.is_some() {
            let readiness = if status.ready_at_unix_ms.is_none() {
                "Unverified"
            } else if status.phase == Phase::Connected {
                "Ready"
            } else {
                "Previously verified"
            };
            let protocol = match observations.and_then(|details| details.protocol) {
                Some(Protocol::Http) => " · HTTP",
                Some(Protocol::Socks5) => " · SOCKS5",
                None => "",
            };
            self.detail(&mut out, "Local proxy", &format!("{readiness}{protocol}"))?;
        }
        if let Some(details) = observations {
            if status.phase != Phase::Disconnected || details.check.is_some() {
                let check = match details.check {
                    Some(check) => {
                        let mut description = check_label(check.outcome).to_owned();
                        if let Some(elapsed) = check.elapsed_ms {
                            description.push_str(&format!(" · {elapsed} ms"));
                        }
                        if let Some(age) = self.age(check.observed_at_unix_ms) {
                            description.push_str(&format!(" · {age}"));
                        }
                        description
                    }
                    None => "Untested".into(),
                };
                self.detail(&mut out, "Last check", &check)?;
                if let Some(check) = details.check
                    && self.age(check.observed_at_unix_ms).is_none()
                {
                    self.detail(
                        &mut out,
                        "Check time",
                        &unix_millis(check.observed_at_unix_ms),
                    )?;
                }
                let progress = match details.check_progress {
                    Some(CheckProgress::Checking) => "Checking",
                    Some(CheckProgress::Idle) => "Idle",
                    None => "Unknown",
                };
                self.detail(&mut out, "Check progress", progress)?;
            }
            if let Some(sample) = details.traffic {
                let mut summary = sample.bytes.map_or_else(
                    || "Unavailable".into(),
                    |bytes| {
                        format!(
                            "Received {} · Sent {}",
                            size(bytes.received),
                            size(bytes.sent)
                        )
                    },
                );
                if sample.discontinuity {
                    summary.push_str(" · Sample gap");
                }
                if let Some(age) = self.age(sample.observed_at_unix_ms) {
                    summary.push_str(&format!(" · {age}"));
                }
                self.detail(&mut out, "Process traffic", &summary)?;
                if self.age(sample.observed_at_unix_ms).is_none() {
                    self.detail(
                        &mut out,
                        "Sample time",
                        &unix_millis(sample.observed_at_unix_ms),
                    )?;
                }
            }
        } else if status.end_to_end != Reachability::Untested {
            let check = match status.end_to_end {
                Reachability::Reachable => "Passed",
                Reachability::CheckFailed => "Failed",
                Reachability::Untested => unreachable!(),
            };
            self.detail(&mut out, "Last check", check)?;
        }
        Ok(())
    }

    pub fn list(self, mut out: impl Write, rows: impl Iterator<Item = ListRow>) -> io::Result<()> {
        if self.width.is_none() {
            for row in rows {
                write!(out, "{}\t{}", row.id, row.label)?;
                if let Some(source) = row.source {
                    write!(out, "\t{source}")?;
                }
                writeln!(out)?;
            }
            return Ok(());
        }
        let rows: Vec<_> = rows
            .map(|row| ListRow {
                label: safe_label(&row.label),
                ..row
            })
            .collect();
        if rows.is_empty() {
            return Ok(());
        }

        const ID_WIDTH: usize = 36;
        const GAP: &str = "   ";
        let label_width = rows.iter().map(|row| row.label.width()).fold(4, usize::max);
        let source_width = rows
            .iter()
            .filter_map(|row| row.source.as_deref())
            .map(str::len)
            .max();
        let table_width =
            label_width + GAP.len() + ID_WIDTH + source_width.map_or(0, |width| 2 + width.max(6));
        if self.fits(table_width) {
            write!(out, "{:<label_width$}{GAP}{:<ID_WIDTH$}", "Name", "ID")?;
            if source_width.is_some() {
                writeln!(out, "  Source")?;
            } else {
                writeln!(out)?;
            }
            for row in rows {
                let padding = label_width - row.label.width();
                write!(out, "{}{:padding$}{GAP}{}", row.label, "", row.id)?;
                if let Some(source) = row.source {
                    write!(out, "  {source}")?;
                }
                writeln!(out)?;
            }
        } else {
            for row in rows {
                self.label(&mut out, "", &row.label)?;
                writeln!(out, "  {}", row.id)?;
                if let Some(source) = row.source {
                    self.detail(&mut out, "  Source", &source)?;
                }
            }
        }
        Ok(())
    }

    fn label(self, out: &mut impl Write, prefix: &str, text: &str) -> io::Result<()> {
        let mut width = prefix.width();
        write!(out, "{prefix}")?;
        for grapheme in text.graphemes(true) {
            if !self.fits(width + grapheme.width()) && width > prefix.width() {
                write!(out, "\n{prefix}")?;
                width = prefix.width();
            }
            write!(out, "{grapheme}")?;
            width += grapheme.width();
        }
        writeln!(out)
    }

    fn age(self, observed: u64) -> Option<String> {
        let elapsed = self.now?.checked_sub(observed)?;
        Some(match elapsed {
            0..=999 => format!("{elapsed} ms ago"),
            1_000..=59_999 => format!("{} s ago", elapsed / 1_000),
            60_000..=3_599_999 => format!("{} min ago", elapsed / 60_000),
            _ => format!("{} h ago", elapsed / 3_600_000),
        })
    }

    fn fits(self, cells: usize) -> bool {
        self.width.is_none_or(|width| cells <= width)
    }

    fn detail(self, out: &mut impl Write, label: &str, value: &str) -> io::Result<()> {
        const LABEL_WIDTH: usize = 17;
        if self.fits(LABEL_WIDTH + value.width()) {
            writeln!(out, "{label:<LABEL_WIDTH$}{value}")
        } else {
            writeln!(out, "{label}")?;
            self.wrap(out, "  ", value)
        }
    }

    fn wrap(self, out: &mut impl Write, prefix: &str, text: &str) -> io::Result<()> {
        let mut cells = 0;
        write!(out, "{prefix}")?;
        for word in text.split_whitespace() {
            let width = word.width();
            if cells == 0 {
                write!(out, "{word}")?;
                cells = prefix.width() + width;
            } else if self.fits(cells + 1 + width) {
                write!(out, " {word}")?;
                cells += 1 + width;
            } else {
                write!(out, "\n{prefix}{word}")?;
                cells = prefix.width() + width;
            }
        }
        writeln!(out)
    }
}

fn safe_label(value: &str) -> String {
    value
        .chars()
        .map(|c| match c {
            '\u{061c}'
            | '\u{200e}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}' => '�',
            c if c.is_control() => '�',
            c => c,
        })
        .collect()
}

fn unix_millis(at: u64) -> String {
    format!("{at} ms since Unix epoch")
}

fn resource_label(resource: Resource) -> &'static str {
    match resource {
        Resource::Worker => "session worker",
        Resource::Snapshot => "private config copy",
        Resource::Helper => "helper process",
        Resource::Sampler => "traffic sampler",
        Resource::Spawn => "pending Xray launch",
        Resource::Child => "Xray process",
        Resource::Probe => "readiness probe",
    }
}

fn size(bytes: u64) -> String {
    const UNITS: [&str; 7] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];
    let mut unit = 0;
    let mut value = bytes as f64;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if value < 10.0 && value.fract() != 0.0 {
        format!("{value:.1} {}", UNITS[unit])
    } else {
        format!("{value:.0} {}", UNITS[unit])
    }
}

pub(crate) fn check_label(outcome: CheckOutcome) -> &'static str {
    match outcome {
        CheckOutcome::Reachable => "Passed",
        CheckOutcome::Timeout => "Timed out",
        CheckOutcome::Connection => "Connection failed",
        CheckOutcome::Response => "Unexpected HTTP response",
        CheckOutcome::Setup => "Could not start check",
    }
}

pub(crate) fn fault_label(fault: Fault) -> &'static str {
    match fault {
        Fault::Cancelled => "Session cancelled.",
        Fault::Conflict => "Session change conflicts with current work.",
        Fault::CheckInProgress => "Check in progress.",
        Fault::InvalidConfig => "Invalid Xray configuration.",
        Fault::MissingBinary => "Xray executable missing.",
        Fault::DiscoveryTimeout => "Xray discovery timed out.",
        Fault::UnsupportedVersion => "Unsupported Xray version.",
        Fault::Validation => "Xray rejected the configuration.",
        Fault::Spawn => "Could not launch Xray.",
        Fault::EndpointConflict => "Proxy ownership could not be verified.",
        Fault::ProxyPortOccupied => "Proxy port already in use.",
        Fault::ReadinessRejected => "Local proxy readiness check rejected.",
        Fault::ReadinessTimeout => "Local proxy readiness check timed out.",
        Fault::Exited => "Xray exited.",
        Fault::Cleanup => "Session cleanup failed.",
        Fault::ControllerClosed => "Session controller closed.",
    }
}
