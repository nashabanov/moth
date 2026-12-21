use crate::ipc::{Error, Result};
use moth_user_paths::uid;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::unix::{
        ffi::OsStrExt,
        fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    },
    path::PathBuf,
};
use tokio::net::{UnixListener, UnixStream};

fn authorize(peer: u32) -> Result<()> {
    if peer == uid() {
        Ok(())
    } else {
        Err(Error::UnsafeEndpoint)
    }
}
pub(crate) fn verify_peer(stream: &UnixStream) -> Result<()> {
    authorize(stream.peer_cred().map_err(|_| Error::UnsafeEndpoint)?.uid())
}

#[cfg(not(target_os = "macos"))]
fn system_directory() -> Result<PathBuf> {
    Err(Error::Unavailable)
}

#[cfg(target_os = "macos")]
fn system_directory() -> Result<PathBuf> {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};
    let mut buffer = vec![0; libc::PATH_MAX as usize];
    // SAFETY: confstr writes at most buffer.len() bytes into this owned array.
    let n = unsafe {
        libc::confstr(
            libc::_CS_DARWIN_USER_TEMP_DIR,
            buffer.as_mut_ptr().cast(),
            buffer.len(),
        )
    };
    if n <= 1 || n > buffer.len() {
        return Err(Error::Unavailable);
    }
    buffer.truncate(n - 1);
    Ok(PathBuf::from(OsString::from_vec(buffer)).join("moth"))
}
pub(crate) struct Endpoint {
    directory: PathBuf,
    socket: PathBuf,
}
impl Endpoint {
    pub(crate) fn discover() -> Result<Self> {
        let directory = match std::env::var_os("MOTH_RUNTIME_DIR") {
            Some(path) => PathBuf::from(path),
            None => system_directory()?,
        };
        Self::at(directory)
    }
    pub(crate) fn at(directory: PathBuf) -> Result<Self> {
        let directory =
            moth_user_paths::private_path(directory).map_err(|_| Error::UnsafeEndpoint)?;
        let socket = directory.join("control.sock");
        if socket.as_os_str().as_bytes().len() >= 104 {
            return Err(Error::UnsafeEndpoint);
        }
        Ok(Self { directory, socket })
    }
    fn check_directory(&self) -> Result<bool> {
        match fs::symlink_metadata(&self.directory) {
            Ok(m) if m.is_dir() && m.uid() == uid() && m.mode() & 0o777 == 0o700 => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            _ => Err(Error::UnsafeEndpoint),
        }
    }
    pub(crate) async fn connect(&self) -> Result<Option<UnixStream>> {
        match self.connect_control().await {
            Err(Error::EndpointOccupied) if self.orphaned()? => Ok(None),
            result => result,
        }
    }

    /// Explicit daemon control preserves even a recorded socket after a crash.
    pub(crate) async fn connect_control(&self) -> Result<Option<UnixStream>> {
        if !self.check_directory()? {
            return Ok(None);
        }
        match fs::symlink_metadata(&self.socket) {
            Ok(m) if m.file_type().is_socket() && m.uid() == uid() && m.mode() & 0o777 == 0o600 => {
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            _ => return Err(Error::UnsafeEndpoint),
        }
        let stream = match UnixStream::connect(&self.socket).await {
            Ok(stream) => stream,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => {
                return Err(Error::EndpointOccupied);
            }
            Err(_) => return Err(Error::Unavailable),
        };
        verify_peer(&stream)?;
        Ok(Some(stream))
    }
    pub(crate) fn prepare(&self) -> Result<()> {
        if !self.check_directory()? {
            match fs::DirBuilder::new().mode(0o700).create(&self.directory) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(_) => return Err(Error::UnsafeEndpoint),
            }
            if !self.check_directory()? {
                return Err(Error::UnsafeEndpoint);
            }
        }
        Ok(())
    }
    fn open_lock(&self, create: bool) -> Result<File> {
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(create)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(self.directory.join("daemon.lock"))
            .map_err(|_| Error::UnsafeEndpoint)?;
        let m = lock.metadata().map_err(|_| Error::UnsafeEndpoint)?;
        if !m.is_file() || m.uid() != uid() || m.nlink() != 1 || m.mode() & 0o777 != 0o600 {
            return Err(Error::UnsafeEndpoint);
        }
        Ok(lock)
    }

    fn recorded(&self, lock: &File) -> Result<bool> {
        use std::os::unix::fs::FileExt;
        let m = match fs::symlink_metadata(&self.socket) {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(_) => return Err(Error::UnsafeEndpoint),
        };
        if !m.file_type().is_socket() || m.uid() != uid() || m.mode() & 0o777 != 0o600 {
            return Ok(false);
        }
        let owner = lock.metadata().map_err(|_| Error::UnsafeEndpoint)?;
        if owner.dev() != m.dev() {
            return Ok(false);
        }
        let mut bytes = [0; 40];
        let n = lock
            .read_at(&mut bytes, 0)
            .map_err(|_| Error::UnsafeEndpoint)?;
        Ok(match (owner.len(), n) {
            // Legacy records have no lock identity. Require the exact original device.
            (32, 32) => bytes[..32] == identity_record(m.dev(), &m),
            (40, 40) => bytes == socket_record(&owner, &m),
            _ => false,
        })
    }

    /// Confirm absence under the same lock used to publish the listener.
    pub(crate) fn stopped(&self) -> Result<bool> {
        if !self.check_directory()? {
            return Ok(true);
        }
        let lock = match fs::symlink_metadata(self.directory.join("daemon.lock")) {
            Ok(_) => Some(self.open_lock(false)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(_) => return Err(Error::UnsafeEndpoint),
        };
        if let Some(file) = &lock {
            match file.try_lock() {
                Ok(()) => {}
                Err(fs::TryLockError::WouldBlock) => return Ok(false),
                Err(_) => return Err(Error::UnsafeEndpoint),
            }
        }
        match fs::symlink_metadata(&self.socket) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(true),
            _ => Err(Error::EndpointOccupied),
        }
    }

    fn orphaned(&self) -> Result<bool> {
        if !self
            .directory
            .join("daemon.lock")
            .try_exists()
            .map_err(|_| Error::UnsafeEndpoint)?
        {
            return Ok(false);
        }
        let lock = self.open_lock(false)?;
        match lock.try_lock() {
            Ok(()) => self.recorded(&lock),
            Err(fs::TryLockError::WouldBlock) => Ok(false),
            Err(_) => Err(Error::UnsafeEndpoint),
        }
    }

    pub(crate) fn bind(&self) -> Result<Option<Bound>> {
        self.prepare()?;
        let lock = self.open_lock(true)?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(fs::TryLockError::WouldBlock) => return Ok(None),
            Err(_) => return Err(Error::UnsafeEndpoint),
        }
        if self.recorded(&lock)? {
            fs::remove_file(&self.socket).map_err(|_| Error::UnsafeEndpoint)?;
        }
        let listener = UnixListener::bind(&self.socket).map_err(|_| Error::UnsafeEndpoint)?;
        let m = fs::symlink_metadata(&self.socket).map_err(|_| Error::UnsafeEndpoint)?;
        let mut bound = Bound {
            listener,
            lock,
            socket: self.socket.clone(),
            identity: Some((m.dev(), m.ino())),
        };
        fs::set_permissions(&self.socket, fs::Permissions::from_mode(0o600))
            .map_err(|_| Error::UnsafeEndpoint)?;
        let m = fs::symlink_metadata(&self.socket).map_err(|_| Error::UnsafeEndpoint)?;
        let owner = bound.lock.metadata().map_err(|_| Error::UnsafeEndpoint)?;
        bound
            .lock
            .set_len(0)
            .and_then(|_| bound.lock.write_all(&socket_record(&owner, &m)))
            .and_then(|_| bound.lock.sync_all())
            .map_err(|_| Error::UnsafeEndpoint)?;
        Ok(Some(bound))
    }
}

// Mount numbers can change across boots. Anchor both inodes to the same
// filesystem at verification time and reject records copied to a new lock.
fn socket_record(owner: &fs::Metadata, socket: &fs::Metadata) -> [u8; 40] {
    let mut record = [0; 40];
    record[..8].copy_from_slice(b"MOTHSK02");
    record[8..].copy_from_slice(&identity_record(owner.ino(), socket));
    record
}

fn identity_record(anchor: u64, metadata: &fs::Metadata) -> [u8; 32] {
    let mut record = [0; 32];
    record[..8].copy_from_slice(&anchor.to_be_bytes());
    record[8..16].copy_from_slice(&metadata.ino().to_be_bytes());
    record[16..24].copy_from_slice(&metadata.ctime().to_be_bytes());
    record[24..].copy_from_slice(&metadata.ctime_nsec().to_be_bytes());
    record
}

pub struct Bound {
    listener: UnixListener,
    lock: File,
    socket: PathBuf,
    identity: Option<(u64, u64)>,
}
impl Bound {
    pub async fn accept(&self) -> io::Result<UnixStream> {
        self.listener.accept().await.map(|(stream, _)| stream)
    }
    pub fn unlink(&mut self) -> Result<()> {
        let Some(identity) = self.identity else {
            return Ok(());
        };
        match fs::symlink_metadata(&self.socket) {
            Ok(m) if m.file_type().is_socket() && (m.dev(), m.ino()) == identity => {
                fs::remove_file(&self.socket).map_err(|_| Error::UnsafeEndpoint)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            _ => Err(Error::UnsafeEndpoint),
        }?;
        self.identity = None;
        Ok(())
    }
}
impl Drop for Bound {
    fn drop(&mut self) {
        let _ = self.unlink();
        // A concurrently spawned child can retain a duplicate descriptor until exec.
        let _ = self.lock.unlock();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuses_credentials_for_a_different_user() {
        assert_eq!(authorize(uid().wrapping_add(1)), Err(Error::UnsafeEndpoint));
    }
    #[tokio::test]
    async fn dropping_endpoint_releases_lock_while_a_duplicate_descriptor_exists() {
        let root = tempfile::tempdir().unwrap();
        let ep = Endpoint::at(root.path().join("run")).unwrap();
        let bound = ep.bind().unwrap().unwrap();
        let duplicate = bound.lock.try_clone().unwrap();
        drop(bound);
        assert!(ep.bind().unwrap().is_some());
        drop(duplicate);
    }
    #[tokio::test]
    async fn lock_and_socket_are_private_and_foreign_entries_survive() {
        let root = std::env::temp_dir().join(format!("moth-endpoint-{}", std::process::id()));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&root)
            .unwrap();
        let ep = Endpoint::at(root.join("run")).unwrap();
        let mut bound = ep.bind().unwrap().unwrap();
        assert!(ep.bind().unwrap().is_none());
        assert_eq!(fs::metadata(&ep.socket).unwrap().mode() & 0o777, 0o600);
        fs::remove_file(&ep.socket).unwrap();
        fs::write(&ep.socket, b"foreign").unwrap();
        assert_eq!(bound.unlink(), Err(Error::UnsafeEndpoint));
        drop(bound);
        assert_eq!(fs::read(&ep.socket).unwrap(), b"foreign");
        assert!(matches!(ep.connect().await, Err(Error::UnsafeEndpoint)));
        assert!(ep.bind().is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[tokio::test]
    async fn restart_record_is_bound_to_lock_inode_instead_of_mount_number() {
        let root = tempfile::tempdir().unwrap();
        let ep = Endpoint::at(root.path().join("run")).unwrap();
        let mut original = ep.bind().unwrap().unwrap();
        original.identity = None;
        drop(original);
        let lock = ep.directory.join("daemon.lock");
        let bytes = fs::read(&lock).unwrap();
        assert_eq!(bytes.len(), 40);
        assert_eq!(
            &bytes[8..16],
            &fs::metadata(&lock).unwrap().ino().to_be_bytes()
        );

        let saved = ep.directory.join("saved");
        fs::rename(&lock, &saved).unwrap();
        fs::copy(&saved, &lock).unwrap();
        assert!(matches!(ep.connect().await, Err(Error::EndpointOccupied)));
        assert!(ep.bind().is_err());
        assert!(ep.socket.exists());
        fs::rename(saved, lock).unwrap();
        assert!(ep.bind().unwrap().is_some());
    }

    #[tokio::test]
    async fn legacy_record_requires_exact_device_and_socket_identity() {
        let root = tempfile::tempdir().unwrap();
        let ep = Endpoint::at(root.path().join("run")).unwrap();
        let mut original = ep.bind().unwrap().unwrap();
        original.identity = None;
        drop(original);
        let lock = ep.directory.join("daemon.lock");
        let socket = fs::symlink_metadata(&ep.socket).unwrap();
        fs::write(&lock, identity_record(socket.dev() ^ 1, &socket)).unwrap();
        assert!(matches!(ep.connect().await, Err(Error::EndpointOccupied)));
        assert!(ep.bind().is_err());
        assert!(ep.socket.exists());
        fs::write(&lock, identity_record(socket.dev(), &socket)).unwrap();
        let next = ep.bind().unwrap().unwrap();
        assert_eq!(next.lock.metadata().unwrap().len(), 40);
    }

    #[tokio::test]
    async fn successor_rebinds_recorded_endpoint_after_owner_loss() {
        let root = tempfile::tempdir().unwrap();
        let ep = Endpoint::at(root.path().join("run")).unwrap();
        let mut original = ep.bind().unwrap().unwrap();
        original.identity = None; // simulate crash without unlinking the socket
        drop(original);
        assert!(ep.connect().await.unwrap().is_none());
        let next = ep.bind().unwrap().unwrap();
        assert!(ep.connect().await.unwrap().is_some());
        drop(next);
    }
}
