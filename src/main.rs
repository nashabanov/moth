mod editor;
mod launcher;
#[cfg(all(test, target_os = "macos"))]
mod tunnel_cli_tests;
use clap::{Parser, Subcommand};
use moth_core::{
    lifecycle::{Input, ProfileRef},
    observations::{CheckOutcome, VERIFY_URL},
};
use moth_daemon::history::{History, Kind, Stage};
use moth_profiles::catalog::Store;
use moth_transport::{
    client,
    ipc::{Request, Status},
};
use moth_tui::terminal::{self, Exit, Mode, Services};
use std::{
    io::{self, IsTerminal, Write},
    process::ExitCode,
};
use tokio::signal::unix::{SignalKind, signal};

#[derive(Parser)]
#[command(
    name = "moth",
    version,
    disable_help_subcommand = true,
    about = "Manage named proxy profiles. Run moth to open the terminal interface."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}
#[derive(Subcommand)]
enum Command {
    /// Manage the macOS system tunnel.
    #[cfg(target_os = "macos")]
    Tunnel {
        #[command(subcommand)]
        command: TunnelCommand,
    },
    /// Manage saved profiles in your external editor.
    Edit,
    /// Connect or switch to a profile. Omit its name to choose inline.
    ///
    /// Use the arrow keys to move or / to filter. Enter applies the filter,
    /// then Enter confirms the profile. Esc or Ctrl-C cancels.
    /// For scripts, use moth up PROFILE.
    Up { profile: Option<String> },
    /// Disconnect and wait for cleanup.
    Down,
    /// Verify HTTPS through a profile to https://connectivitycheck.gstatic.com/generate_204.
    Ping { profile: Option<String> },
    /// Read the latest attempt or retained history for a name.
    Logs { profile: Option<String> },
    /// Inspect the local session without starting the daemon.
    Status {
        #[arg(long)]
        json: bool,
    },
    #[command(name = "__daemon", hide = true)]
    Daemon,
}
#[cfg(target_os = "macos")]
#[derive(Subcommand)]
enum TunnelCommand {
    /// Install the privileged tunnel helper.
    Setup,
    /// Connect a saved profile.
    Up { profile: String },
    /// Disconnect the system tunnel.
    Down,
    /// Remove the privileged tunnel helper.
    Uninstall,
}

fn history() -> Result<History, String> {
    Store::discover()
        .map(|s| History::new(s.path().into()))
        .map_err(|e| e.to_string())
}
fn logs(name: Option<&str>) -> Result<String, String> {
    history()?.render(name).map_err(str::to_owned)
}
fn checks() -> Result<Vec<(ProfileRef, CheckOutcome, u64)>, String> {
    history()?.checks().map_err(str::to_owned)
}
fn services() -> Services {
    Services {
        launch: launcher::bootstrap,
        edit: || editor::edit().map_err(|e| e.to_string()),
        logs,
        checks,
    }
}
async fn execute(request: Request) -> Result<Status, String> {
    client::execute(request, launcher::bootstrap)
        .await
        .map_err(|e| e.to_string())
}
fn resolve_profile(store: &Store, name: &str) -> Result<Input, Stage> {
    store
        .named()
        .map_err(|_| Stage::CatalogUnavailable)?
        .resolve(name)
        .map_err(|_| Stage::UnknownProfile)
}

async fn choose(profile: Option<String>, mode: Mode) -> Result<Option<Input>, String> {
    if let Some(name) = profile {
        let store = Store::discover().map_err(|e| e.to_string())?;
        return match resolve_profile(&store, &name) {
            Ok(input) => Ok(Some(input)),
            Err(stage) => {
                let kind = if matches!(mode, Mode::Verify) {
                    Kind::Verify
                } else {
                    Kind::Connect
                };
                // A failed lookup provides no authenticated display name.
                let _ = History::new(store.path().into()).begin(
                    "Unresolved profile",
                    None,
                    kind,
                    stage,
                );
                Err(stage.description())
            }
        };
    }
    match terminal::run(mode, services()).await? {
        Exit::Chosen(input) => Ok(Some(input)),
        _ => Ok(None),
    }
}
async fn lifecycle(request: Request) -> Result<u8, String> {
    let mut interrupt = signal(SignalKind::interrupt()).map_err(|_| "Cannot monitor interrupt.")?;
    let mut terminate =
        signal(SignalKind::terminate()).map_err(|_| "Cannot monitor termination.")?;
    let command = execute(request);
    tokio::pin!(command);
    let progress = async {
        let mut previous = String::new();
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(400)).await;
            if let Ok(state) = execute(Request::Status).await {
                let stage = if let Some(name) = state.switching_to.as_ref() {
                    format!("Checking switch to {name}…")
                } else if state.phase == moth_core::lifecycle::Phase::Connecting
                    && state.process == moth_core::lifecycle::Process::Running
                {
                    "Waiting for the local proxy…".into()
                } else {
                    terminal::summary(&state)
                };
                if stage != previous {
                    eprintln!("{stage}");
                    previous = stage;
                }
            }
        }
    };
    let code = tokio::select! {
        result = &mut command => {
            let status=result?;
            println!("{}",terminal::summary(&status));
            return Ok(0);
        }
        _ = progress => unreachable!(),
        _ = interrupt.recv() => 130,
        _ = terminate.recv() => 143,
    };
    eprintln!("Stopped waiting. Inspect moth status before retrying.");
    Ok(code)
}
async fn verify(input: Input) -> Result<u8, String> {
    let mut interrupt = signal(SignalKind::interrupt()).map_err(|_| "Cannot monitor interrupt.")?;
    let mut terminate =
        signal(SignalKind::terminate()).map_err(|_| "Cannot monitor termination.")?;
    eprintln!(
        "Checking {} through {VERIFY_URL}…",
        input.name.as_deref().unwrap_or("profile")
    );
    let accepted = execute(Request::Verify(input))
        .await?
        .verification
        .ok_or("Verification admission unavailable.")?;
    let attempt = accepted.attempt;
    let code = tokio::select! {
        status=execute(Request::VerificationResult{attempt,cancel:false})=>{
            let info=status?.verification.ok_or("Verification result unavailable.")?;
            let summary=terminal::verification_summary(&info);
            if info.failure.is_some() || info.outcome!=Some(CheckOutcome::Reachable){return Err(summary);}
            println!("{summary}");return Ok(0);
        },
        _=interrupt.recv()=>130,
        _=terminate.recv()=>143,
    };
    let result = execute(Request::VerificationResult {
        attempt,
        cancel: true,
    })
    .await?;
    if result.verification.and_then(|v| v.failure) == Some(moth_core::lifecycle::Fault::Cleanup) {
        return Err("Cleanup incomplete. Retry moth down.".into());
    }
    eprintln!("Verification interrupted. Inspect moth logs for the attempt outcome.");
    Ok(code)
}
async fn run(command: Option<Command>) -> Result<u8, String> {
    match command {
        #[cfg(target_os = "macos")]
        Some(Command::Tunnel {
            command: TunnelCommand::Up { profile },
        }) => {
            let store = Store::discover().map_err(|_| Stage::CatalogUnavailable.description())?;
            let input = resolve_profile(&store, &profile).map_err(|stage| stage.description())?;
            moth_xray::config::tunnel::prepare(&input).map_err(
                |_| "Cannot prepare this pinned profile for a tunnel. Check it in moth edit.",
            )?;
            return Err("Tunnel profile validated. System tunnel activation is under development. Use moth up PROFILE for proxy mode.".into());
        }
        #[cfg(target_os = "macos")]
        Some(Command::Tunnel { .. }) => {
            return Err(
                "System tunnel support is under development. Use moth up PROFILE for proxy mode."
                    .into(),
            );
        }
        None => {
            terminal::run(Mode::Dashboard, services()).await?;
        }
        Some(Command::Daemon) => {
            let log = Store::discover_existing()
                .ok()
                .map(|s| History::new(s.path().into()));
            moth_daemon::serve(log).await.map_err(|e| e.to_string())?;
        }
        Some(Command::Edit) => editor::edit().map_err(|e| e.to_string())?,
        Some(Command::Logs { profile }) => print!("{}", logs(profile.as_deref())?),
        Some(Command::Status { json }) => {
            let status = execute(Request::Status).await?;
            if json {
                let mut out = io::stdout().lock();
                serde_json::to_writer(&mut out, &status).map_err(|_| "Cannot write status.")?;
                writeln!(out).map_err(|_| "Cannot write status.")?;
            } else {
                println!("{}", terminal::summary(&status));
                if status.history_unavailable {
                    println!("History incomplete. Check the private Moth directory.");
                }
                if status.cleanup_failed {
                    println!("Cleanup incomplete. Retry moth down.");
                }
                if let Some(info) = &status.verification {
                    println!("{}", terminal::verification_summary(info));
                }
            }
        }
        Some(Command::Down) => {
            eprintln!("Disconnecting…");
            return lifecycle(Request::Down).await;
        }
        Some(Command::Up { profile }) => {
            let Some(input) = choose(profile, Mode::Connect).await? else {
                return Ok(130);
            };
            eprintln!(
                "Connecting to {}…",
                input.name.as_deref().unwrap_or("profile")
            );
            return lifecycle(Request::Activate(input)).await;
        }
        Some(Command::Ping { profile }) => {
            let Some(input) = choose(profile, Mode::Verify).await? else {
                return Ok(130);
            };
            return verify(input).await;
        }
    }
    Ok(0)
}
fn usage_error(error: &clap::Error) -> String {
    use clap::error::{ContextKind, ContextValue, ErrorKind};
    let command = std::env::args_os().nth(1);
    let command = command.as_deref().and_then(|arg| arg.to_str());
    let command = command
        .filter(|cmd| matches!(*cmd, "edit" | "up" | "down" | "ping" | "logs" | "status"))
        .unwrap_or("moth");
    let location = if command == "moth" {
        "moth".to_owned()
    } else {
        format!("moth {command}")
    };
    if error.kind() == ErrorKind::UnknownArgument
        && let Some(ContextValue::String(option)) = error.get(ContextKind::InvalidArg)
    {
        match option.as_str() {
            "--json" if command != "status" => {
                return format!(
                    "{location} does not accept --json. Use moth status --json for JSON session status."
                );
            }
            "--version" | "-V" if command != "moth" => {
                return format!(
                    "{location} does not accept {option}. Use moth --version to show the version."
                );
            }
            _ => {}
        }
    }
    format!("Invalid arguments for {location}. Run {location} --help for usage.")
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(help) if !help.use_stderr() => {
            let _ = help.print();
            return ExitCode::SUCCESS;
        }
        Err(error) => {
            eprintln!("{}", usage_error(&error));
            return ExitCode::from(2);
        }
    };
    let needs_window = matches!(
        cli.command,
        None | Some(Command::Up { profile: None } | Command::Ping { profile: None })
    );
    let needs_terminal = needs_window || matches!(cli.command, Some(Command::Edit));
    let needs_prompt = matches!(cli.command, Some(Command::Up { profile: None }));
    if (needs_prompt && !io::stderr().is_terminal())
        || needs_terminal && (!editor::interactive() || (needs_window && !terminal::has_window()))
    {
        let guidance = match cli.command {
            Some(Command::Up { .. }) => "Use moth up PROFILE.",
            Some(Command::Ping { .. }) => "Use moth ping PROFILE.",
            Some(Command::Edit) => "Run moth edit in a terminal.",
            _ => "Use moth --help for commands.",
        };
        eprintln!("An interactive terminal is required. {guidance}");
        return ExitCode::from(2);
    }
    match run(cli.command).await {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            let _ = writeln!(io::stderr(), "{e}");
            ExitCode::FAILURE
        }
    }
}
