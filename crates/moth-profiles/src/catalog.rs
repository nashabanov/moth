use moth_core::{
    lifecycle::{Input, ProfileRef},
    observations::InputSource,
};
use moth_user_paths::{private_path, uid};
use moth_xray::config;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::{
        ffi::{OsStrExt, OsStringExt},
        fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    },
    path::PathBuf,
    time::{Duration, Instant},
};
use uuid::Uuid;

mod named;
pub use named::{EditDraft, NamedProfiles, TEMPLATE};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Stage(&'static str),
    Document {
        line: Option<usize>,
        help: &'static str,
    },
    ShareLink {
        line: Option<usize>,
        reason: String,
    },
    InvalidField {
        line: usize,
        field: &'static str,
        help: &'static str,
    },
    ReferencedJson {
        line: usize,
        reason: config::ConfigError,
    },
    ConcurrentEdit,
}
impl Error {
    pub const fn stage(message: &'static str) -> Self {
        Self::Stage(message)
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ShareLink { line, reason } => {
                if let Some(line) = line {
                    write!(f, "Invalid url at line {line} in profiles.toml. ")?;
                }
                f.write_str(reason)
            }
            Self::Document { line, help } => {
                f.write_str("Invalid profiles.toml")?;
                if let Some(line) = line {
                    write!(f, " at line {line}")?;
                }
                write!(f, ". {help}")
            }
            Self::InvalidField { line, field, help } => {
                write!(f, "Invalid {field} at line {line} in profiles.toml. {help}")
            }
            Self::ReferencedJson { line, reason } => {
                write!(f, "Invalid file at line {line} in profiles.toml. {reason}")
            }
            Self::Stage(message) => f.write_str(message),
            Self::ConcurrentEdit => {
                f.write_str("Profiles changed in another editor. Reopen moth edit.")
            }
        }
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;
const PRIVATE: Error = Error::stage("Check the catalog directory ownership and permissions.");
const STORAGE: Error = Error::stage("Cannot read or publish the profile catalog.");
pub const INVALID: Error = Error::stage("Invalid or unsupported profile input.");
const LIMIT: usize = 16 * 1024 * 1024;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    pub name: String,
    pub source: Option<Uuid>,
    pub revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    input_source: Option<InputSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tunnel_dns: Option<std::net::IpAddr>,
    config: String,
    directory: Vec<u8>,
}
impl Profile {
    pub fn manual(name: String, input: Input) -> Result<Self> {
        check_name(&name)?;
        config::endpoint(&input.bytes).map_err(|_| INVALID)?;
        Ok(Self {
            name,
            source: None,
            input_source: input.source,
            revision: 1,
            tunnel_dns: (input.tunnel_dns != moth_core::lifecycle::DEFAULT_TUNNEL_DNS)
                .then_some(input.tunnel_dns),
            config: std::str::from_utf8(&input.bytes)
                .map_err(|_| INVALID)?
                .to_owned(),
            directory: input.directory.as_os_str().as_bytes().to_vec(),
        })
    }
    pub fn input(&self, id: Uuid) -> Input {
        let mut input = Input::new(
            self.config.as_bytes().into(),
            std::ffi::OsString::from_vec(self.directory.clone()).into(),
        );
        input.source = if self.source.is_some() {
            Some(InputSource::Subscription)
        } else {
            self.input_source
        };
        input.tunnel_dns = self
            .tunnel_dns
            .unwrap_or(moth_core::lifecycle::DEFAULT_TUNNEL_DNS);
        input.profile = Some(ProfileRef {
            id,
            revision: self.revision,
        });
        input
    }
}
pub fn check_name(name: &str) -> Result<()> {
    if name.trim().is_empty() || name.len() > 80 || name.chars().any(char::is_control) {
        return Err(Error::stage("Use a printable name of 1 to 80 bytes."));
    }
    Ok(())
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    pub name: String,
    pub(crate) url: String,
    pub(crate) revision: u64,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    version: u32,
    pub profiles: BTreeMap<Uuid, Profile>,
    pub sources: BTreeMap<Uuid, Source>,
}
impl Default for Catalog {
    fn default() -> Self {
        Self {
            version: 1,
            profiles: BTreeMap::new(),
            sources: BTreeMap::new(),
        }
    }
}
pub struct Store(PathBuf);
impl Store {
    pub fn path(&self) -> &std::path::Path {
        &self.0
    }
    pub fn directory() -> Result<PathBuf> {
        match std::env::var_os("MOTH_CATALOG_DIR") {
            Some(path) => Ok(path.into()),
            None => Ok(std::env::home_dir()
                .ok_or(PRIVATE)?
                .join("Library/Application Support/Moth")),
        }
    }
    pub fn discover() -> Result<Self> {
        Self::open(Self::directory()?)
    }

    pub fn discover_existing() -> Result<Self> {
        let path = private_path(Self::directory()?).map_err(|_| PRIVATE)?;
        Self::verify_directory(path)
    }

    pub fn open(path: PathBuf) -> Result<Self> {
        let path = private_path(path).map_err(|_| PRIVATE)?;
        match fs::DirBuilder::new().mode(0o700).create(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err(PRIVATE),
        }
        Self::verify_directory(path)
    }

    fn verify_directory(path: PathBuf) -> Result<Self> {
        let meta = fs::symlink_metadata(&path).map_err(|_| PRIVATE)?;
        if !meta.is_dir() || meta.uid() != uid() || meta.mode() & 0o777 != 0o700 {
            return Err(PRIVATE);
        }
        Ok(Self(path))
    }
    fn read(&self) -> Result<Catalog> {
        let file = match OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(self.0.join("catalog.toml"))
        {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Catalog::default()),
            Err(_) => return Err(STORAGE),
        };
        verify(&file)?;
        let mut data = String::new();
        file.take(LIMIT as u64 + 1)
            .read_to_string(&mut data)
            .map_err(|_| STORAGE)?;
        if data.len() > LIMIT {
            return Err(STORAGE);
        }
        let catalog: Catalog = toml::from_str(&data).map_err(|_| STORAGE)?;
        if catalog.version != 1 {
            return Err(Error::stage("Unsupported profile catalog version."));
        }
        if catalog.profiles.values().any(|p| {
            check_name(&p.name).is_err()
                || p.revision == 0
                || p.config.len() > moth_core::INPUT_LIMIT
                || !p.directory.starts_with(b"/")
                || p.directory.contains(&0)
                || p.source
                    .is_some_and(|id| !catalog.sources.contains_key(&id))
        }) || catalog
            .sources
            .values()
            .any(|s| check_name(&s.name).is_err() || s.revision == 0)
        {
            return Err(STORAGE);
        }
        Ok(catalog)
    }
    fn lock(&self) -> Result<File> {
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(self.0.join("catalog.lock"))
            .map_err(|_| PRIVATE)?;
        verify(&lock)?;
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match lock.try_lock() {
                Ok(()) => break,
                Err(fs::TryLockError::WouldBlock) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(20))
                }
                Err(_) => return Err(Error::stage("Catalog is busy or unavailable.")),
            }
        }
        Ok(lock)
    }
    fn publish(&self, filename: &str, data: &str) -> Result<()> {
        if data.len() > LIMIT {
            return Err(Error::stage("Catalog exceeds its size limit."));
        }
        let mut stage = tempfile::NamedTempFile::new_in(&self.0).map_err(|_| STORAGE)?;
        stage
            .write_all(data.as_bytes())
            .and_then(|_| stage.as_file().sync_all())
            .map_err(|_| STORAGE)?;
        stage.persist(self.0.join(filename)).map_err(|_| STORAGE)?;
        Ok(())
    }
}
fn verify(file: &File) -> Result<()> {
    let m = file.metadata().map_err(|_| PRIVATE)?;
    if !m.is_file() || m.nlink() != 1 || m.uid() != uid() || m.mode() & 0o777 != 0o600 {
        return Err(PRIVATE);
    }
    Ok(())
}
