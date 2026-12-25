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

/// The version handshake alone cannot establish system-wide inactivity.
pub async fn confirm_idle() -> io::Result<()> {
    timeout(BUDGET, async {
        acknowledged(&mut connect().await?, b"I", b'+').await
    })
    .await?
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

/// Monitor the lease on a single reader so a commit acknowledgement cannot
/// race the uninstall notification. The worker holds the release channel.
pub struct Monitor {
    channel: UnixStream,
    generation: [u8; 16],
}

impl Monitor {
    pub async fn lost(&mut self) {
        let _ = self.channel.read_u8().await;
    }

    pub async fn commit(
        &mut self,
        resolver: std::net::IpAddr,
        server: std::net::IpAddr,
    ) -> Result<(), Fault> {
        let mut frame = Vec::with_capacity(51);
        frame.push(b'C');
        frame.extend(self.generation);
        for address in [resolver, server] {
            match address {
                std::net::IpAddr::V4(ip) => {
                    frame.push(4);
                    frame.extend(ip.octets());
                }
                std::net::IpAddr::V6(ip) => {
                    frame.push(6);
                    frame.extend(ip.octets());
                }
            }
        }
        timeout(Duration::from_secs(5), async {
            self.channel.write_all(&frame).await?;
            match self.channel.read_u8().await? {
                b'+' => Ok(()),
                _ => Err(io::ErrorKind::ConnectionAborted.into()),
            }
        })
        .await
        .map_err(|_| Fault::TunnelNetworkCommit)?
        .map_err(|_: io::Error| Fault::TunnelNetworkCommit)
    }
}

async fn acknowledged(channel: &mut UnixStream, frame: &[u8], expected: u8) -> io::Result<()> {
    channel.write_all(frame).await?;
    if channel.read_u8().await? == expected {
        Ok(())
    } else {
        Err(io::ErrorKind::InvalidData.into())
    }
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

    pub fn monitor(&self) -> io::Result<Monitor> {
        let channel = self.channel.as_ref().ok_or(io::ErrorKind::NotConnected)?;
        Ok(Monitor {
            channel: UnixStream::from_std(std::os::unix::net::UnixStream::from(
                channel.as_fd().try_clone_to_owned()?,
            ))?,
            generation: self.generation,
        })
    }

    pub async fn release(&mut self) -> Result<(), Fault> {
        self.release_with(connect).await
    }

    async fn release_with<F: Future<Output = io::Result<UnixStream>>>(
        &mut self,
        reconnect: impl Fn() -> F,
    ) -> Result<(), Fault> {
        let mut frame = [0; 17];
        frame[1..].copy_from_slice(&self.generation);
        if let Some(mut channel) = self.channel.take() {
            // A late commit reply can still be queued on this connection.
            frame[0] = b'd';
            if matches!(
                timeout(BUDGET, acknowledged(&mut channel, &frame, b'd')).await,
                Ok(Ok(()))
            ) {
                return Ok(());
            }
            let _ = channel.shutdown().await;
        }
        frame[0] = b'R';
        timeout(BUDGET, async {
            loop {
                if let Ok(mut channel) = reconnect().await
                    && acknowledged(&mut channel, &frame, b'+').await.is_ok()
                {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .map_err(|_| Fault::Cleanup)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn version_only_helper_cannot_confirm_idle() {
        let (mut client, mut helper) = UnixStream::pair().unwrap();
        helper.write_all(b"MTH1").await.unwrap();
        assert!(acknowledged(&mut client, b"I", b'+').await.is_err());
    }
    #[tokio::test]
    async fn failed_commit_can_reconcile_without_reporting_false_cleanup_failure() {
        let (client, helper) = UnixStream::pair().unwrap();
        drop(helper);
        let mut lease = Lease {
            channel: Some(client),
            generation: [9; 16],
        };
        let result = lease
            .release_with(|| async {
                let (client, mut successor) = UnixStream::pair()?;
                tokio::spawn(async move {
                    let mut request = [0; 17];
                    successor.read_exact(&mut request).await.unwrap();
                    assert_eq!(request[0], b'R');
                    assert_eq!(request[1..], [9; 16]);
                    successor.write_all(b"+").await.unwrap();
                });
                Ok(client)
            })
            .await;
        assert_eq!(result, Ok(()));
    }

    #[tokio::test]
    async fn pending_commit_reply_cannot_acknowledge_release() {
        let (client, mut helper) = UnixStream::pair().unwrap();
        let mut lease = Lease {
            channel: Some(client),
            generation: [5; 16],
        };
        helper.write_all(b"+").await.unwrap();
        let reconciled = std::cell::Cell::new(false);
        lease
            .release_with(|| {
                reconciled.set(true);
                async {
                    let (client, mut peer) = UnixStream::pair()?;
                    tokio::spawn(async move {
                        let mut request = [0; 17];
                        peer.read_exact(&mut request).await.unwrap();
                        assert_eq!(request[0], b'R');
                        assert_eq!(request[1..], [5; 16]);
                        peer.write_all(b"+").await.unwrap();
                    });
                    Ok(client)
                }
            })
            .await
            .unwrap();
        assert!(reconciled.get());
    }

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
