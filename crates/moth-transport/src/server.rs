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
/// Authenticate and read a complete frame within its deadline before dispatch.
/// Disconnect drops the reply waiter. The host owns any operation it has admitted.
pub async fn serve_request(
    mut stream: UnixStream,
    dispatch: impl AsyncFnOnce(Request) -> ipc::Result<Status>,
) {
    if verify_peer(&stream).is_err() {
        return;
    }
    let request = match timeout(FRAME_TIME, ipc::read_request(&mut stream)).await {
        Ok(Ok(request)) => request,
        Ok(Err(error)) => {
            let _ = timeout(FRAME_TIME, ipc::write_reply(&mut stream, Err(error))).await;
            return;
        }
        Err(_) => return,
    };
    let tunnel = matches!(request, Request::TunnelHello);
    let request = if tunnel || matches!(request, Request::Hello) {
        let ack = Status::from(moth_core::lifecycle::Snapshot::default());
        if !matches!(
            timeout(FRAME_TIME, ipc::write_reply(&mut stream, Ok(ack))).await,
            Ok(Ok(()))
        ) {
            return;
        }
        match timeout(FRAME_TIME, ipc::read_request(&mut stream)).await {
            Ok(Ok(next @ (Request::Activate(_) | Request::Verify(_)))) if !tunnel => next,
            Ok(Ok(next @ Request::TunnelUp(_))) if tunnel => next,
            _ => return,
        }
    } else if matches!(request, Request::TunnelUp(_)) {
        return;
    } else {
        request
    };
    let deadline = request.reply_time();
    let response = dispatch(request);
    let mut extra = [0u8; 1];
    let result = tokio::select! {
        biased;
        result = timeout(deadline, response) => result.unwrap_or(Err(Error::Timeout)),
        _ = stream.read(&mut extra) => return,
    };
    let _ = timeout(FRAME_TIME, ipc::write_reply(&mut stream, result)).await;
}
