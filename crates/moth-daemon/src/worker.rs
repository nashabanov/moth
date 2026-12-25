//! Each worker leads a fresh process group. Its lifetime socket closes on
//! worker death even if the engine survives. Keep the leader unreaped until
//! the last possible group signal, and pin the snapshot inode across launch.
use moth_core::{
    controller::Effects,
    lifecycle::{Event, Resource},
};
use std::{
    fs, io,
    os::fd::OwnedFd,
    os::unix::{fs::MetadataExt, net::UnixStream as Socket},
    path::PathBuf,
    process::Stdio,
    time::Duration,
};
use tokio::{
    net::UnixStream,
    process::{Child, Command},
    time::sleep,
};

pub(super) struct Worker {
    child: Child,
    snapshot: (fs::File, PathBuf),
}

impl Worker {
    pub fn spawn(mut command: Command) -> io::Result<(UnixStream, Self)> {
        let (parent, worker) = Socket::pair()?;
        parent.set_nonblocking(true)?;
        let channel = UnixStream::from_std(parent)?;
        let file = tempfile::Builder::new()
            .prefix("moth-config-")
            .suffix(".json")
            .tempfile()?;
        let child = command
            .process_group(0)
            .stdin(Stdio::from(OwnedFd::from(worker)))
            .env("MOTH_WORKER_SNAPSHOT", file.path())
            .stdout(file.reopen()?)
            .stderr(Stdio::null())
            .spawn()?;
        Ok((
            channel,
            Self {
                child,
                snapshot: file.keep().map_err(|e| e.error)?,
            },
        ))
    }

    fn remove_snapshot(&self) -> io::Result<()> {
        let (file, path) = &self.snapshot;
        let original = file.metadata()?;
        match path.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Ok(entry) if (entry.dev(), entry.ino()) == (original.dev(), original.ino()) => {
                fs::remove_file(path)
            }
            _ => Err(io::Error::other("snapshot identity changed")),
        }
    }

    pub async fn finish(mut self, drained: bool, effects: &Effects) {
        let group = self.child.id().expect("unreaped worker") as i32;
        let mut stop = effects.stop.clone();
        if !drained {
            effects.report(Event::WorkerLost);
            // SAFETY: process_group(0) made our direct child the leader.
            // No wait has run, so its positive PID cannot have been reused.
            // Only this generation's engine and helper commands inherit it.
            // Darwin can return EPERM for a group containing only a
            // zombie. Reap the leader and independently check absence below.
            let _ = unsafe { libc::kill(-group, libc::SIGKILL) };
        }
        while self.child.wait().await.is_err() {
            effects.report(Event::CleanupFailed);
            if stop.changed().await.is_err() {
                return;
            }
        }
        // SAFETY: signal zero only observes group existence. Never send
        // another real signal after reaping the leader.
        while unsafe { libc::kill(-group, 0) } != -1
            || io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
        {
            sleep(Duration::from_millis(40)).await;
        }
        if !drained {
            for kind in [Resource::Child, Resource::Spawn, Resource::Probe] {
                effects.report(Event::Released(kind));
            }
        }
        while self.remove_snapshot().is_err() {
            effects.report(Event::CleanupFailed);
            if stop.changed().await.is_err() {
                return;
            }
        }
        effects.report(Event::Released(Resource::Snapshot));
    }
}
