use crate::{
    endpoint::Endpoint,
    ipc::{self, Error, FRAME_TIME, Request, Result, Status},
};
use std::{
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    time::Duration,
};
use tokio::{
    net::UnixStream,
    time::{sleep, timeout},
};

fn bootstrap() -> Result<()> {
    let mut command = Command::new(std::env::current_exe().map_err(|_| Error::Unavailable)?);
    command
        .arg("__daemon")
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Detach before exec so terminal signals cannot reach an accepted daemon.
    // SAFETY: the post-fork hook only calls async-signal-safe setsid and umask.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 {
                return Err(std::io::Error::last_os_error());
            }
            libc::umask(0o177);
            Ok(())
        });
    }
    let mut child = tokio::process::Command::from(command)
        .spawn()
        .map_err(|_| Error::Unavailable)?;
    // Reap a losing bootstrap while this client lives. On client exit the OS
    // adopts the independent daemon. Dropping this handle must never kill it.
    tokio::spawn(async move {
        let _ = child.wait().await;
    });
    Ok(())
}

async fn connect(endpoint: &Endpoint, start: bool) -> Result<UnixStream> {
    match endpoint.connect().await {
        Ok(Some(stream)) => return Ok(stream),
        Ok(None) if start => {
            endpoint.prepare()?;
            bootstrap()?;
        }
        // bind and listen are separate syscalls. Allow an existing socket
        // one short handoff interval, without ever replacing it.
        Err(Error::EndpointOccupied) if start => {
            sleep(Duration::from_millis(25)).await;
            return endpoint.connect().await?.ok_or(Error::Unavailable);
        }
        Ok(None) => return Err(Error::Unavailable),
        Err(error) => return Err(error),
    }
    loop {
        sleep(Duration::from_millis(25)).await;
        match endpoint.connect().await {
            Ok(Some(stream)) => return Ok(stream),
            Ok(None) | Err(Error::EndpointOccupied) => continue,
            Err(error) => return Err(error),
        }
    }
}

pub async fn execute(request: Request) -> Result<Status> {
    let endpoint = Endpoint::discover()?;
    let mut stream = timeout(
        Duration::from_secs(5),
        connect(&endpoint, matches!(request, Request::Up(_))),
    )
    .await
    .map_err(|_| Error::Timeout)??;
    exchange(&mut stream, &request).await
}

async fn exchange(stream: &mut UnixStream, request: &Request) -> Result<Status> {
    let version = if matches!(request, Request::Check(_) | Request::Observe) {
        3
    } else {
        1
    };
    let lost = match request {
        Request::Status | Request::Observe => Error::Unavailable,
        _ => Error::OutcomeUnknown,
    };
    if !matches!(
        timeout(FRAME_TIME, ipc::write_request(stream, request)).await,
        Ok(Ok(()))
    ) {
        // A legacy peer can reject the header and close while the payload is in flight.
        return match timeout(FRAME_TIME, ipc::read_reply(stream, version)).await {
            Ok(Err(Error::InvalidFrame)) => Err(Error::InvalidFrame),
            _ => Err(lost),
        };
    }
    timeout(request.reply_time(), stream.readable())
        .await
        .map_err(|_| lost)?
        .map_err(|_| lost)?;
    timeout(FRAME_TIME, ipc::read_reply(stream, version))
        .await
        .map_err(|_| lost)?
        .map_err(|e| if e == Error::Unavailable { lost } else { e })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncWriteExt;
    #[tokio::test]
    async fn incompatible_reply_reports_protocol_error() {
        let (mut client, mut server) = UnixStream::pair().unwrap();
        let peer = async {
            assert!(matches!(
                ipc::read_request(&mut server).await,
                Ok(Request::Status)
            ));
            let bytes = br#"{"version":2,"result":{"Err":"invalid_frame"}}"#;
            server.write_u32(bytes.len() as u32).await.unwrap();
            server.write_all(bytes).await.unwrap();
        };
        let (result, ()) = tokio::join!(exchange(&mut client, &Request::Status), peer);
        assert_eq!(result.unwrap_err(), Error::InvalidFrame);
    }
}

#[cfg(test)]
mod compatibility_tests {
    use super::*;
    use crate::lifecycle::{Input, ProfileRef};
    use tokio::io::AsyncReadExt;
    #[tokio::test]
    async fn legacy_daemon_rejects_profile_request_without_accepting_its_body() {
        let (mut client, mut daemon) = UnixStream::pair().unwrap();
        let mut input = Input::new(vec![b' '; 1024 * 1024], "/".into());
        input.profile = Some(ProfileRef {
            id: uuid::Uuid::new_v4(),
            revision: 1,
        });
        let peer = async {
            let n = daemon.read_u32().await.unwrap();
            let mut header = vec![0; n as usize];
            daemon.read_exact(&mut header).await.unwrap();
            assert_eq!(
                serde_json::from_slice::<serde_json::Value>(&header).unwrap()["version"],
                2
            );
            ipc::write_reply(&mut daemon, Err(Error::InvalidFrame))
                .await
                .unwrap();
            drop(daemon);
        };
        let request = Request::Up(input);
        let (reply, ()) = tokio::join!(exchange(&mut client, &request), peer);
        assert_eq!(reply.unwrap_err(), Error::InvalidFrame);
    }
}

#[cfg(test)]
mod observation_tests {
    use super::*;
    use tokio::io::AsyncReadExt;
    #[tokio::test]
    async fn legacy_peer_rejects_observation_commands_without_replay() {
        for req in [
            Request::Observe,
            Request::Check(crate::observations::origin("https://localhost").unwrap()),
        ] {
            let (mut client, mut daemon) = UnixStream::pair().unwrap();
            let peer = async {
                let size = daemon.read_u32().await.unwrap();
                let mut bytes = vec![0; size as usize];
                daemon.read_exact(&mut bytes).await.unwrap();
                assert_eq!(
                    serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()["version"],
                    3
                );
                ipc::write_reply(&mut daemon, Err(Error::InvalidFrame))
                    .await
                    .unwrap();
            };
            let (result, ()) = tokio::join!(exchange(&mut client, &req), peer);
            assert_eq!(result.unwrap_err(), Error::InvalidFrame);
        }
    }
}
