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
    /// Start a session and wait for verified local readiness.
    Up {
        #[arg(long)]
        config: PathBuf,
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
        writeln!(out,"{:?} generation={:?} process={:?} ready_at_unix_ms={:?} end_to_end={:?} outstanding={:?} failure={:?} cleanup_failed={}",s.phase,s.generation,s.process,s.ready_at_unix_ms,s.end_to_end,s.outstanding,s.failure,s.cleanup_failed)
    }.map_err(|_|Error::Unavailable)
}

async fn run(command: Command) -> Result<(), Error> {
    let json = matches!(command, Command::Status { json: true });
    let request = match command {
        Command::Daemon => return daemon::serve().await,
        Command::Down => Request::Down,
        Command::Status { .. } => Request::Status,
        Command::Up { config: path } => {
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
    display(client::execute(request).await?, json)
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
