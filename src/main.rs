use moth::{
    config::read_input,
    controller::Controller,
    lifecycle::{Fault, Phase, Snapshot},
};
use std::{
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
    time::Duration,
};
use tokio::signal::unix::{SignalKind, signal};

fn display(s: &Snapshot) {
    let _ = writeln!(
        io::stdout().lock(),
        "{:?} generation={:?} process={:?} local_ready_at={:?} end_to_end={:?} outstanding={:?} failure={:?}",
        s.phase,
        s.generation,
        s.process,
        s.ready_at,
        s.end_to_end,
        s.owned,
        s.failure
    );
}

async fn run(path: PathBuf) -> Result<(), Fault> {
    let mut interrupt = signal(SignalKind::interrupt()).map_err(|_| Fault::ControllerClosed)?;
    let mut terminate = signal(SignalKind::terminate()).map_err(|_| Fault::ControllerClosed)?;
    let read = tokio::task::spawn_blocking(move || read_input(&path));
    let input = tokio::select! {
        _=interrupt.recv()=>return Ok(()),
        _=terminate.recv()=>return Ok(()),
        r=tokio::time::timeout(Duration::from_secs(5),read)=>r.map_err(|_|Fault::InvalidConfig)?.map_err(|_|Fault::InvalidConfig)??,
    };
    let c = Controller::foreground();
    let mut status = c.subscribe();
    let _start = c.start(input);
    loop {
        let snapshot = tokio::select! {
            _ = interrupt.recv() => { drop(c.stop()); continue; }
            _ = terminate.recv() => { drop(c.stop()); continue; }
            update=status.recv()=>match update {
                Ok(s)=>s,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_))=>c.status(),
                Err(_)=>return Err(Fault::ControllerClosed),
            }
        };
        display(&snapshot);
        match snapshot.phase {
            Phase::Disconnected => return Ok(()),
            Phase::Failed if snapshot.owned.is_empty() => {
                return Err(snapshot.failure.unwrap_or(Fault::Cleanup));
            }
            Phase::Failed => eprintln!("Cleanup is incomplete. Send SIGINT or SIGTERM to retry."),
            _ => {}
        }
    }
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 3 || args[0] != "up" || args[1] != "--config" {
        eprintln!("Usage: moth up --config PATH");
        return ExitCode::from(2);
    }
    match run(PathBuf::from(&args[2])).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(fault) => {
            eprintln!("Moth {fault:?}. {}", fault.guidance());
            ExitCode::FAILURE
        }
    }
}
