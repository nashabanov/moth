mod launcher;
mod profile_cli;
use clap::{Parser, Subcommand};
use moth_transport::{
    client,
    ipc::{Error, Request, Status},
};
use moth_xray::config;
use std::{
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
    time::{Duration, SystemTime},
};

#[derive(Parser)]
#[command(name = "moth", about = "Control the local Moth session")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(subcommand)]
    Profile(profile_cli::Profiles),
    #[command(subcommand)]
    Subscription(profile_cli::Subscriptions),
    /// Open the interactive terminal dashboard.
    Tui,
    /// Start a session and wait for verified local readiness.
    Up {
        #[arg(long, required_unless_present = "profile", conflicts_with = "profile")]
        config: Option<PathBuf>,
        #[arg(long)]
        profile: Option<uuid::Uuid>,
    },
    Switch {
        #[arg(long)]
        profile: uuid::Uuid,
    },
    /// Inspect local protocol, destination check and socket byte samples.
    Observe {
        #[arg(long)]
        json: bool,
    },
    /// Measure one HTTPS HEAD request through the active proxy.
    Check {
        #[arg(long)]
        origin: String,
        #[arg(long)]
        json: bool,
    },
    /// Show the session observed by the running daemon.
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Stop the session and wait for resource cleanup.
    Down,
    #[command(name = "__daemon", hide = true)]
    Daemon,
}
fn display(s: Status, json: bool) -> Result<(), Error> {
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .ok()
        .and_then(|at| u64::try_from(at.as_millis()).ok());
    write_status(io::stdout().lock(), s, json, now)
}

fn write_status(
    mut out: impl Write,
    s: Status,
    json: bool,
    now_unix_ms: Option<u64>,
) -> Result<(), Error> {
    if json {
        serde_json::to_writer(&mut out, &s).map_err(|_| Error::Unavailable)?;
        writeln!(out)
    } else if let Some(details) = s.observations {
        let ready = s.ready_at_unix_ms.map_or_else(|| "Unverified".into(), |at| at.to_string());
        writeln!(
            out,
            "{:?} generation={}\nLocal ready: {ready}\n{}",
            s.phase,
            s.generation,
            details.display_at(now_unix_ms)
        )
    } else {
        writeln!(out,"{:?} generation={:?} profile={:?} process={:?} ready_at_unix_ms={:?} end_to_end={:?} outstanding={:?} failure={:?} cleanup_failed={}",s.phase,s.generation,s.profile,s.process,s.ready_at_unix_ms,s.end_to_end,s.outstanding,s.failure,s.cleanup_failed)
    }.map_err(|_|Error::Unavailable)
}

async fn run(command: Command) -> Result<(), Box<dyn std::error::Error>> {
    let json = matches!(
        command,
        Command::Status { json: true }
            | Command::Observe { json: true }
            | Command::Check { json: true, .. }
    );
    let request = match command {
        Command::Subscription(cmd) => {
            tokio::task::spawn_blocking(move || cmd.run())
                .await
                .map_err(|_| Error::Unavailable)??;
            return Ok(());
        }
        Command::Profile(cmd) => {
            cmd.run()?;
            return Ok(());
        }
        Command::Tui => return Ok(moth_tui::run(launcher::bootstrap).await?),
        Command::Daemon => return Ok(moth_daemon::serve().await?),
        Command::Observe { .. } => Request::Observe,
        Command::Check { origin, .. } => {
            Request::Check(moth_core::observations::origin(&origin).map_err(Error::from)?)
        }
        Command::Down => Request::Down,
        Command::Status { .. } => Request::Status,
        Command::Up {
            profile: Some(id), ..
        } => Request::Up(moth_profiles::catalog::Store::discover()?.lookup(id)?),
        Command::Switch { profile: id } => {
            Request::Switch(moth_profiles::catalog::Store::discover()?.lookup(id)?)
        }
        Command::Up { config: None, .. } => return Err(Error::InvalidFrame.into()),
        Command::Up {
            config: Some(path), ..
        } => {
            let read = tokio::task::spawn_blocking(move || {
                let input = config::read_input(&path)?;
                config::endpoint(&input.bytes)?;
                Ok(input)
            });
            let input = tokio::time::timeout(Duration::from_secs(5), read)
                .await
                .map_err(|_| Error::Timeout)?
                .map_err(|_| Error::Unavailable)?
                .map_err(Error::Lifecycle)?;
            Request::Up(input)
        }
    };
    let checking = matches!(request, Request::Check(_));
    let status = client::execute(request, launcher::bootstrap).await?;
    let failed = checking
        && !status
            .observations
            .and_then(|v| v.check)
            .is_some_and(|v| v.outcome == moth_core::observations::CheckOutcome::Reachable);
    display(status, json)?;
    if failed {
        return Err(
            "Destination check failed. Run a fresh moth check after the path recovers.".into(),
        );
    }
    Ok(())
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(help) if !help.use_stderr() => {
            let _ = help.print();
            return ExitCode::SUCCESS;
        }
        Err(_) => {
            eprintln!("Invalid arguments. Run moth --help for usage.");
            return ExitCode::from(2);
        }
    };
    match run(cli.command).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Moth: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod observation_display_tests {
    use super::*;
    use moth_core::{
        lifecycle::{Phase, Snapshot},
        observations::{Check, CheckOutcome, CheckProgress, Protocol},
    };

    fn render(snapshot: &Snapshot, now: u64) -> String {
        let mut out = Vec::new();
        write_status(
            &mut out,
            Status::observed(snapshot.clone()),
            false,
            Some(now),
        )
        .unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn describes_check_age_without_changing_wire_timestamps() {
        let mut snapshot = Snapshot {
            phase: Phase::Connected,
            ready_at: Some(Duration::from_millis(5)),
            ..Default::default()
        };
        for protocol in [Protocol::Socks5, Protocol::Http] {
            snapshot.observations.protocol = Some(protocol);
            snapshot.observations.check = None;
            snapshot.observations.check_progress = Some(CheckProgress::Idle);
            assert!(render(&snapshot, 100).contains("Check: Untested\nCheck progress: Idle"));

            let timed_out = Check {
                observed_at_unix_ms: 70,
                outcome: CheckOutcome::Timeout,
                elapsed_ms: None,
            };
            snapshot.observations.check = Some(timed_out);
            snapshot.observations.check_progress = Some(CheckProgress::Checking);
            let pending = render(&snapshot, 100);
            assert!(pending.contains("Local ready: 5"));
            assert!(pending.contains("Check: Timeout at 70 (30 ms ago)\nCheck progress: Checking"));
            assert!(render(&snapshot, 120).contains("Timeout at 70 (50 ms ago)"));

            snapshot.observations.check_progress = None;
            let skew = render(&snapshot, 60);
            assert!(skew.contains("Check: Timeout at 70\nCheck progress: Unknown"));
            let mut json = Vec::new();
            write_status(
                &mut json,
                Status::observed(snapshot.clone()),
                true,
                Some(100),
            )
            .unwrap();
            let json: serde_json::Value = serde_json::from_slice(&json).unwrap();
            assert_eq!(json["observations"]["check"]["observed_at_unix_ms"], 70);
            assert!(json["observations"].get("check_progress").is_none());

            snapshot.observations.check = Some(Check {
                observed_at_unix_ms: 110,
                outcome: CheckOutcome::Reachable,
                elapsed_ms: Some(15),
            });
            snapshot.observations.check_progress = Some(CheckProgress::Idle);
            assert!(
                render(&snapshot, 120).contains("Reachable at 110 (15 ms elapsed) (10 ms ago)")
            );
        }
    }
}
