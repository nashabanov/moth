use moth_transport::ipc::{Error, Result};
use std::{
    os::unix::process::CommandExt,
    process::{Command, Stdio},
};
pub fn bootstrap() -> Result<()> {
    let mut command = Command::new(std::env::current_exe().map_err(|_| Error::Unavailable)?);
    command
        .arg("__daemon")
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Detach before exec so terminal signals cannot reach an accepted daemon.
    // SAFETY: the post-fork hook only calls async-signal-safe setsid and umask.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 {
                return Err(std::io::Error::last_os_error());
            }
            libc::umask(0o177);
            Ok(())
        });
    }
    let mut child = tokio::process::Command::from(command)
        .spawn()
        .map_err(|_| Error::Unavailable)?;
    // Reap a losing bootstrap while this client lives. On client exit the OS
    // adopts the independent daemon. Dropping this handle must never kill it.
    tokio::spawn(async move {
        let _ = child.wait().await;
    });
    Ok(())
}
