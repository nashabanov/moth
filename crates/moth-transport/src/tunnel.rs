//! Darwin helper client for a dedicated packet worker. The worker performs
//! descriptor reception before any packet spawn and has no competing spawner.
use moth_core::lifecycle::Fault;
use std::{
    io, mem,
    os::fd::{AsFd, AsRawFd, FromRawFd, OwnedFd},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt, Interest},
    net::UnixStream,
    time::timeout,
};

const SOCKET: &str = "/Library/PrivilegedHelperTools/org.moth.tunnel/control.sock";
const BUDGET: Duration = Duration::from_secs(3);

async fn connect() -> io::Result<UnixStream> {
    let stream = UnixStream::connect(SOCKET).await?;
    let (mut uid, mut gid) = (0, 0);
    // SAFETY: the live socket and writable credential outputs outlive the syscall.
    if unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) } != 0 || uid != 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(stream)
}

async fn check_version(stream: &mut UnixStream) -> io::Result<()> {
    stream.write_all(b"V").await?;
    let mut version = [0; 4];
    stream.read_exact(&mut version).await?;
    if &version != b"MTH1" {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

pub async fn inspect() -> io::Result<()> {
    timeout(BUDGET, async { check_version(&mut connect().await?).await }).await?
}

fn receive(stream: &UnixStream) -> io::Result<OwnedFd> {
    let mut tag = 0u8;
    let mut iov = libc::iovec {
        iov_base: std::ptr::from_mut(&mut tag).cast(),
        iov_len: 1,
    };
    let mut ancillary = [0usize; 16];
    // SAFETY: zero is an empty msghdr; its data and aligned control buffers
    // are installed below and remain live until ancillary traversal ends.
    let mut msg: libc::msghdr = unsafe { mem::zeroed() };
    msg.msg_iov = &mut iov;
    msg.msg_iovlen = 1;
    msg.msg_control = ancillary.as_mut_ptr().cast();
    msg.msg_controllen = mem::size_of_val(&ancillary) as _;
    // SAFETY: all writable ranges are bounded by their stack allocations.
    let count = unsafe { libc::recvmsg(stream.as_raw_fd(), &mut msg, 0) };
    if count < 0 {
        return Err(io::Error::last_os_error());
    }
    let mut received = Vec::new();
    // SAFETY: recvmsg constructed each header in the aligned ancillary buffer.
    // SCM_RIGHTS transfers owned descriptors, including extras on invalid replies.
    unsafe {
        let mut header = libc::CMSG_FIRSTHDR(&msg);
        while !header.is_null() {
            if (*header).cmsg_level == libc::SOL_SOCKET && (*header).cmsg_type == libc::SCM_RIGHTS {
                let bytes = (*header).cmsg_len.saturating_sub(libc::CMSG_LEN(0)) as usize;
                for i in 0..bytes / mem::size_of::<i32>() {
                    let raw = libc::CMSG_DATA(header)
                        .cast::<i32>()
                        .add(i)
                        .read_unaligned();
                    received.push(OwnedFd::from_raw_fd(raw));
                }
            }
            header = libc::CMSG_NXTHDR(&msg, header);
        }
    }
    if count != 1 || tag != b'+' || msg.msg_flags & libc::MSG_CTRUNC != 0 || received.len() != 1 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let fd = received.pop().expect("one transferred descriptor");
    // SAFETY: this dedicated worker holds the sole new descriptor and does not
    // spawn until FD_CLOEXEC has been set.
    if unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) } == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(fd)
}

pub struct Lease {
    channel: Option<UnixStream>,
    generation: [u8; 16],
}

impl Lease {
    pub async fn acquire() -> Result<(Self, OwnedFd), Fault> {
        timeout(BUDGET, async {
            let mut channel = connect().await?;
            channel.write_all(b"FMTH1").await?;
            let fd = channel
                .async_io(Interest::READABLE, || receive(&channel))
                .await?;
            let mut generation = [0; 16];
            channel.read_exact(&mut generation).await?;
            Ok::<_, io::Error>((
                Self {
                    channel: Some(channel),
                    generation,
                },
                fd,
            ))
        })
        .await
        .map_err(|_| Fault::DiscoveryTimeout)?
        .map_err(|_| Fault::Conflict)
    }

    pub fn monitor(&self) -> io::Result<UnixStream> {
        let channel = self.channel.as_ref().ok_or(io::ErrorKind::NotConnected)?;
        UnixStream::from_std(std::os::unix::net::UnixStream::from(
            channel.as_fd().try_clone_to_owned()?,
        ))
    }

    pub async fn release(&mut self) -> Result<(), Fault> {
        timeout(BUDGET, async {
            let (mut channel, opcode) = match self.channel.take() {
                Some(stream) => (stream, b'D'),
                None => (connect().await?, b'R'),
            };
            let mut request = [0; 17];
            request[0] = opcode;
            request[1..].copy_from_slice(&self.generation);
            channel.write_all(&request).await?;
            if channel.read_u8().await? != b'+' {
                return Err(io::ErrorKind::InvalidData.into());
            }
            Ok(())
        })
        .await
        .map_err(|_| Fault::Cleanup)?
        .map_err(|_: io::Error| Fault::Cleanup)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn incompatible_version_is_rejected_before_descriptor_request() {
        let (mut client, mut service) = UnixStream::pair().unwrap();
        let reply = async {
            assert_eq!(service.read_u8().await.unwrap(), b'V');
            service.write_all(b"MTH2").await.unwrap();
        };
        let (result, ()) = tokio::join!(check_version(&mut client), reply);
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidData);
    }
}
