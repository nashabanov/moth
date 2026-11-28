use moth_core::lifecycle::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeSet,
    ffi::OsString,
    fmt,
    os::unix::ffi::{OsStrExt, OsStringExt},
    path::PathBuf,
    time::Duration,
};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub(crate) const FRAME_TIME: Duration = Duration::from_secs(2);
const HEADER_LIMIT: usize = 64 * 1024;
const VERSION: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Error {
    Unavailable,
    UnsafeEndpoint,
    EndpointOccupied,
    InvalidFrame,
    Timeout,
    OutcomeUnknown,
    Busy,
    InvalidOrigin,
    Lifecycle(Fault),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unavailable => "Daemon unavailable. Start a session with moth up.",
            Self::UnsafeEndpoint => {
                "Cannot verify the daemon endpoint. Inspect its type, owner and permissions."
            }
            Self::EndpointOccupied => "Existing daemon socket is unreachable. Inspect the runtime directory before retrying.",
            Self::InvalidFrame => "Invalid or incompatible daemon protocol.",
            Self::Timeout => "Daemon request timed out.",
            Self::OutcomeUnknown => {
                "Reply unavailable after submission. Check moth status before retrying."
            }
            Self::InvalidOrigin=>"Specify an HTTPS origin with only a host and optional port.",
            Self::Busy => "Daemon is shutting down or busy. Retry after checking status.",
            Self::Lifecycle(fault) => return write!(f, "{fault:?}. {}", fault.guidance()),
        })
    }
}
impl std::error::Error for Error {}

impl From<moth_core::observations::InvalidOrigin> for Error {
    fn from(_: moth_core::observations::InvalidOrigin) -> Self {
        Self::InvalidOrigin
    }
}
pub type Result<T> = std::result::Result<T, Error>;

pub enum Request {
    Up(Input),
    Switch(Input),
    Observe,
    Check(url::Url),
    Status,
    Down,
}
impl Request {
    pub(crate) fn reply_time(&self) -> Duration {
        Duration::from_secs(match self {
            Self::Switch(_) => 65,
            Self::Up(_) => 45,
            Self::Down => 10,
            Self::Status | Self::Observe => 2,
            Self::Check(_) => 12,
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
enum Header {
    Observe {
        version: u8,
    },
    Check {
        version: u8,
        origin: String,
    },
    ProfileUp {
        version: u8,
        profile: ProfileRef,
        directory: Vec<u8>,
        length: usize,
    },
    Switch {
        version: u8,
        profile: ProfileRef,
        directory: Vec<u8>,
        length: usize,
    },
    Up {
        version: u8,
        directory: Vec<u8>,
        length: usize,
    },
    Status {
        version: u8,
    },
    Down {
        version: u8,
    },
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Status {
    pub version: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observations: Option<moth_core::observations::Observations>,
    #[serde(default)]
    pub profile: Option<ProfileRef>,
    pub generation: Generation,
    pub phase: Phase,
    pub process: Process,
    pub ready_at_unix_ms: Option<u64>,
    pub end_to_end: Reachability,
    pub failure: Option<Fault>,
    pub cleanup_failed: bool,
    pub outstanding: BTreeSet<Resource>,
}
impl From<Snapshot> for Status {
    fn from(mut s: Snapshot) -> Self {
        // Legacy clients only know the lifecycle resource kinds. A sampler is
        // covered by the live worker until shutdown needs to report its cleanup.
        if s.owned.remove(&Resource::Sampler) && s.phase != Phase::Connected {
            s.owned.insert(Resource::Helper);
        }
        Self {
            version: VERSION,
            observations: None,
            profile: s.profile,
            generation: s.generation,
            phase: s.phase,
            process: s.process,
            ready_at_unix_ms: s.ready_at.map(|v| v.as_millis() as u64),
            end_to_end: s.end_to_end,
            failure: s.failure,
            cleanup_failed: s.cleanup_failed,
            outstanding: s.owned,
        }
    }
}

impl Status {
    pub fn observed(snapshot: Snapshot) -> Self {
        let observations = snapshot.observations;
        let outstanding = snapshot.owned.clone();
        Self {
            version: 3,
            end_to_end: match observations.check.map(|c| c.outcome) {
                None => Reachability::Untested,
                Some(moth_core::observations::CheckOutcome::Reachable) => Reachability::Reachable,
                Some(_) => Reachability::CheckFailed,
            },
            outstanding,
            observations: Some(observations),
            ..snapshot.into()
        }
    }
}
async fn read_json<T: DeserializeOwned>(r: &mut (impl AsyncRead + Unpin)) -> Result<T> {
    let length = r.read_u32().await.map_err(|_| Error::Unavailable)? as usize;
    if length > HEADER_LIMIT {
        return Err(Error::InvalidFrame);
    }
    let mut bytes = vec![0; length];
    r.read_exact(&mut bytes)
        .await
        .map_err(|_| Error::Unavailable)?;
    serde_json::from_slice(&bytes).map_err(|_| Error::InvalidFrame)
}
async fn write_json<T: Serialize>(w: &mut (impl AsyncWrite + Unpin), value: &T) -> Result<()> {
    let bytes = serde_json::to_vec(value).map_err(|_| Error::InvalidFrame)?;
    if bytes.len() > HEADER_LIMIT {
        return Err(Error::InvalidFrame);
    }
    w.write_u32(bytes.len() as u32)
        .await
        .map_err(|_| Error::Unavailable)?;
    w.write_all(&bytes).await.map_err(|_| Error::Unavailable)
}
pub(crate) async fn read_request(r: &mut (impl AsyncRead + Unpin)) -> Result<Request> {
    let (directory, length, profile, switch) = match read_json(r).await? {
        Header::Check { version: 3, origin } => {
            return Ok(Request::Check(moth_core::observations::origin(&origin)?));
        }
        Header::Observe { version: 3 } => return Ok(Request::Observe),
        Header::Status { version: VERSION } => return Ok(Request::Status),
        Header::Down { version: VERSION } => return Ok(Request::Down),
        Header::Up {
            version: VERSION,
            directory,
            length,
        } => (directory, length, None, false),
        Header::ProfileUp {
            version: 2,
            directory,
            length,
            profile,
        } => (directory, length, Some(profile), false),
        Header::Switch {
            version: 2,
            directory,
            length,
            profile,
        } => (directory, length, Some(profile), true),
        _ => return Err(Error::InvalidFrame),
    };
    if length > moth_core::INPUT_LIMIT
        || directory.contains(&0)
        || profile.is_some_and(|p| p.revision == 0 || p.id.is_nil())
    {
        return Err(Error::InvalidFrame);
    }
    let path = PathBuf::from(OsString::from_vec(directory));
    if !path.is_absolute() {
        return Err(Error::InvalidFrame);
    }
    let mut bytes = vec![0; length];
    r.read_exact(&mut bytes)
        .await
        .map_err(|_| Error::InvalidFrame)?;
    let mut input = Input::new(bytes, path);
    input.profile = profile;
    Ok(if switch {
        Request::Switch(input)
    } else {
        Request::Up(input)
    })
}
pub(crate) async fn write_request(
    w: &mut (impl AsyncWrite + Unpin),
    request: &Request,
) -> Result<()> {
    let header = match request {
        Request::Observe => Header::Observe { version: 3 },
        Request::Check(origin) => Header::Check {
            version: 3,
            origin: origin.to_string(),
        },
        Request::Status => Header::Status { version: VERSION },
        Request::Down => Header::Down { version: VERSION },
        Request::Switch(input) => Header::Switch {
            version: 2,
            profile: input.profile.ok_or(Error::InvalidFrame)?,
            directory: input.directory.as_os_str().as_bytes().into(),
            length: input.bytes.len(),
        },
        Request::Up(input) if input.profile.is_some() => Header::ProfileUp {
            version: 2,
            profile: input.profile.unwrap(),
            directory: input.directory.as_os_str().as_bytes().into(),
            length: input.bytes.len(),
        },
        Request::Up(input) => Header::Up {
            version: VERSION,
            directory: input.directory.as_os_str().as_bytes().into(),
            length: input.bytes.len(),
        },
    };
    write_json(w, &header).await?;
    if let Request::Up(input) | Request::Switch(input) = request {
        w.write_all(&input.bytes)
            .await
            .map_err(|_| Error::Unavailable)?;
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct Reply {
    version: u8,
    result: Result<Status>,
}
pub(crate) async fn write_reply(
    w: &mut (impl AsyncWrite + Unpin),
    result: Result<Status>,
) -> Result<()> {
    write_json(
        w,
        &Reply {
            version: VERSION,
            result,
        },
    )
    .await
}
pub(crate) async fn read_reply(
    r: &mut (impl AsyncRead + Unpin),
    expected_version: u8,
) -> Result<Status> {
    let reply: Reply = read_json(r).await?;
    if reply.version != VERSION {
        return Err(Error::InvalidFrame);
    }
    let s = reply.result?;
    if s.version != expected_version || (s.version == 3) != s.observations.is_some() {
        return Err(Error::InvalidFrame);
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::Duration;

    #[tokio::test]
    async fn legacy_binary_request_and_error_reply_match_fixed_frames() {
        let header = br#"{"command":"up","version":1,"directory":[47],"length":2}"#;
        let request = [&(header.len() as u32).to_be_bytes()[..], header, &[0, 255]].concat();
        let response = br#"{"version":1,"result":{"Err":"invalid_frame"}}"#;
        let reply = [&(response.len() as u32).to_be_bytes()[..], response].concat();
        let mut encoded = Vec::new();
        let decoded = read_request(&mut request.as_slice()).await.unwrap();
        write_request(&mut encoded, &decoded).await.unwrap();
        assert_eq!(encoded, request);
        encoded.clear();
        write_reply(&mut encoded, Err(Error::InvalidFrame))
            .await
            .unwrap();
        assert_eq!(encoded, reply);
        assert_eq!(
            read_reply(&mut reply.as_slice(), 1).await.unwrap_err(),
            Error::InvalidFrame
        );
    }

    #[tokio::test]
    async fn fragmented_request_preserves_directory_bytes_and_payload() {
        let (mut a, mut b) = tokio::io::duplex(1);
        let req = Request::Up(Input::new(
            vec![0, 255, 10],
            std::ffi::OsString::from_vec(vec![47, 255]).into(),
        ));
        let (sent, got) = tokio::join!(write_request(&mut a, &req), read_request(&mut b));
        sent.unwrap();
        let (Request::Up(expected), Request::Up(actual)) = (req, got.unwrap()) else {
            panic!()
        };
        assert!(actual == expected);
    }

    #[tokio::test]
    async fn invalid_check_origin_retains_its_wire_error() {
        let mut bytes = Vec::new();
        write_json(
            &mut bytes,
            &json!({"version":3,"command":"check","origin":"http://localhost"}),
        )
        .await
        .unwrap();
        assert!(matches!(
            read_request(&mut bytes.as_slice()).await,
            Err(Error::InvalidOrigin)
        ));
    }

    #[tokio::test]
    async fn rejects_invalid_frames_before_dispatch() {
        for header in [
            json!({"version":2,"command":"status"}),
            json!({"version":1,"command":"other"}),
            json!({"version":1,"command":"up","directory":[47],"length":1048577}),
            json!({"version":1,"command":"up","directory":[47],"length":1}),
        ] {
            let mut frame = Vec::new();
            write_json(&mut frame, &header).await.unwrap();
            assert!(read_request(&mut &frame[..]).await.is_err());
        }
        assert!(
            read_request(&mut &65537u32.to_be_bytes()[..])
                .await
                .is_err()
        );
    }
    #[test]
    fn machine_status_is_stable() {
        let mut s = Snapshot::default();
        let initial = json!({"version":1,"profile":null,"generation":0,"phase":"disconnected","process":"absent","ready_at_unix_ms":null,"end_to_end":"untested","failure":null,"cleanup_failed":false,"outstanding":[]});
        assert_eq!(
            serde_json::to_value(Status::from(s.clone())).unwrap(),
            initial
        );
        s.phase = Phase::Connected;
        s.ready_at = Some(Duration::from_micros(19332));
        assert_eq!(
            serde_json::to_value(Status::from(s.clone())).unwrap()["ready_at_unix_ms"],
            19
        );
        s.phase = Phase::Failed;
        s.failure = Some(Fault::EndpointConflict);
        s.cleanup_failed = true;
        s.owned.insert(Resource::Child);
        let value = serde_json::to_value(Status::from(s)).unwrap();
        assert_eq!(value["phase"], "failed");
        assert_eq!(value["failure"], "endpoint_conflict");
        assert_eq!(value["outstanding"], json!(["child"]));
        assert_eq!(value["cleanup_failed"], true);
    }
}

#[cfg(test)]
mod observation_tests {
    use super::*;
    use moth_core::observations::{Check, CheckOutcome};
    #[test]
    fn new_snapshot_reports_evidence_and_preserves_legacy_projection() {
        let mut snapshot = Snapshot::default();
        snapshot.observations.check = Some(Check {
            outcome: CheckOutcome::Reachable,
            elapsed_ms: Some(12),
            observed_at_unix_ms: 42,
        });
        let legacy = serde_json::to_value(Status::from(snapshot.clone())).unwrap();
        assert!(legacy.get("observations").is_none());
        assert_eq!(legacy["end_to_end"], "untested");
        let rich = serde_json::to_value(Status::observed(snapshot)).unwrap();
        assert_eq!(rich["end_to_end"], "reachable");
    }
}
