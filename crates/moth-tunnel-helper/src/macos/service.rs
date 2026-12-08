//! The root-owned endpoint accepts only fixed protocol operations and authenticates
//! kernel peer credentials before reading input. A connection owns its utun lease.
use std::{
    fs,
    io::{self, Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::{
            fs::{FileTypeExt, MetadataExt, PermissionsExt},
            net::{UnixListener, UnixStream},
        },
    },
    path::Path,
    process::ExitCode,
    time::{Duration, Instant},
};

const SOCKET: &str = "/Library/PrivilegedHelperTools/org.moth.tunnel/control.sock";
const VERSION: &[u8; 4] = b"MTH1";

fn uid(stream: &UnixStream) -> io::Result<u32> {
    let (mut user, mut group) = (0, 0);
    // SAFETY: both outputs are writable and the stream stays open during the query.
    if unsafe { libc::getpeereid(stream.as_raw_fd(), &mut user, &mut group) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(user)
}

fn settings(stream: &UnixStream) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))
}

fn read_by(stream: &mut UnixStream, mut buffer: &mut [u8], deadline: Instant) -> io::Result<()> {
    while !buffer.is_empty() {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .ok_or(io::ErrorKind::TimedOut)?;
        stream.set_read_timeout(Some(remaining))?;
        match stream.read(buffer) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => buffer = &mut buffer[n..],
            Err(e) if e.kind() == io::ErrorKind::Interrupted => (),
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn probe() -> io::Result<()> {
    let mut stream = UnixStream::connect(SOCKET)?;
    settings(&stream)?;
    if uid(&stream)? != 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    stream.write_all(b"V")?;
    let mut version = [0; 4];
    stream.read_exact(&mut version)?;
    if &version != VERSION {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

pub(super) fn await_live() -> io::Result<()> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match probe() {
            Ok(()) => return Ok(()),
            Err(_) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(e),
        }
    }
}

pub(crate) fn inspect() -> ExitCode {
    match probe() {
        Ok(()) => 0.into(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => 66.into(),
        Err(e) if e.kind() == io::ErrorKind::InvalidData => 76.into(),
        Err(_) => 78.into(),
    }
}

unsafe extern "C" {
    fn moth_open_utun() -> libc::c_int;
    fn moth_send_fd(peer: libc::c_int, fd: libc::c_int) -> libc::c_int;
}

struct Service {
    journal: super::route::Journal,
    lease: std::sync::Mutex<()>,
    owner: std::sync::Mutex<Option<UnixStream>>,
    quiescing: std::sync::atomic::AtomicBool,
}

fn handle(mut stream: UnixStream, enrolled: u32, state: &Service) -> io::Result<()> {
    use std::sync::atomic::Ordering::SeqCst;
    settings(&stream)?;
    let user = uid(&stream)?;
    if user != enrolled && user != 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let handshake = Instant::now() + Duration::from_secs(2);
    let mut op = [0];
    read_by(&mut stream, &mut op, handshake)?;
    if op == *b"V" {
        return stream.write_all(VERSION);
    }
    if op == *b"Q" && user == 0 {
        state.quiescing.store(true, SeqCst);
        if let Some(channel) = state.owner.lock().map_err(|_| super::invalid())?.as_mut() {
            let _ = channel.write_all(b"!");
        }
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            if let Ok(_idle) = state.lease.try_lock() {
                state.journal.recover_without_fd()?;
                return stream.write_all(b"+");
            }
            if Instant::now() >= deadline {
                state.quiescing.store(false, SeqCst);
                return Err(io::ErrorKind::TimedOut.into());
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    if op == *b"R" && user == enrolled {
        let mut generation = [0; 16];
        read_by(&mut stream, &mut generation, handshake)?;
        let _idle = state
            .lease
            .try_lock()
            .map_err(|_| io::ErrorKind::WouldBlock)?;
        match super::route::Lease::load(&state.journal) {
            Ok(lease) if lease.generation == generation => state.journal.recover_without_fd()?,
            Ok(_) => (), // Another generation was admitted only after reconciliation.
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
        return stream.write_all(b"+");
    }
    if op != *b"F" || user != enrolled {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut version = [0; 4];
    read_by(&mut stream, &mut version, handshake)?;
    if &version != VERSION {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let _lease = state
        .lease
        .try_lock()
        .map_err(|_| io::ErrorKind::WouldBlock)?;
    if state.quiescing.load(SeqCst) {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    // A management transaction locks this same parent exclusively. Fence
    // new admissions before observing or journaling the next interface.
    let admission = fs::File::open("/Library/PrivilegedHelperTools")?;
    admission.try_lock_shared().map_err(io::Error::other)?;
    if Path::new(SOCKET).with_file_name("previous").try_exists()? {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    state.journal.recover_without_fd()?;
    // SAFETY: this adapter has no arguments. Success transfers a fresh connected socket.
    let fd = unsafe { moth_open_utun() };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: successful acquisition transfers sole ownership to this scope.
    let interface = unsafe { OwnedFd::from_raw_fd(fd) };
    let intent = state.journal.begin(super::index(interface.as_raw_fd())?)?;
    // SAFETY: both owned descriptors remain live until sendmsg completes.
    if unsafe { moth_send_fd(stream.as_raw_fd(), interface.as_raw_fd()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    stream.write_all(&intent.generation)?;
    *state.owner.lock().map_err(|_| super::invalid())? = Some(stream.try_clone()?);
    drop(admission);
    struct ClearOwner<'a>(&'a Service);
    impl Drop for ClearOwner<'_> {
        fn drop(&mut self) {
            self.0.owner.lock().expect("lease owner").take();
        }
    }
    let _clear = ClearOwner(state);
    let mut release = [0; 17];
    read_by(
        &mut stream,
        &mut release,
        Instant::now() + Duration::from_secs(30),
    )?;
    if release[0] != b'D' || release[1..] != intent.generation {
        return Err(io::ErrorKind::InvalidData.into());
    }
    drop(interface);
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if state.journal.recover_without_fd().is_ok() {
            break;
        }
        if Instant::now() >= deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    stream.write_all(b"+")
}

pub(super) fn quiesce() -> io::Result<()> {
    let mut stream = UnixStream::connect(SOCKET)?;
    settings(&stream)?;
    if uid(&stream)? != 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    stream.write_all(b"Q")?;
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut ack = [0];
    stream.read_exact(&mut ack)?;
    if ack != *b"+" {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

pub(crate) fn serve(enrolled: u32) -> ExitCode {
    // SAFETY: geteuid reads the current effective UID.
    if unsafe { libc::geteuid() } != 0 || enrolled == 0 {
        return 77.into();
    }
    let result = (|| -> io::Result<()> {
        let path = Path::new(SOCKET);
        let dir = super::install::service_directory()?;
        // A live instance keeps this inode locked across all client connections.
        let _instance = fs::File::open(&dir)?;
        _instance.try_lock().map_err(io::Error::other)?;
        match fs::symlink_metadata(path) {
            Ok(m) if m.file_type().is_socket() && m.uid() == 0 => fs::remove_file(path)?,
            Ok(_) => return Err(io::ErrorKind::InvalidData.into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
        let listener = UnixListener::bind(path)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o666))?;
        let active = std::sync::Arc::new(Service {
            journal: super::route::Journal::lock(&dir)?,
            lease: Default::default(),
            owner: Default::default(),
            quiescing: Default::default(),
        });
        let mut workers = Vec::<std::thread::JoinHandle<()>>::new();
        for stream in listener.incoming() {
            let stream = stream?;
            workers.retain(|w| !w.is_finished());
            if workers.len() < 8 {
                let active = active.clone();
                workers.push(std::thread::spawn(move || {
                    let _ = handle(stream, enrolled, &active);
                }));
            }
        }
        Ok(())
    })();
    if result.is_ok() { 0.into() } else { 78.into() }
}
