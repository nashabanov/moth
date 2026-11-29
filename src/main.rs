mod launcher;
mod ping;
mod presentation;
mod profile_cli;
mod settings;
use clap::{Parser, Subcommand};
use moth_transport::{
    client,
    ipc::{Error, Request, Status},
};
use moth_xray::config;
use presentation::Output;
use std::{
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
    time::{Duration, SystemTime},
};

#[derive(Parser)]
#[command(name = "moth", about = "Control the local Moth session")]
struct Cli {
    /// Read terminal client preferences from this TOML file.
    #[arg(long, global = true, value_name = "PATH")]
    settings: Option<PathBuf>,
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
        #[arg(long, conflicts_with = "profile")]
        config: Option<PathBuf>,
        #[arg(long)]
        profile: Option<uuid::Uuid>,
        /// Select a saved profile in the terminal.
        #[arg(long, conflicts_with_all = ["config", "profile"])]
        pick: bool,
    },
    Switch {
        #[arg(long, required_unless_present = "pick")]
        profile: Option<uuid::Uuid>,
        /// Select a saved profile in the terminal.
        #[arg(long, conflicts_with = "profile")]
        pick: bool,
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
    /// Measure latency for a saved profile.
    Ping {
        #[arg(long)]
        profile: uuid::Uuid,
        #[arg(long, value_enum, default_value_t = PingMethod::Tcp)]
        method: PingMethod,
        #[arg(long)]
        origin: Option<String>,
    },
    #[command(name = "__resolve", hide = true)]
    Resolve { host: String, port: u16 },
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
#[derive(Clone, Copy, clap::ValueEnum)]
enum PingMethod {
    Tcp,
    Icmp,
    Proxy,
}

async fn ping(
    profile: uuid::Uuid,
    method: PingMethod,
    origin: Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    use moth_tui::ping::Method;
    use tokio::signal::unix::{SignalKind, signal};

    let method = match (method, origin) {
        (PingMethod::Tcp, None) => Method::Tcp,
        (PingMethod::Icmp, None) => Method::Icmp,
        (PingMethod::Proxy, Some(origin)) => Method::Proxy(origin),
        (PingMethod::Proxy, None) => {
            return Err(format!("Via proxy: {}", Error::InvalidOrigin).into());
        }
        (PingMethod::Tcp, Some(_)) => {
            return Err("TCP: --origin is only used for via-proxy ping.".into());
        }
        (PingMethod::Icmp, Some(_)) => {
            return Err("ICMP: --origin is only used for via-proxy ping.".into());
        }
    };
    let label = method.label();
    let input = moth_profiles::catalog::Store::discover()
        .and_then(|s| s.lookup(profile))
        .map_err(|error| format!("{label}: {error}"))?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    let (stop, cancel) = tokio::sync::oneshot::channel();
    let measurement = ping::measure(input, method, cancel);
    tokio::pin!(measurement);
    let result = tokio::select! {
        result = &mut measurement => result,
        _ = async { tokio::select! { _ = interrupt.recv() => {}, _ = terminate.recv() => {} } } => {
            let _ = stop.send(());
            measurement.await
        }
    };
    println!(
        "{label} {}",
        result.map_err(|error| format!("{label}: {error}"))?
    );
    Ok(())
}

fn display(s: Status, json: bool) -> Result<(), Error> {
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .ok()
        .and_then(|at| u64::try_from(at.as_millis()).ok());
    let output = Output {
        now,
        ..Output::stdout()
    };
    let name = if json { None } else { profile_name(&s) };
    write_status(io::stdout().lock(), s, json, output, name.as_deref())
}

fn profile_name(status: &Status) -> Option<String> {
    let profile = status.profile?;
    let mut catalog = moth_profiles::catalog::Store::discover_existing()
        .ok()?
        .read()
        .ok()?;
    let saved = catalog.profiles.remove(&profile.id)?;
    (saved.revision == profile.revision).then_some(saved.name)
}

fn write_status(
    mut out: impl Write,
    status: Status,
    json: bool,
    output: Output,
    name: Option<&str>,
) -> Result<(), Error> {
    if json {
        serde_json::to_writer(&mut out, &status).map_err(|_| Error::Unavailable)?;
        writeln!(out)
    } else {
        output.status(&mut out, &status, name)
    }
    .map_err(|_| Error::Unavailable)
}

async fn run(
    command: Command,
    settings: settings::Settings,
) -> Result<(), Box<dyn std::error::Error>> {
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
        Command::Tui => {
            return Ok(moth_tui::run(
                launcher::bootstrap,
                |input, method, cancel| Box::pin(ping::measure(input, method, cancel)),
                settings.dashboard,
            )
            .await?);
        }
        Command::Ping {
            profile,
            method,
            origin,
        } => return ping(profile, method, origin).await,
        Command::Resolve { host, port } => {
            return ping::resolve_helper(host, port)
                .map_err(|_| "Could not resolve the saved server.".into());
        }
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
        Command::Switch {
            profile: Some(id), ..
        } => Request::Switch(moth_profiles::catalog::Store::discover()?.lookup(id)?),
        Command::Up { pick: true, .. } => {
            let Some(input) = profile_cli::pick_input()? else {
                return Ok(());
            };
            Request::Up(input)
        }
        Command::Switch { pick: true, .. } => {
            let Some(input) = profile_cli::pick_input()? else {
                return Ok(());
            };
            Request::Switch(input)
        }
        Command::Switch { .. } => {
            return Err(Error::InvalidFrame.into());
        }
        Command::Up { config: None, .. } => {
            let link = settings.link.as_deref().ok_or(Error::InvalidFrame)?;
            let input = moth_profiles::share_link::parse(link)
                .map_err(|_| "Invalid share link in settings connection.link.")?;
            Request::Up(input)
        }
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
    let settings = if matches!(cli.command, Command::Daemon | Command::Resolve { .. }) {
        settings::Settings::default()
    } else {
        match settings::Settings::load(cli.settings) {
            Ok(settings) => settings,
            Err(error) => {
                eprintln!("Moth: {error}");
                return ExitCode::FAILURE;
            }
        }
    };
    if matches!(
        cli.command,
        Command::Up {
            config: None,
            profile: None,
            pick: false,
        }
    ) && settings.link.is_none()
    {
        eprintln!("Moth: Supply --config, --profile, --pick, or a connection.link in settings.");
        return ExitCode::from(2);
    }
    match run(cli.command, settings).await {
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
            Output {
                now: Some(now),
                ..Output::default()
            },
            None,
        )
        .unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn failed_session_reports_the_next_cleanup_action() {
        use moth_core::lifecycle::{Fault, ProfileRef, Resource};
        let snapshot = Snapshot {
            phase: Phase::Failed,
            profile: Some(ProfileRef {
                id: uuid::Uuid::nil(),
                revision: 1,
            }),
            failure: Some(Fault::Exited),
            owned: [Resource::Child].into(),
            ..Default::default()
        };
        let output = render(&snapshot, 100);
        assert!(output.starts_with("Failed · 00000000-0000-0000-0000-000000000000\n"));
        assert!(output.contains("Failure          Xray exited."));
        assert!(output.contains("Outstanding      Xray process"));
        assert!(
            output.contains("Cleanup          Run moth down to release outstanding resources.")
        );
    }

    #[test]
    fn incomplete_observations_show_unknowns_without_inventing_evidence() {
        use moth_core::observations::Traffic;

        let mut snapshot = Snapshot {
            phase: Phase::Connecting,
            ..Default::default()
        };
        snapshot.observations.check_progress = None;
        snapshot.observations.traffic = Some(Traffic {
            observed_at_unix_ms: 500,
            bytes: None,
            discontinuity: true,
        });
        assert_eq!(
            render(&snapshot, 1_500),
            concat!(
                "Connecting\n",
                "Generation       0\n",
                "Local proxy      Unverified\n",
                "Last check       Untested\n",
                "Check progress   Unknown\n",
                "Process traffic  Unavailable · Sample gap · 1 s ago\n",
            )
        );
        assert_eq!(render(&Snapshot::default(), 100), "Disconnected\n");
    }

    #[test]
    fn ready_session_shows_named_profile_and_process_bytes() {
        use moth_core::{
            lifecycle::ProfileRef,
            observations::{Bytes, Traffic},
        };

        let mut snapshot = Snapshot {
            phase: Phase::Connected,
            ready_at: Some(Duration::from_millis(5)),
            profile: Some(ProfileRef {
                id: uuid::Uuid::nil(),
                revision: 1,
            }),
            ..Default::default()
        };
        snapshot.observations.traffic = Some(Traffic {
            observed_at_unix_ms: 25,
            bytes: Some(Bytes {
                received: 128 * 1024,
                sent: 24 * 1024,
            }),
            discontinuity: false,
        });
        let mut out = Vec::new();
        write_status(
            &mut out,
            Status::observed(snapshot),
            false,
            Output {
                now: Some(12_025),
                ..Output::default()
            },
            Some("Office\x1b"),
        )
        .unwrap();
        let output = String::from_utf8(out).unwrap();
        assert!(output.starts_with("Connected · Office�\n"));
        assert!(output.contains("Profile ID       00000000-0000-0000-0000-000000000000"));
        assert!(output.contains("Process traffic  Received 128 KiB · Sent 24 KiB · 12 s ago"));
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
            assert!(render(&snapshot, 100).contains("Last check       Untested"));

            let timed_out = Check {
                observed_at_unix_ms: 70,
                outcome: CheckOutcome::Timeout,
                elapsed_ms: None,
            };
            snapshot.observations.check = Some(timed_out);
            snapshot.observations.check_progress = Some(CheckProgress::Checking);
            let pending = render(&snapshot, 100);
            assert!(pending.contains("Local proxy      Ready"));
            assert!(pending.contains("Last check       Timed out · 30 ms ago"));
            assert!(pending.contains("Check progress   Checking"));
            assert!(render(&snapshot, 120).contains("Timed out · 50 ms ago"));

            snapshot.observations.check_progress = None;
            let skew = render(&snapshot, 60);
            assert!(skew.contains("Last check       Timed out\nCheck time       70 ms since Unix epoch\nCheck progress   Unknown"));
            let mut json = Vec::new();
            write_status(
                &mut json,
                Status::observed(snapshot.clone()),
                true,
                Output::default(),
                None,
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
            assert!(render(&snapshot, 120).contains("Passed · 15 ms · 10 ms ago"));
        }
    }
}
