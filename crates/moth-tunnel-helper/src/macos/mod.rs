use std::{
    io::{self, Read, Write},
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
    os::unix::net::UnixStream,
    process::ExitCode,
    time::{Duration, Instant},
};

mod install;
mod network;
mod route;
use route::{Journal, Lease};

unsafe extern "C" {
    fn moth_trial_acquire() -> std::ffi::c_int;
    fn moth_trial_index(fd: std::ffi::c_int) -> std::ffi::c_int;
}

fn invalid() -> io::Error {
    io::Error::other("invalid tunnel trial state")
}

fn index(fd: i32) -> io::Result<i32> {
    // SAFETY: the C query accepts a scalar descriptor and validates its kernel socket type.
    let index = unsafe { moth_trial_index(fd) };
    (index > 0).then_some(index).ok_or_else(invalid)
}

fn session() -> io::Result<()> {
    // SAFETY: this synchronous ABI authenticates its inherited peer. A successful
    // return transfers sole ownership of a newly opened descriptor to this caller.
    let raw = unsafe { moth_trial_acquire() };
    if raw < 0 {
        return Err(invalid());
    }
    // SAFETY: raw is the successful descriptor from moth_trial_acquire.
    let fd = unsafe { OwnedFd::from_raw_fd(raw) };
    let interface = index(fd.as_raw_fd())?;
    let journal = Journal::open()?;
    let mut lease = journal.begin(interface)?;
    let socket = io::stdout().as_fd().try_clone_to_owned()?;
    let mut channel = UnixStream::from(socket);
    channel.set_write_timeout(Some(Duration::from_secs(2)))?;
    let deadline = Instant::now() + Duration::from_secs(30);
    let result = (|| {
        channel.write_all(&lease.generation)?;
        loop {
            let time = deadline
                .checked_duration_since(Instant::now())
                .ok_or_else(invalid)?;
            channel.set_read_timeout(Some(time))?;
            let mut command = [0];
            channel.read_exact(&mut command)?;
            let slot = match command[0] {
                b'A' if lease.count == 0 => 0,
                b'C' if lease.count == 1 => 1,
                b'D' => return Ok(()),
                _ => return Err(invalid()),
            };
            journal.acquire(&mut lease, slot)?;
            channel.write_all(b"+")?;
        }
    })();
    journal.release(lease)?;
    result
}

use std::os::fd::AsFd;
pub(super) fn trial(recover: Option<&str>) -> ExitCode {
    let result = match recover {
        Some(id) => (|| {
            let journal = Journal::open()?;
            let lease = Lease::load(&journal)?;
            if hex(&lease.generation) != id || lease.interface != index(0)? {
                return Err(invalid());
            }
            journal.release(lease)
        })(),
        None => session(),
    };
    outcome(result)
}

pub(super) fn orphan() -> ExitCode {
    outcome(Journal::open().and_then(|journal| journal.recover_without_fd()))
}

fn outcome(result: io::Result<()>) -> ExitCode {
    if result.is_err() {
        eprintln!("Tunnel trial failed. Check helper ownership and retry recovery.");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

mod service;
pub(crate) use service::{inspect, serve};

pub(crate) fn manage(install: bool, uid: u32) -> ExitCode {
    install::manage(install, uid)
}
