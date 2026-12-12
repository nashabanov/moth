pub use crate::endpoint::Bound;
use crate::{
    endpoint::{Endpoint, verify_peer},
    ipc::{self, Error, FRAME_TIME, Request, Status},
};
use tokio::{io::AsyncReadExt, net::UnixStream, time::timeout};
pub const DRAIN_TIME: std::time::Duration = FRAME_TIME;
pub fn bind() -> ipc::Result<Option<Bound>> {
    Endpoint::discover()?.bind()
}
/// Only a negotiated shutdown can transfer a verified stream to the listener.
pub struct ShutdownReply(UnixStream);

impl ShutdownReply {
    pub async fn complete(mut self, result: ipc::Result<()>) {
        let reply = result.map(|()| Status::from(moth_core::lifecycle::Snapshot::default()));
        let _ = timeout(FRAME_TIME, ipc::write_reply(&mut self.0, reply)).await;
    }
}

/// Authenticate and read a complete frame within its deadline before dispatch.
/// Disconnect drops the reply waiter. The host owns any operation it has admitted.
pub async fn serve_request(
    mut stream: UnixStream,
    dispatch: impl AsyncFnOnce(Request) -> ipc::Result<Status>,
) -> Option<ShutdownReply> {
    if verify_peer(&stream).is_err() {
        return None;
    }
    let request = match timeout(FRAME_TIME, ipc::read_request(&mut stream)).await {
        Ok(Ok(request)) => request,
        Ok(Err(error)) => {
            let _ = timeout(FRAME_TIME, ipc::write_reply(&mut stream, Err(error))).await;
            return None;
        }
        Err(_) => return None,
    };
    let request = if matches!(
        request,
        Request::DaemonHello | Request::TunnelHello | Request::Hello
    ) {
        let ack = Status::from(moth_core::lifecycle::Snapshot::default());
        if !matches!(
            timeout(FRAME_TIME, ipc::write_reply(&mut stream, Ok(ack))).await,
            Ok(Ok(()))
        ) {
            return None;
        }
        let next = timeout(FRAME_TIME, ipc::read_request(&mut stream))
            .await
            .ok()?
            .ok()?;
        match (request, next) {
            (Request::DaemonHello, Request::Shutdown) => return Some(ShutdownReply(stream)),
            (Request::DaemonHello, Request::DaemonReady) => Request::DaemonReady,
            (Request::Hello, next @ (Request::Activate(_) | Request::Verify(_)))
            | (Request::TunnelHello, next @ Request::TunnelUp(_)) => next,
            _ => return None,
        }
    } else if matches!(
        request,
        Request::TunnelUp(_) | Request::Shutdown | Request::DaemonReady
    ) {
        return None;
    } else {
        request
    };
    let deadline = request.reply_time();
    let response = dispatch(request);
    let mut extra = [0u8; 1];
    let result = tokio::select! {
        biased;
        result = timeout(deadline, response) => result.unwrap_or(Err(Error::Timeout)),
        _ = stream.read(&mut extra) => return None,
    };
    let _ = timeout(FRAME_TIME, ipc::write_reply(&mut stream, result)).await;
    None
}
