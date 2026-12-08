use crate::{
    endpoint::Endpoint,
    ipc::{self, Error, FRAME_TIME, Request, Result, Status},
};
use std::time::Duration;
use tokio::{
    io::AsyncReadExt,
    net::UnixStream,
    time::{sleep, timeout},
};

async fn connect(
    endpoint: &Endpoint,
    start: bool,
    launch: impl FnOnce() -> Result<()>,
    budget: Duration,
) -> Result<UnixStream> {
    let mut timeout_error = Error::Timeout;
    timeout(
        budget,
        connect_inner(endpoint, start, launch, &mut timeout_error),
    )
    .await
    .map_err(|_| timeout_error)?
}

async fn connect_inner(
    endpoint: &Endpoint,
    start: bool,
    launch: impl FnOnce() -> Result<()>,
    timeout_error: &mut Error,
) -> Result<UnixStream> {
    match endpoint.connect().await {
        Ok(Some(stream)) => return Ok(stream),
        Ok(None) if start => {
            endpoint.prepare()?;
            launch()?;
        }
        // bind and listen are separate syscalls. Allow an existing socket
        // one short handoff interval, without ever replacing it.
        Err(Error::EndpointOccupied) if start => {
            *timeout_error = Error::EndpointOccupied;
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
            Ok(None) => *timeout_error = Error::Timeout,
            Err(Error::EndpointOccupied) => *timeout_error = Error::EndpointOccupied,
            Err(error) => return Err(error),
        }
    }
}

/// Inspect a running daemon without bootstrapping it. Only an absent endpoint
/// means there is no session to inspect. A lost reply remains an error.
pub async fn existing_status() -> Result<Option<Status>> {
    let endpoint = Endpoint::discover()?;
    let Some(mut stream) = timeout(FRAME_TIME, endpoint.connect())
        .await
        .map_err(|_| Error::Timeout)??
    else {
        return Ok(None);
    };
    exchange(&mut stream, &Request::Status).await.map(Some)
}

/// Contact the verified endpoint. Only connection and verification requests can start the daemon.
/// Report a lost mutation reply without replaying the operation.
pub async fn execute(request: Request, launch: fn() -> Result<()>) -> Result<Status> {
    let endpoint = Endpoint::discover()?;
    let mut stream = connect(
        &endpoint,
        matches!(
            request,
            Request::TunnelUp(_) | Request::Up(_) | Request::Activate(_) | Request::Verify(_)
        ),
        launch,
        Duration::from_secs(5),
    )
    .await?;
    if matches!(request, Request::TunnelUp(_)) {
        exchange(&mut stream, &Request::TunnelHello).await?;
    }
    if matches!(request, Request::Activate(_) | Request::Verify(_)) {
        exchange(&mut stream, &Request::Hello).await?;
    }
    exchange(&mut stream, &request).await
}

async fn exchange(stream: &mut UnixStream, request: &Request) -> Result<Status> {
    let version = if matches!(
        request,
        Request::Check(_) | Request::ProfileCheck { .. } | Request::Observe
    ) {
        3
    } else {
        1
    };
    let lost = match request {
        Request::TunnelHello | Request::Hello | Request::Status | Request::Observe => {
            Error::Unavailable
        }
        Request::TunnelUp(_) | Request::Activate(_) | Request::Up(_) => Error::StartOutcomeUnknown,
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
    let first = timeout(request.reply_time(), stream.read_u8())
        .await
        .map_err(|_| lost)?
        .map_err(|_| lost)?;
    let prefix = [first];
    let mut frame = prefix.as_slice().chain(stream);
    timeout(FRAME_TIME, ipc::read_reply(&mut frame, version))
        .await
        .map_err(|_| lost)?
        .map_err(|e| if e == Error::Unavailable { lost } else { e })
}

#[cfg(test)]
mod tests {
    use super::*;
    use moth_core::lifecycle::{Input, ProfileRef};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn bootstrap_deadline_preserves_a_verified_refusal() {
        use std::{
            fs::{self, Permissions},
            os::unix::{fs::PermissionsExt, net::UnixListener},
        };

        let root = tempfile::tempdir().unwrap();
        let runtime = root.path().join("run");
        let endpoint = Endpoint::at(runtime.clone()).unwrap();
        let socket = runtime.join("control.sock");
        let launch = || {
            drop(UnixListener::bind(&socket).unwrap());
            fs::set_permissions(&socket, Permissions::from_mode(0o600)).unwrap();
            Ok(())
        };
        let budget = Duration::from_millis(100);
        assert_eq!(
            connect(&endpoint, true, launch, budget).await.unwrap_err(),
            Error::EndpointOccupied
        );
        assert!(socket.exists());
        fs::remove_file(&socket).unwrap();
        assert_eq!(
            connect(&endpoint, true, || Ok(()), budget)
                .await
                .unwrap_err(),
            Error::Timeout
        );
    }
    #[tokio::test]
    async fn lost_reply_does_not_replay_the_submitted_request() {
        let mut input = Input::new(vec![0, 255], "/".into());
        input.profile = Some(ProfileRef {
            id: uuid::Uuid::from_u128(1),
            revision: 7,
        });
        let origin = moth_core::observations::origin("https://localhost:8443").unwrap();
        for (request, error) in [
            (Request::Switch(input), Error::OutcomeUnknown),
            (Request::Check(origin), Error::OutcomeUnknown),
            (Request::Observe, Error::Unavailable),
            (Request::Status, Error::Unavailable),
        ] {
            let (mut client, mut peer) = UnixStream::pair().unwrap();
            let submit = async {
                let result = exchange(&mut client, &request).await;
                drop(client);
                result
            };
            let lose_reply = async {
                let actual = ipc::read_request(&mut peer).await.unwrap();
                match (&request, actual) {
                    (Request::Switch(expected), Request::Switch(actual)) => {
                        assert!(actual == *expected);
                    }
                    (Request::Check(expected), Request::Check(actual)) => {
                        assert_eq!(actual, *expected);
                    }
                    (Request::Observe, Request::Observe) | (Request::Status, Request::Status) => (),
                    _ => panic!("wrong command submitted"),
                }
                // Close the reply half while keeping the request half open to detect replay.
                peer.shutdown().await.unwrap();
                let mut extra = [0];
                assert_eq!(peer.read(&mut extra).await.unwrap(), 0);
            };
            let (reply, ()) = tokio::join!(submit, lose_reply);
            assert_eq!(reply.unwrap_err(), error);
        }
    }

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
    use moth_core::lifecycle::{Input, ProfileRef};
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
            Request::Check(moth_core::observations::origin("https://localhost").unwrap()),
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
