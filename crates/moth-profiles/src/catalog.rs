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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Stage(&'static str),
    InvalidSubscriptionEntry(usize),
    Managed(Uuid),
    UnknownProfile,
}
impl Error {
    pub const fn stage(message: &'static str) -> Self {
        Self::Stage(message)
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Stage(message) => f.write_str(message),
            Self::InvalidSubscriptionEntry(line) => {
                write!(f, "Invalid subscription entry. (line {line})")
            }
            Self::UnknownProfile => f.write_str("Unknown profile ID."),
            Self::Managed(owner) => write!(
                f,
                "Remove the subscription to remove its managed profiles. Owner: {owner}."
            ),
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
pub struct Profile {
    pub name: String,
    pub source: Option<Uuid>,
    pub revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    input_source: Option<InputSource>,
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
        input.profile = Some(ProfileRef {
            id,
            revision: self.revision,
        });
        input
    }
    pub(crate) fn key(&self) -> &str {
        &self.config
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
pub struct Source {
    pub name: String,
    pub(crate) url: String,
    pub(crate) revision: u64,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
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
    pub fn read(&self) -> Result<Catalog> {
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
    pub fn update<T>(&self, edit: impl FnOnce(&mut Catalog) -> Result<T>) -> Result<T> {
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
        let mut catalog = self.read()?;
        let result = edit(&mut catalog)?;
        let data = toml::to_string(&catalog).map_err(|_| STORAGE)?;
        if data.len() > LIMIT {
            return Err(Error::stage("Catalog exceeds its size limit."));
        }
        let mut stage = tempfile::NamedTempFile::new_in(&self.0).map_err(|_| STORAGE)?;
        stage
            .write_all(data.as_bytes())
            .and_then(|_| stage.as_file().sync_all())
            .map_err(|_| STORAGE)?;
        stage
            .persist(self.0.join("catalog.toml"))
            .map_err(|_| STORAGE)?;
        Ok(result)
    }
    pub fn add(&self, profile: Profile) -> Result<Uuid> {
        self.update(|catalog| {
            let id = Uuid::new_v4();
            catalog.profiles.insert(id, profile);
            Ok(id)
        })
    }
    pub fn remove_manual(&self, id: Uuid) -> Result<()> {
        self.update(|catalog| {
            let profile = catalog.profiles.get(&id).ok_or(Error::UnknownProfile)?;
            if let Some(owner) = profile.source {
                return Err(Error::Managed(owner));
            }
            catalog.profiles.remove(&id);
            Ok(())
        })
    }
    pub fn lookup(&self, id: Uuid) -> Result<Input> {
        self.read()?
            .profiles
            .get(&id)
            .map(|p| p.input(id))
            .ok_or(Error::UnknownProfile)
    }
}
fn verify(file: &File) -> Result<()> {
    let m = file.metadata().map_err(|_| PRIVATE)?;
    if !m.is_file() || m.nlink() != 1 || m.uid() != uid() || m.mode() & 0o777 != 0o600 {
        return Err(PRIVATE);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_rechecks_membership_and_ownership_across_clients() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("catalog");
        let store = Store::open(path.clone()).unwrap();
        let other = Store::open(path).unwrap();
        let input = crate::vless::parse("vless://01234567-89ab-4def-8123-456789abcdef@example.invalid:443?security=tls&type=tcp").unwrap();
        let profile = Profile::manual("Duplicate".into(), input).unwrap();
        let active = store.add(profile.clone()).unwrap();
        let managed = store.add(profile.clone()).unwrap();
        let pinned = store.lookup(active).unwrap();
        let owner = Uuid::new_v4();
        other
            .update(|catalog| {
                catalog.sources.insert(
                    owner,
                    Source {
                        name: "Provider".into(),
                        url: "https://example.invalid/feed".into(),
                        revision: 1,
                    },
                );
                catalog.profiles.get_mut(&managed).unwrap().source = Some(owner);
                Ok(())
            })
            .unwrap();

        let (removed, added) = std::thread::scope(|scope| {
            let removal = scope.spawn(|| store.remove_manual(active));
            let insertion = scope.spawn(|| other.add(profile));
            (removal.join().unwrap(), insertion.join().unwrap().unwrap())
        });
        assert_eq!(removed, Ok(()));
        assert_eq!(
            pinned.profile,
            Some(ProfileRef {
                id: active,
                revision: 1
            })
        );
        assert!(!pinned.bytes.is_empty());
        assert_eq!(other.remove_manual(active), Err(Error::UnknownProfile));
        assert_eq!(store.remove_manual(managed), Err(Error::Managed(owner)));
        let remaining = store.read().unwrap();
        assert_eq!(remaining.profiles.len(), 2);
        assert!(remaining.profiles.contains_key(&added));
        assert_eq!(remaining.profiles[&managed].source, Some(owner));
    }

    #[test]
    fn manual_json_reopens_with_execution_context_and_survives_deletion() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().canonicalize().unwrap();
        let path = directory.join("catalog");
        let source = directory.join("source.json");
        let bytes = br#"{
          "inbounds": [{"protocol":"socks","listen":"127.0.0.1","port":1080}],
          "outbounds": [{"protocol":"trojan","settings":{"address":"example.invalid","port":443,"password":"fixture-secret"}}]
        }"#;
        fs::write(&source, bytes).unwrap();
        let store = Store::open(path.clone()).unwrap();
        let input = config::read_input(&source).unwrap_or_else(|_| panic!("read fixture input"));
        let id = store
            .add(Profile::manual("Manual".into(), input).unwrap())
            .unwrap();
        drop(store);
        fs::remove_file(source).unwrap();

        let reopened = Store::open(path.clone()).unwrap();
        let captured = reopened.lookup(id).unwrap();
        assert_eq!(captured.source, Some(InputSource::Json));

        let catalog_path = path.join("catalog.toml");
        let encoded = fs::read_to_string(&catalog_path).unwrap();
        let legacy = encoded
            .lines()
            .filter(|line| !line.starts_with("input_source"))
            .collect::<Vec<_>>()
            .join("\n");
        assert_ne!(encoded.trim_end(), legacy);
        fs::write(catalog_path, legacy).unwrap();
        let unknown = reopened.lookup(id).unwrap();
        assert_eq!(&*unknown.bytes, bytes);
        assert_eq!(unknown.source, None);
        reopened
            .update(|catalog| {
                assert!(catalog.profiles.remove(&id).is_some());
                Ok(())
            })
            .unwrap();
        let deleted = Store::open(path).unwrap();
        assert_eq!(deleted.lookup(id).err(), Some(Error::UnknownProfile));
        assert_eq!(&*captured.bytes, bytes);
        assert_eq!(captured.directory, directory);
        assert_eq!(captured.profile, Some(ProfileRef { id, revision: 1 }));
        assert!(config::endpoint(&captured.bytes).is_ok());
    }
}
