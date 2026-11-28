use crate::ipc::{Error, Result};
use std::{
    fs::{self, File, OpenOptions},
    io,
    os::unix::{
        ffi::OsStrExt,
        fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    },
    path::PathBuf,
};
use tokio::net::{UnixListener, UnixStream};

pub(crate) fn uid() -> u32 {
    // SAFETY: geteuid takes no arguments and only reads the process credential.
    unsafe { libc::geteuid() }
}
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
pub(crate) fn private_path(directory: PathBuf) -> Result<PathBuf> {
    if !directory.is_absolute() {
        return Err(Error::UnsafeEndpoint);
    }
    let parent = directory
        .parent()
        .ok_or(Error::UnsafeEndpoint)?
        .canonicalize()
        .map_err(|_| Error::UnsafeEndpoint)?;
    for ancestor in parent.ancestors() {
        let meta = fs::metadata(ancestor).map_err(|_| Error::UnsafeEndpoint)?;
        let trusted_owner = meta.uid() == uid() || meta.uid() == 0;
        let protected = meta.mode() & 0o022 == 0 || (meta.uid() == 0 && meta.mode() & 0o1000 != 0);
        if !trusted_owner || !protected {
            return Err(Error::UnsafeEndpoint);
        }
    }
    let directory = parent.join(directory.file_name().ok_or(Error::UnsafeEndpoint)?);
    Ok(directory)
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
    fn at(directory: PathBuf) -> Result<Self> {
        let directory = private_path(directory)?;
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
    pub(crate) fn bind(&self) -> Result<Option<Bound>> {
        self.prepare()?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(self.directory.join("daemon.lock"))
            .map_err(|_| Error::UnsafeEndpoint)?;
        let m = lock.metadata().map_err(|_| Error::UnsafeEndpoint)?;
        if !m.is_file() || m.uid() != uid() || m.nlink() != 1 || m.mode() & 0o777 != 0o600 {
            return Err(Error::UnsafeEndpoint);
        }
        match lock.try_lock() {
            Ok(()) => {}
            Err(fs::TryLockError::WouldBlock) => return Ok(None),
            Err(_) => return Err(Error::UnsafeEndpoint),
        }
        let listener = UnixListener::bind(&self.socket).map_err(|_| Error::UnsafeEndpoint)?;
        let m = fs::symlink_metadata(&self.socket).map_err(|_| Error::UnsafeEndpoint)?;
        let bound = Bound {
            listener,
            lock,
            socket: self.socket.clone(),
            identity: Some((m.dev(), m.ino())),
        };
        fs::set_permissions(&self.socket, fs::Permissions::from_mode(0o600))
            .map_err(|_| Error::UnsafeEndpoint)?;
        Ok(Some(bound))
    }
}

pub(crate) struct Bound {
    pub(crate) listener: UnixListener,
    lock: File,
    socket: PathBuf,
    identity: Option<(u64, u64)>,
}
impl Bound {
    pub(crate) fn unlink(&mut self) -> Result<()> {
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
        let bound = ep.bind().unwrap().unwrap();
        assert!(ep.bind().unwrap().is_none());
        assert_eq!(fs::metadata(&ep.socket).unwrap().mode() & 0o777, 0o600);
        fs::remove_file(&ep.socket).unwrap();
        fs::write(&ep.socket, b"foreign").unwrap();
        drop(bound);
        assert_eq!(fs::read(&ep.socket).unwrap(), b"foreign");
        assert!(matches!(ep.connect().await, Err(Error::UnsafeEndpoint)));
        assert!(ep.bind().is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
