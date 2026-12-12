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

const START_TIME: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Connect {
    Existing,
    Activate,
    StartDaemon,
}

async fn connect(
    endpoint: &Endpoint,
    mode: Connect,
    launch: impl FnOnce() -> Result<()>,
    budget: Duration,
) -> Result<UnixStream> {
    let mut timeout_error = Error::Timeout;
    timeout(
        budget,
        connect_inner(endpoint, mode, launch, &mut timeout_error),
    )
    .await
    .map_err(|_| timeout_error)?
}

async fn connect_inner(
    endpoint: &Endpoint,
    mode: Connect,
    launch: impl FnOnce() -> Result<()>,
    timeout_error: &mut Error,
) -> Result<UnixStream> {
    let attempt = || async {
        if mode == Connect::StartDaemon {
            endpoint.connect_control().await
        } else {
            endpoint.connect().await
        }
    };
    match attempt().await {
        Ok(Some(stream)) => return Ok(stream),
        Ok(None) if mode != Connect::Existing => {
            endpoint.prepare()?;
            launch()?;
        }
        // bind and listen are separate syscalls. Allow an existing socket
        // one short handoff interval, without ever replacing it.
        Err(Error::EndpointOccupied) if mode != Connect::Existing => {
            *timeout_error = Error::EndpointOccupied;
            sleep(Duration::from_millis(25)).await;
            return attempt().await?.ok_or(Error::Unavailable);
        }
        Ok(None) => return Err(Error::Unavailable),
        Err(error) => return Err(error),
    }
    loop {
        sleep(Duration::from_millis(25)).await;
        match attempt().await {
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
    inspect(Request::Status).await
}
pub async fn existing_menu() -> Result<Option<Status>> {
    inspect(Request::Menu).await
}
async fn inspect(request: Request) -> Result<Option<Status>> {
    let endpoint = Endpoint::discover()?;
    let Some(mut stream) = timeout(FRAME_TIME, endpoint.connect())
        .await
        .map_err(|_| Error::Timeout)??
    else {
        return Ok(None);
    };
    exchange(&mut stream, &request).await.map(Some)
}

/// A missing socket can also mean the current owner is still starting.
async fn shutdown_target(endpoint: &Endpoint) -> Result<Option<UnixStream>> {
    loop {
        if let Some(stream) = endpoint.connect_control().await? {
            return Ok(Some(stream));
        }
        if endpoint.stopped()? {
            return Ok(None);
        }
        sleep(Duration::from_millis(25)).await;
    }
}

/// Contact the verified endpoint. Only explicit startup, activation and verification can bootstrap.
/// Report a lost mutation reply without replaying the operation.
pub async fn execute(request: Request, launch: fn() -> Result<()>) -> Result<Status> {
    let endpoint = Endpoint::discover()?;
    if matches!(request, Request::Shutdown) {
        let target = timeout(START_TIME, shutdown_target(&endpoint))
            .await
            .map_err(|_| Error::Busy)??;
        let Some(mut stream) = target else {
            return Ok(moth_core::lifecycle::Snapshot::default().into());
        };
        // Never reconnect after negotiation. A successor must not receive this shutdown.
        exchange(&mut stream, &Request::DaemonHello).await?;
        return exchange(&mut stream, &request).await;
    }
    if matches!(request, Request::DaemonReady) {
        return timeout(START_TIME, async {
            let mut stream = connect(&endpoint, Connect::StartDaemon, launch, START_TIME).await?;
            exchange(&mut stream, &Request::DaemonHello).await?;
            exchange(&mut stream, &request).await
        })
        .await
        .map_err(|_| Error::Busy)?;
    }
    let mode = match request {
        Request::TunnelUp(_) | Request::Up(_) | Request::Activate(_) | Request::Verify(_) => {
            Connect::Activate
        }
        _ => Connect::Existing,
    };
    let mut stream = connect(&endpoint, mode, launch, START_TIME).await?;
    if matches!(request, Request::TunnelUp(_)) {
        exchange(&mut stream, &Request::TunnelHello).await?;
    }
    if matches!(request, Request::Activate(_) | Request::Verify(_)) {
        exchange(&mut stream, &Request::Hello).await?;
    }
    exchange(&mut stream, &request).await
}

async fn exchange(stream: &mut UnixStream, request: &Request) -> Result<Status> {
    let version = if matches!(request, Request::Menu) {
        8
    } else if matches!(
        request,
        Request::Check(_) | Request::ProfileCheck { .. } | Request::Observe
    ) {
        3
    } else {
        1
    };
    let lost = match request {
        Request::DaemonHello
        | Request::DaemonReady
        | Request::TunnelHello
        | Request::Hello
        | Request::Menu
        | Request::Status
        | Request::Observe => Error::Unavailable,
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
            connect(&endpoint, Connect::Activate, launch, budget)
                .await
                .unwrap_err(),
            Error::EndpointOccupied
        );
        assert!(socket.exists());
        fs::remove_file(&socket).unwrap();
        assert_eq!(
            connect(&endpoint, Connect::Activate, || Ok(()), budget)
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
            (Request::Shutdown, Error::OutcomeUnknown),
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
                    (Request::Shutdown, Request::Shutdown)
                    | (Request::Observe, Request::Observe)
                    | (Request::Status, Request::Status) => (),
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
