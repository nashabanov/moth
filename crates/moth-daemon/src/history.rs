//! Private attempt history. Only typed stage values cross the persistence boundary.
use moth_core::{
    lifecycle::{Fault, ProfileRef, valid_profile_name},
    observations::CheckOutcome,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

const LIMIT: usize = 1024 * 1024;
const ATTEMPTS: usize = 32;
const EVENTS: usize = 64;
const UNAVAILABLE: &str =
    "History unavailable. Check the private Moth directory and its permissions.";

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Kind {
    Connect,
    Tunnel,
    Verify,
}
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Stage {
    Validated,
    Preflight,
    Starting,
    Ready(std::net::SocketAddr),
    TunnelReady,
    TunnelCleanupFailed,
    Checking,
    Checked(CheckOutcome, u64),
    Finished(CheckOutcome),
    Stopping,
    Released,
    Failed(Fault),
    Invalid,
    UnknownProfile,
    CatalogUnavailable,
    Cancelled,
    CleanupFailed,
    EngineRefusedConnection,
    EngineBindConflict,
}
impl Stage {
    fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Released
                | Self::Invalid
                | Self::UnknownProfile
                | Self::CatalogUnavailable
                | Self::Cancelled
                | Self::Finished(_)
        )
    }
    pub fn description(self) -> String {
        match self {
            Self::Validated => "Configuration accepted".into(),
            Self::Preflight => "Checking configuration with Xray".into(),
            Self::Starting => "Starting Xray".into(),
            Self::TunnelReady => "System tunnel ready".into(),
            Self::TunnelCleanupFailed => "Cleanup incomplete. Retry moth tunnel down.".into(),
            Self::Ready(address) => format!("Local proxy ready at {address}"),
            Self::Checking => format!("Checking {}", moth_core::observations::VERIFY_URL),
            Self::Finished(outcome) => format!("Verification complete · {}", outcome.description()),
            Self::Checked(outcome, elapsed) => format!("{} · {elapsed} ms", outcome.description()),
            Self::Stopping => "Stopping and releasing resources".into(),
            Self::Released => "Cleanup complete".into(),
            Self::Failed(fault) => fault.guidance().into(),
            Self::CatalogUnavailable => "Cannot read the saved profiles. Check the private Moth directory, its permissions and the saved catalog.".into(),
            Self::UnknownProfile => "Unknown saved profile. Check the name in moth edit.".into(),
            Self::Invalid => "Configuration rejected. Check the profile in moth edit.".into(),
            Self::Cancelled => "Attempt cancelled".into(),
            Self::EngineRefusedConnection => "Xray reported a refused connection".into(),
            Self::EngineBindConflict => "Xray reported an occupied address".into(),
            Self::CleanupFailed => "Cleanup incomplete. Retry moth down.".into(),
        }
    }
}
#[derive(Serialize, Deserialize)]
struct Event {
    time: u64,
    stage: Stage,
}
#[derive(Serialize, Deserialize)]
struct Attempt {
    id: Uuid,
    name: String,
    profile: Option<ProfileRef>,
    kind: Kind,
    omitted: bool,
    events: Vec<Event>,
}
#[derive(Clone)]
pub struct History {
    directory: PathBuf,
    failed: std::sync::Arc<std::sync::atomic::AtomicBool>,
}
impl History {
    /// The composition root supplies the verified per-user directory.
    pub fn new(directory: PathBuf) -> Self {
        Self {
            directory,
            failed: Default::default(),
        }
    }
    pub fn unavailable(&self) -> bool {
        self.failed.load(std::sync::atomic::Ordering::Relaxed)
    }
    fn load(&self) -> io::Result<VecDeque<Attempt>> {
        self.read_groups().map(|(groups, _)| groups)
    }
    fn read_groups(&self) -> io::Result<(VecDeque<Attempt>, bool)> {
        let path = self.directory.join("attempts.jsonl");
        let file = match OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)
        {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Default::default()),
            Err(e) => return Err(e),
        };
        private_file(&file)?;
        let mut data = Vec::new();
        file.take(LIMIT as u64 + 1).read_to_end(&mut data)?;
        if data.len() > LIMIT {
            return Err(io::Error::other(UNAVAILABLE));
        }
        let complete = data.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
        let truncated = complete < data.len();
        let mut groups = VecDeque::new();
        for line in data[..complete]
            .split(|&b| b == b'\n')
            .filter(|line| !line.is_empty())
        {
            if groups.len() == ATTEMPTS {
                return Err(io::Error::other(UNAVAILABLE));
            }
            groups.push_back(serde_json::from_slice::<Attempt>(line)?);
        }
        if groups.len() > ATTEMPTS
            || groups.iter().any(|a| {
                !valid_profile_name(&a.name) || a.events.len() > EVENTS || a.events.is_empty()
            })
        {
            return Err(io::Error::other(UNAVAILABLE));
        }
        Ok((groups, truncated))
    }
    pub fn begin(
        &self,
        name: &str,
        profile: Option<ProfileRef>,
        kind: Kind,
        stage: Stage,
    ) -> io::Result<Recorder> {
        self.begin_attempt(Uuid::new_v4(), name, profile, kind, stage)
    }
    pub(super) fn begin_attempt(
        &self,
        id: Uuid,
        name: &str,
        profile: Option<ProfileRef>,
        kind: Kind,
        stage: Stage,
    ) -> io::Result<Recorder> {
        if !valid_profile_name(name) {
            return Err(io::Error::other(UNAVAILABLE));
        }
        self.update(|groups| {
            if groups.len() >= ATTEMPTS {
                let index = groups
                    .iter()
                    .position(|a| a.events.last().is_some_and(|e| e.stage.is_terminal()))
                    .unwrap_or(0);
                groups.remove(index);
            }
            groups.push_back(Attempt {
                id,
                name: name.into(),
                profile,
                kind,
                omitted: false,
                events: vec![Event { time: now(), stage }],
            });
            Ok(())
        })?;
        Ok(Recorder {
            history: self.clone(),
            id,
        })
    }
    fn update(
        &self,
        edit: impl FnOnce(&mut VecDeque<Attempt>) -> io::Result<()>,
    ) -> io::Result<()> {
        let result = self.update_locked(edit);
        if result.is_err() {
            self.failed
                .store(true, std::sync::atomic::Ordering::Relaxed);
        }
        result
    }
    fn update_locked(
        &self,
        edit: impl FnOnce(&mut VecDeque<Attempt>) -> io::Result<()>,
    ) -> io::Result<()> {
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(self.directory.join("attempts.lock"))?;
        private_file(&lock)?;
        let until = std::time::Instant::now() + std::time::Duration::from_millis(250);
        loop {
            match lock.try_lock() {
                Ok(()) => break,
                Err(fs::TryLockError::WouldBlock) if std::time::Instant::now() < until => {
                    std::thread::sleep(std::time::Duration::from_millis(2))
                }
                Err(_) => return Err(io::Error::other(UNAVAILABLE)),
            }
        }
        let mut groups = self.load()?;
        edit(&mut groups)?;
        let mut data = Vec::new();
        for group in &groups {
            serde_json::to_writer(&mut data, group)?;
            data.push(b'\n');
        }
        if data.len() > LIMIT {
            return Err(io::Error::other(UNAVAILABLE));
        }
        let mut stage = tempfile::NamedTempFile::new_in(&self.directory)?;
        stage.write_all(&data)?;
        stage.as_file().sync_all()?;
        stage.persist(self.directory.join("attempts.jsonl"))?;
        Ok(())
    }
    pub fn checks(&self) -> Result<Vec<(ProfileRef, CheckOutcome, u64)>, &'static str> {
        let groups = self.load().map_err(|_| UNAVAILABLE)?;
        Ok(groups
            .into_iter()
            .rev()
            .filter(|a| a.kind == Kind::Verify)
            .filter_map(|a| {
                let profile = a.profile?;
                let event = a.events.last()?;
                let outcome = match event.stage {
                    Stage::Finished(outcome) => outcome,
                    Stage::CleanupFailed => CheckOutcome::Setup,
                    _ => return None,
                };
                Some((profile, outcome, event.time.saturating_mul(1000)))
            })
            .collect())
    }
    pub fn render(&self, name: Option<&str>) -> Result<String, &'static str> {
        let (groups, truncated) = self.read_groups().map_err(|_| UNAVAILABLE)?;
        let mut text = String::new();
        for group in groups
            .iter()
            .rev()
            .filter(|a| name.is_none_or(|n| a.name == n))
            .take(if name.is_none() { 1 } else { ATTEMPTS })
        {
            if !text.is_empty() {
                text.push('\n');
            }
            let kind = match group.kind {
                Kind::Connect => "Connect",
                Kind::Tunnel => "Tunnel",
                Kind::Verify => "Verify",
            };
            text.push_str(&format!(
                "{} · {} · {}\n",
                group.name,
                kind,
                timestamp(group.events[0].time)
            ));
            if group.omitted {
                text.push_str("Some intermediate events omitted\n");
            }
            for event in &group.events {
                text.push_str(&format!(
                    "{}  {}\n",
                    timestamp(event.time),
                    event.stage.description()
                ));
            }
            if !group.events.last().is_some_and(|e| e.stage.is_terminal()) {
                text.push_str("No final outcome recorded.\n");
            }
        }
        if text.is_empty() {
            text.push_str("No recorded attempts.\n");
        }
        if truncated {
            text.push_str("History ends with an incomplete record.\n");
        }
        Ok(text)
    }
}
fn private_file(file: &fs::File) -> io::Result<()> {
    let meta = file.metadata()?;
    // SAFETY: geteuid has no arguments and only reads this process's effective UID.
    if !meta.is_file()
        || meta.nlink() != 1
        || meta.mode() & 0o777 != 0o600
        || meta.uid() != unsafe { libc::geteuid() }
    {
        return Err(io::Error::other(UNAVAILABLE));
    }
    Ok(())
}
pub struct Recorder {
    history: History,
    id: Uuid,
}
impl Recorder {
    pub fn record(&self, stage: Stage) -> io::Result<()> {
        self.history.update(|groups| {
            let index = groups
                .iter()
                .position(|a| a.id == self.id)
                .ok_or_else(|| io::Error::other(UNAVAILABLE))?;
            let mut group = groups.remove(index).expect("matched attempt");
            if group.events.len() >= EVENTS {
                group.events.remove(1);
                group.omitted = true;
            }
            group.events.push(Event { time: now(), stage });
            groups.push_back(group);
            Ok(())
        })
    }
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn timestamp(time: u64) -> String {
    let Ok(seconds) = libc::time_t::try_from(time) else {
        return "Unknown time".into();
    };
    let mut out = std::mem::MaybeUninit::<libc::tm>::uninit();
    // SAFETY: localtime_r initializes the supplied tm on success. Both pointers
    // are valid for the call and the returned zone pointer is never dereferenced.
    let tm = unsafe {
        if libc::localtime_r(&seconds, out.as_mut_ptr()).is_null() {
            return "Unknown time".into();
        }
        out.assume_init()
    };
    let offset = tm.tm_gmtoff.unsigned_abs() / 60;
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {}{:02}:{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec,
        if tm.tm_gmtoff < 0 { '-' } else { '+' },
        offset / 60,
        offset % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn publish_verification_evidence_only_after_cleanup() {
        let root = tempfile::tempdir().unwrap();
        let history = History::new(root.path().into());
        let pin = ProfileRef {
            id: Uuid::new_v4(),
            revision: 1,
        };
        let attempt = history
            .begin("office", Some(pin), Kind::Verify, Stage::Checking)
            .unwrap();
        attempt
            .record(Stage::Checked(CheckOutcome::Reachable, 10))
            .unwrap();
        assert!(history.checks().unwrap().is_empty());
        attempt.record(Stage::CleanupFailed).unwrap();
        assert_eq!(history.checks().unwrap()[0].1, CheckOutcome::Setup);
    }
    #[test]
    fn busy_journal_reports_unavailable_without_overwriting_history() {
        let root = tempfile::tempdir().unwrap();
        let history = History::new(root.path().into());
        let owner = history
            .begin("session", None, Kind::Connect, Stage::Starting)
            .unwrap();
        let lock = fs::File::open(root.path().join("attempts.lock")).unwrap();
        lock.lock().unwrap();
        assert!(
            history
                .begin("other", None, Kind::Connect, Stage::Starting)
                .is_err()
        );
        assert!(history.unavailable());
        assert_eq!(history.load().unwrap().len(), 1);
        drop(lock);
        owner.record(Stage::Released).unwrap();
        assert!(
            history
                .begin("other", None, Kind::Connect, Stage::Starting)
                .is_ok()
        );
        assert_eq!(history.load().unwrap().len(), 2);
    }

    #[test]
    fn concurrent_recorders_preserve_each_attempt_and_surface_write_failure() {
        // Keep synchronous storage latency out of the uncontended-success
        // assertion on shared Linux runners. The busy case uses the ordinary FS.
        #[cfg(target_os = "linux")]
        let root = tempfile::tempdir_in("/dev/shm")
            .or_else(|_| tempfile::tempdir())
            .unwrap();
        #[cfg(not(target_os = "linux"))]
        let root = tempfile::tempdir().unwrap();
        let history = History::new(root.path().into());
        std::thread::scope(|scope| {
            for name in ["office", "home", "lab", "travel"] {
                let history = &history;
                scope.spawn(move || {
                    let log = history
                        .begin(name, None, Kind::Connect, Stage::Starting)
                        .unwrap();
                    log.record(Stage::Released).unwrap();
                });
            }
        });
        assert_eq!(history.load().unwrap().len(), 4);
        let blocked = History::new(root.path().join("missing"));
        assert!(
            blocked
                .begin("office", None, Kind::Verify, Stage::Validated)
                .is_err()
        );
        assert!(blocked.unavailable());
    }
    #[test]
    fn read_complete_attempts_after_a_partial_tail_and_mark_the_gap() {
        let root = tempfile::tempdir().unwrap();
        let history = History::new(root.path().into());
        history
            .begin("office", None, Kind::Connect, Stage::Invalid)
            .unwrap();
        let mut journal = OpenOptions::new()
            .append(true)
            .open(root.path().join("attempts.jsonl"))
            .unwrap();
        journal
            .write_all(b"{\"private\":\"synthetic-secret")
            .unwrap();
        let rendered = history.render(None).unwrap();
        assert!(rendered.contains("office") && rendered.contains("incomplete record"));
        assert!(!rendered.contains("synthetic-secret"));
    }
    #[test]
    fn retention_preserves_open_session_and_bounds_events() {
        let root = tempfile::tempdir().unwrap();
        let history = History::new(root.path().into());
        let session = history
            .begin("office", None, Kind::Connect, Stage::Validated)
            .unwrap();
        for _ in 0..40 {
            history
                .begin("home", None, Kind::Verify, Stage::Invalid)
                .unwrap();
        }
        for _ in 0..70 {
            session.record(Stage::Starting).unwrap();
        }
        session.record(Stage::Released).unwrap();
        let groups = history.load().unwrap();
        assert_eq!(groups.len(), ATTEMPTS);
        let out = history.render(Some("office")).unwrap();
        assert!(out.contains("omitted") && out.contains("Cleanup complete"));
    }
}
