//! Reconcile protected installation files after an interrupted launchd change.
use std::{
    fs::{self, File},
    io::{self, Write},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const LABEL: &str = "org.moth.tunnel";
const PLIST: &str = "org.moth.tunnel.plist";

fn invalid() -> io::Error {
    io::Error::other("unverified tunnel installation")
}

struct Layout {
    directory: PathBuf,
    daemons: PathBuf,
    owner: u32,
}

#[derive(Clone, Copy)]
enum Activation {
    Published,
    Pending,
}

trait Jobs {
    fn unload(&mut self, activation: Activation) -> io::Result<()>;
    fn load(&mut self, plist: &Path) -> io::Result<()>;
    fn running(&mut self) -> io::Result<bool>;
    fn healthy(&mut self) -> io::Result<bool> {
        self.running()
    }
}

pub(super) fn protected_acl(file: &File) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    unsafe extern "C" {
        fn moth_protected_acl(fd: i32) -> i32;
    }
    // SAFETY: the ACL adapter examines the live descriptor without taking ownership.
    if unsafe { moth_protected_acl(file.as_raw_fd()) } != 1 {
        return Err(invalid());
    }
    Ok(())
}

impl Layout {
    fn production() -> Self {
        Self {
            directory: "/Library/PrivilegedHelperTools/org.moth.tunnel".into(),
            daemons: "/Library/LaunchDaemons".into(),
            owner: 0,
        }
    }

    fn validate(&self, path: &Path, directory: bool) -> io::Result<()> {
        use std::os::unix::fs::OpenOptionsExt;
        let file = File::options()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)?;
        let m = file.metadata()?;
        protected_acl(&file)?;
        if m.uid() != self.owner
            || m.mode() & 0o022 != 0
            || !(if directory {
                m.is_dir()
            } else {
                m.is_file() && m.nlink() == 1
            })
        {
            return Err(invalid());
        }
        Ok(())
    }

    fn read(&self, path: &Path) -> io::Result<Option<Vec<u8>>> {
        match self.validate(path, false) {
            Ok(()) => fs::read(path).map(Some),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn enter(&self) -> io::Result<File> {
        let parent = self.directory.parent().ok_or_else(invalid)?;
        self.validate(parent, true)?;
        self.validate(&self.daemons, true)?;
        let lock = File::open(parent)?;
        lock.try_lock().map_err(|_| invalid())?;
        Ok(lock)
    }

    fn plist(&self, slot: &str, uid: u32) -> Vec<u8> {
        let exe = self.directory.join(slot);
        format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Label</key><string>{LABEL}</string>
<key>ProgramArguments</key><array><string>{}</string><string>service-v1</string><string>{uid}</string></array>
<key>KeepAlive</key><true/>
</dict></plist>
"#, exe.display()).into_bytes()
    }

    fn slot(&self, plist: &[u8], uid: u32) -> io::Result<&'static str> {
        ["helper-a", "helper-b"]
            .into_iter()
            .find(|s| self.plist(s, uid) == plist)
            .ok_or_else(invalid)
    }

    fn wait_for_service_exit(&self) -> io::Result<File> {
        let directory = File::open(&self.directory)?;
        // launchctl can acknowledge bootout before the service drops this lock.
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match directory.try_lock() {
                Ok(()) => return Ok(directory),
                Err(fs::TryLockError::WouldBlock) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(25));
                }
                Err(error) => return Err(error.into()),
            }
        }
    }

    fn restore(&self, jobs: &mut impl Jobs, uid: u32) -> io::Result<()> {
        let journal = self.directory.join("previous");
        let Some(previous) = self.read(&journal)? else {
            return Ok(());
        };
        let plist = self.daemons.join(PLIST);
        let current = self.read(&plist)?;
        if let Some(bytes) = current.as_ref() {
            self.slot(bytes, uid)?;
        }
        if !previous.is_empty() {
            let slot = self.slot(&previous, uid)?;
            self.validate(&self.directory.join(slot), false)?;
        }
        let activation = if current.as_deref().is_some_and(|p| p != previous) {
            Activation::Pending
        } else {
            Activation::Published
        };
        jobs.unload(activation)?;
        drop(self.wait_for_service_exit()?);
        if previous.is_empty() {
            unlink(&plist)?;
        } else {
            self.replace(&plist, &previous, 0o644)?;
            jobs.load(&plist)?;
        }
        unlink(&journal)
    }

    fn replace(&self, path: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
        use std::os::unix::fs::OpenOptionsExt;
        // The installation lock serializes every publisher. Keep staging in the
        // Moth directory so a successor can identify and remove an interrupted copy.
        let staging = self.directory.join("install-pending");
        match self.validate(&staging, false) {
            Ok(()) => unlink(&staging)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
        let mut file = File::options()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&staging)?;
        file.write_all(bytes)?;
        file.set_permissions(fs::Permissions::from_mode(mode))?;
        file.sync_all()?;
        fs::rename(staging, path)?;
        File::open(&self.directory)?.sync_all()?;
        File::open(path.parent().ok_or_else(invalid)?)?.sync_all()
    }

    fn setup(&self, jobs: &mut impl Jobs, bytes: &[u8], uid: u32) -> io::Result<()> {
        use std::os::unix::fs::DirBuilderExt;
        let _lock = self.enter()?;
        match fs::DirBuilder::new().mode(0o755).create(&self.directory) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
            Ok(()) => fs::set_permissions(&self.directory, fs::Permissions::from_mode(0o755))?,
            Err(e) => return Err(e),
        }
        self.validate(&self.directory, true)?;
        self.restore(jobs, uid)?;
        let plist = self.daemons.join(PLIST);
        let previous = match self.read(&plist)? {
            Some(bytes) => {
                self.slot(&bytes, uid)?;
                bytes
            }
            None => Vec::new(),
        };
        let slot = if previous.is_empty() {
            if jobs.running()? {
                return Err(invalid());
            }
            "helper-a"
        } else {
            let current = self.slot(&previous, uid)?;
            let installed = self
                .read(&self.directory.join(current))?
                .ok_or_else(invalid)?;
            if installed == bytes && jobs.healthy()? {
                return Ok(());
            }
            if current == "helper-a" {
                "helper-b"
            } else {
                "helper-a"
            }
        };
        let binary = self.directory.join(slot);
        self.read(&binary)?;
        self.replace(&binary, bytes, 0o755)?;
        let journal = self.directory.join("previous");
        self.replace(&journal, &previous, 0o600)?;
        let result = (|| {
            jobs.unload(Activation::Published)?;
            // Release the instance lock before launchd starts the successor.
            drop(self.wait_for_service_exit()?);
            self.replace(&plist, &self.plist(slot, uid), 0o644)?;
            jobs.load(&plist)
        })();
        if result.is_err() {
            self.restore(jobs, uid)?;
        } else {
            unlink(&journal)?;
        }
        result
    }

    fn remove(&self, jobs: &mut impl Jobs, uid: u32) -> io::Result<()> {
        let _lock = self.enter()?;
        let plist = self.daemons.join(PLIST);
        match self.validate(&self.directory, true) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return if self.read(&plist)?.is_none() && !jobs.running()? {
                    Ok(())
                } else {
                    Err(invalid())
                };
            }
            result => result?,
        }
        self.restore(jobs, uid)?;
        if let Some(active) = self.read(&plist)? {
            self.slot(&active, uid)?;
            jobs.unload(Activation::Published)?;
            unlink(&plist)?;
        } else if jobs.running()? {
            return Err(invalid());
        }
        let _directory = self.wait_for_service_exit()?;
        let journal = super::route::Journal::lock(&self.directory)?;
        journal.recover_without_fd()?;
        drop(journal);
        unlink(&self.directory.join("lock"))?;
        let socket = self.directory.join("control.sock");
        if let Ok(metadata) = fs::symlink_metadata(&socket) {
            use std::os::unix::fs::FileTypeExt;
            if !metadata.file_type().is_socket() || metadata.uid() != self.owner {
                return Err(invalid());
            }
            unlink(&socket)?;
        }
        for slot in ["helper-a", "helper-b", "pending", "install-pending"] {
            let path = self.directory.join(slot);
            if self.read(&path)?.is_some() {
                unlink(&path)?;
            }
        }
        fs::remove_dir(&self.directory)
    }
}

fn unlink(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => File::open(path.parent().ok_or_else(invalid)?)?.sync_all(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

struct Launchd;

impl Launchd {
    fn command(args: &[&str]) -> io::Result<std::process::ExitStatus> {
        use std::{
            process::{Command, Stdio},
            time::{Duration, Instant},
        };
        let mut child = Command::new("/bin/launchctl")
            .args(args)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(status);
            }
            if Instant::now() >= deadline {
                child.kill()?;
                child.wait()?;
                return Err(io::ErrorKind::TimedOut.into());
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }
}

impl Jobs for Launchd {
    fn healthy(&mut self) -> io::Result<bool> {
        if !self.running()? {
            return Ok(false);
        }
        super::service::await_live()?;
        super::service::accepting()
    }
    fn running(&mut self) -> io::Result<bool> {
        match Self::command(&["print", "system/org.moth.tunnel"])?.code() {
            Some(0) => Ok(true),
            Some(113) => Ok(false),
            _ => Err(invalid()),
        }
    }
    fn unload(&mut self, activation: Activation) -> io::Result<()> {
        if self.running()? && matches!(activation, Activation::Published) {
            super::service::quiesce()?;
        }
        if self.running()? && !Self::command(&["bootout", "system/org.moth.tunnel"])?.success() {
            return Err(invalid());
        }
        Ok(())
    }
    fn load(&mut self, plist: &Path) -> io::Result<()> {
        if !Self::command(&["bootstrap", "system", plist.to_str().ok_or_else(invalid)?])?.success()
        {
            return Err(invalid());
        }
        super::service::await_live()
    }
}

pub(in crate::macos) fn manage(install: bool, uid: u32) -> std::process::ExitCode {
    // SAFETY: geteuid reads process credentials and has no preconditions.
    if unsafe { libc::geteuid() } != 0 || uid == 0 {
        return 77.into();
    }
    let layout = Layout::production();
    let result = (|| {
        layout.validate(Path::new("/Library"), true)?;
        let tools = layout.directory.parent().ok_or_else(invalid)?;
        match fs::symlink_metadata(tools) {
            Err(e) if e.kind() == io::ErrorKind::NotFound && install => {
                use std::os::unix::fs::DirBuilderExt;
                match fs::DirBuilder::new().mode(0o755).create(tools) {
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
                    result => result?,
                }
                // The bootstrap uses umask 077. All service parents must be traversable.
                layout.validate(tools, true)?;
                fs::set_permissions(tools, fs::Permissions::from_mode(0o755))?;
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return if layout.read(&layout.daemons.join(PLIST))?.is_none()
                    && !Launchd.running()?
                {
                    Ok(())
                } else {
                    Err(invalid())
                };
            }
            other => {
                other?;
            }
        }
        if install {
            let path = std::env::current_exe()?;
            layout.validate(path.parent().ok_or_else(invalid)?, true)?;
            layout.validate(&path, false)?;
            layout.setup(&mut Launchd, &fs::read(path)?, uid)
        } else {
            layout.remove(&mut Launchd, uid)
        }
    })();
    if result.is_ok() { 0.into() } else { 78.into() }
}

pub(super) fn service_directory() -> io::Result<PathBuf> {
    let layout = Layout::production();
    for dir in [
        Path::new("/Library"),
        layout.directory.parent().ok_or_else(invalid)?,
        &layout.directory,
    ] {
        layout.validate(dir, true)?;
    }
    Ok(layout.directory)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[derive(Default)]
    struct MockJobs {
        loaded: bool,
        loads: usize,
        fail_next: bool,
        service_directory: Option<PathBuf>,
    }

    impl Jobs for MockJobs {
        fn unload(&mut self, _: Activation) -> io::Result<()> {
            self.loaded = false;
            Ok(())
        }
        fn load(&mut self, _: &Path) -> io::Result<()> {
            self.loads += 1;
            if let Some(path) = &self.service_directory {
                File::open(path)?.try_lock().map_err(io::Error::other)?;
            }
            if std::mem::take(&mut self.fail_next) {
                return Err(invalid());
            }
            self.loaded = true;
            Ok(())
        }
        fn running(&mut self) -> io::Result<bool> {
            Ok(self.loaded)
        }
    }

    #[test]
    fn repeat_install_failed_replacement_and_repeat_removal() {
        let temp = tempfile::tempdir().unwrap();
        let layout = Layout {
            directory: temp.path().join("moth"),
            daemons: temp.path().join("jobs"),
            owner: fs::metadata(temp.path()).unwrap().uid(),
        };
        fs::create_dir(&layout.daemons).unwrap();
        let mut jobs = MockJobs::default();
        for _ in 0..2 {
            layout.setup(&mut jobs, b"first", 501).unwrap();
        }
        assert_eq!(jobs.loads, 1);
        let plist = layout.daemons.join(PLIST);
        let initial = fs::read(&plist).unwrap();
        jobs.fail_next = true;
        assert!(layout.setup(&mut jobs, b"second", 501).is_err());
        assert_eq!(fs::read(&plist).unwrap(), initial);
        assert!(jobs.loaded);
        for _ in 0..2 {
            layout.remove(&mut jobs, 501).unwrap();
        }
        assert!(!plist.exists());
        assert!(!jobs.loaded);
    }

    #[test]
    fn rejects_writable_directory_and_substituted_plist() {
        let temp = tempfile::tempdir().unwrap();
        let layout = Layout {
            directory: temp.path().join("moth"),
            daemons: temp.path().join("jobs"),
            owner: fs::metadata(temp.path()).unwrap().uid(),
        };
        fs::create_dir(&layout.daemons).unwrap();
        fs::set_permissions(&layout.daemons, fs::Permissions::from_mode(0o777)).unwrap();
        let mut jobs = MockJobs::default();
        assert!(layout.setup(&mut jobs, b"first", 501).is_err());
        fs::set_permissions(&layout.daemons, fs::Permissions::from_mode(0o755)).unwrap();
        let foreign = temp.path().join("foreign");
        fs::write(&foreign, b"keep").unwrap();
        symlink(&foreign, layout.daemons.join(PLIST)).unwrap();
        assert!(layout.setup(&mut jobs, b"first", 501).is_err());
        assert!(layout.remove(&mut jobs, 501).is_err());
        assert_eq!(fs::read(foreign).unwrap(), b"keep");
        assert_eq!(jobs.loads, 0);
    }
    #[test]
    fn rejects_acl_write_grants_and_foreign_empty_plists() {
        let temp = tempfile::tempdir().unwrap();
        let layout = Layout {
            directory: temp.path().join("moth"),
            daemons: temp.path().join("jobs"),
            owner: fs::metadata(temp.path()).unwrap().uid(),
        };
        fs::create_dir(&layout.daemons).unwrap();
        let mut jobs = MockJobs::default();
        fs::write(layout.daemons.join(PLIST), []).unwrap();
        assert!(layout.setup(&mut jobs, b"new", 501).is_err());
        assert_eq!(fs::read(layout.daemons.join(PLIST)).unwrap(), b"");
        assert!(
            std::process::Command::new("/bin/chmod")
                .args(["+a", "everyone allow add_file"])
                .arg(&layout.daemons)
                .status()
                .unwrap()
                .success()
        );
        assert!(layout.validate(&layout.daemons, true).is_err());
    }
    #[test]
    fn successor_rolls_back_an_interrupted_upgrade_before_retrying() {
        let temp = tempfile::tempdir().unwrap();
        let layout = Layout {
            directory: temp.path().join("moth"),
            daemons: temp.path().join("jobs"),
            owner: fs::metadata(temp.path()).unwrap().uid(),
        };
        fs::create_dir(&layout.daemons).unwrap();
        let mut jobs = MockJobs::default();
        layout.setup(&mut jobs, b"first", 501).unwrap();
        let plist = layout.daemons.join(PLIST);
        // Durable point after publishing the replacement plist, before its
        // service handshake and commit. The old slot is still recoverable.
        layout
            .replace(
                &layout.directory.join("previous"),
                &fs::read(&plist).unwrap(),
                0o600,
            )
            .unwrap();
        layout
            .replace(&layout.directory.join("helper-b"), b"next", 0o755)
            .unwrap();
        layout
            .replace(&plist, &layout.plist("helper-b", 501), 0o644)
            .unwrap();
        layout.setup(&mut jobs, b"first", 501).unwrap();
        assert_eq!(fs::read(plist).unwrap(), layout.plist("helper-a", 501));
        assert_eq!(jobs.loads, 2);
        assert!(!layout.directory.join("previous").exists());
    }
    #[test]
    fn replacement_waits_for_the_previous_instance_to_exit() {
        let temp = tempfile::tempdir().unwrap();
        let layout = Layout {
            directory: temp.path().join("moth"),
            daemons: temp.path().join("jobs"),
            owner: fs::metadata(temp.path()).unwrap().uid(),
        };
        fs::create_dir(&layout.daemons).unwrap();
        let mut jobs = MockJobs {
            service_directory: Some(layout.directory.clone()),
            ..Default::default()
        };
        layout.setup(&mut jobs, b"first", 501).unwrap();
        let service = File::open(&layout.directory).unwrap();
        service.try_lock().unwrap();
        let previous = layout.directory.join("previous");
        std::thread::scope(|scope| {
            scope.spawn(move || {
                let deadline = Instant::now() + Duration::from_secs(2);
                while !previous.exists() && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(5));
                }
                std::thread::sleep(Duration::from_millis(50));
                drop(service);
            });
            layout.setup(&mut jobs, b"next", 501).unwrap();
        });
        assert_eq!(jobs.loads, 2);
        assert_eq!(
            fs::read(layout.daemons.join(PLIST)).unwrap(),
            layout.plist("helper-b", 501)
        );
        assert!(!layout.directory.join("previous").exists());
    }

    #[test]
    fn removal_waits_for_the_unloaded_service_to_release_its_directory() {
        let temp = tempfile::tempdir().unwrap();
        let layout = Layout {
            directory: temp.path().join("moth"),
            daemons: temp.path().join("jobs"),
            owner: fs::metadata(temp.path()).unwrap().uid(),
        };
        fs::create_dir(&layout.daemons).unwrap();
        let mut jobs = MockJobs::default();
        layout.setup(&mut jobs, b"first", 501).unwrap();
        let service = File::open(&layout.directory).unwrap();
        service.try_lock().unwrap();
        let plist = layout.daemons.join(PLIST);
        std::thread::scope(|scope| {
            scope.spawn(move || {
                let deadline = Instant::now() + Duration::from_secs(2);
                while plist.exists() && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(5));
                }
                std::thread::sleep(Duration::from_millis(50));
                drop(service);
            });
            layout.remove(&mut jobs, 501).unwrap();
        });
        assert!(!layout.directory.exists());
    }

    #[test]
    fn removal_reclaims_interrupted_staging() {
        let temp = tempfile::tempdir().unwrap();
        let layout = Layout {
            directory: temp.path().join("moth"),
            daemons: temp.path().join("jobs"),
            owner: fs::metadata(temp.path()).unwrap().uid(),
        };
        fs::create_dir(&layout.daemons).unwrap();
        let mut jobs = MockJobs::default();
        layout.setup(&mut jobs, b"first", 501).unwrap();
        fs::write(layout.directory.join("install-pending"), b"partial image").unwrap();
        layout.remove(&mut jobs, 501).unwrap();
        assert!(!layout.directory.exists());
    }
}
