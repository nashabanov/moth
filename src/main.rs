mod profile_cli;
use clap::{Parser, Subcommand};
use moth::{
    client, config, daemon,
    ipc::{Error, Request, Status},
};
use std::{
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
    time::Duration,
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
    let mut out = io::stdout().lock();
    if json {
        serde_json::to_writer(&mut out,&s).map_err(|_|Error::Unavailable)?;
        writeln!(out)
    } else {
        writeln!(out,"{:?} generation={:?} profile={:?} process={:?} ready_at_unix_ms={:?} end_to_end={:?} outstanding={:?} failure={:?} cleanup_failed={}",s.phase,s.generation,s.profile,s.process,s.ready_at_unix_ms,s.end_to_end,s.outstanding,s.failure,s.cleanup_failed)
    }.map_err(|_|Error::Unavailable)
}

async fn run(command: Command) -> Result<(), Box<dyn std::error::Error>> {
    let json = matches!(command, Command::Status { json: true });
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
        Command::Daemon => return Ok(daemon::serve().await?),
        Command::Down => Request::Down,
        Command::Status { .. } => Request::Status,
        Command::Up {
            profile: Some(id), ..
        } => Request::Up(moth::catalog::Store::discover()?.lookup(id)?),
        Command::Switch { profile: id } => {
            Request::Switch(moth::catalog::Store::discover()?.lookup(id)?)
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
    Ok(display(client::execute(request).await?, json)?)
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
