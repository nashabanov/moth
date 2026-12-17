use moth_core::{
    lifecycle::*,
    observations::{InputSource, SessionIdentity},
};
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
    /// Local observation about an unanswered start. Never sent over the wire.
    #[serde(skip)]
    StartOutcomeUnknown,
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
            Self::EndpointOccupied => "Daemon control socket is unreachable. Proxy state is unknown. Inspect the runtime endpoint before retrying.",
            Self::InvalidFrame => "Invalid or incompatible daemon protocol. Check the daemon version and stop the old daemon before retrying.",
            Self::StartOutcomeUnknown => "No reply to the start request. Its outcome is unknown. Check moth status before retrying.",
            Self::Timeout => "Daemon request timed out.",
            Self::OutcomeUnknown => {
                "Reply unavailable after submission. Check moth status before retrying."
            }
            Self::InvalidOrigin=>"Specify an HTTPS origin with only a host and optional port.",
            Self::Busy => "Daemon is shutting down or busy. Retry after checking status.",
            Self::Lifecycle(fault) => fault.guidance(),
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
    DaemonHello,
    DaemonReady,
    Shutdown,
    Hello,
    TunnelHello,
    TunnelUp(Input),
    TunnelDown,
    Activate(Input),
    Verify(Input),
    VerificationResult {
        attempt: uuid::Uuid,
        cancel: bool,
    },
    Up(Input),
    Switch(Input),
    Observe,
    Check(url::Url),
    ProfileCheck {
        origin: url::Url,
        profile: ProfileRef,
        generation: Generation,
    },
    Menu,
    Status,
    Down,
}
impl Request {
    pub(crate) fn reply_time(&self) -> Duration {
        Duration::from_secs(match self {
            Self::TunnelUp(_) | Self::Activate(_) | Self::Switch(_) => 65,
            Self::Up(_) => 45,
            Self::Verify(_) => 5,
            Self::VerificationResult { .. } => 40,
            Self::Shutdown => 50,
            Self::DaemonHello | Self::DaemonReady => 2,
            Self::Down | Self::TunnelDown => 10,
            Self::TunnelHello | Self::Hello | Self::Menu | Self::Status | Self::Observe => 2,
            Self::Check(_) | Self::ProfileCheck { .. } => 12,
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
enum Header {
    DaemonReady {
        version: u8,
    },
    Shutdown {
        version: u8,
    },
    TunnelDown {
        version: u8,
    },
    Hello {
        version: u8,
    },
    VerificationResult {
        version: u8,
        attempt: uuid::Uuid,
        cancel: bool,
    },
    Activate {
        version: u8,
        #[serde(default)]
        verify: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tunnel_dns: Option<std::net::IpAddr>,
        name: String,
        profile: ProfileRef,
        source: Option<InputSource>,
        directory: Vec<u8>,
        length: usize,
    },
    Observe {
        version: u8,
    },
    Check {
        version: u8,
        origin: String,
    },
    ProfileCheck {
        version: u8,
        origin: String,
        profile: ProfileRef,
        generation: Generation,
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
    SessionInput {
        version: u8,
        source: InputSource,
        profile: Option<ProfileRef>,
        switch: bool,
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
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Verification {
    pub attempt: uuid::Uuid,
    pub profile: ProfileRef,
    pub name: String,
    pub elapsed_ms: u64,
    pub completed_at_ms: Option<u64>,
    pub outcome: Option<moth_core::observations::CheckOutcome>,
    pub failure: Option<Fault>,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct MenuData {
    pub instance: uuid::Uuid,
    pub measurements: Vec<Measurement>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Measurement {
    pub profile: ProfileRef,
    pub elapsed_ms: u64,
    pub completed_at_ms: u64,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Status {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menu: Option<MenuData>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tunnel: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub switching_to: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub history_unavailable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification: Option<Verification>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    pub version: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observations: Option<moth_core::observations::Observations>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<SessionIdentity>,
    #[serde(default)]
    pub profile: Option<ProfileRef>,
    pub generation: Generation,
    pub phase: Phase,
    pub process: Process,
    pub ready_at_unix_ms: Option<u64>,
    pub end_to_end: Reachability,
    #[serde(serialize_with = "serialize_status_failure")]
    pub failure: Option<Fault>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fault_detail: Option<FaultDetail>,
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
            tunnel: false,
            name: s.name,
            menu: None,
            verification: None,
            history_unavailable: false,
            switching_to: None,
            endpoint: s
                .endpoint
                .zip(s.observations.protocol)
                .map(|(address, protocol)| {
                    let scheme = match protocol {
                        moth_core::observations::Protocol::Socks5 => "socks5",
                        moth_core::observations::Protocol::Http => "http",
                    };
                    format!("{scheme}://{address}")
                }),
            observations: None,
            identity: (s.identity != SessionIdentity::default()).then_some(s.identity),
            profile: s.profile,
            generation: s.generation,
            phase: s.phase,
            process: s.process,
            ready_at_unix_ms: s.ready_at.map(|v| v.as_millis() as u64),
            end_to_end: s.end_to_end,
            failure: s.failure,
            fault_detail: s.failure.and_then(FaultDetail::from_fault),
            cleanup_failed: s.cleanup_failed,
            outstanding: s.owned,
        }
    }
}

impl Status {
    pub fn with_verification(mut self, info: Verification) -> Self {
        self.verification = Some(info);
        self
    }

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
    let mut name = None;
    let mut verifying = false;
    let mut tunnel = false;
    let mut resolver = None;
    let (directory, length, profile, switch, source) = match read_json(r).await? {
        Header::Hello { version: 7 } => return Ok(Request::DaemonHello),
        Header::DaemonReady { version: 7 } => return Ok(Request::DaemonReady),
        Header::Shutdown { version: 7 } => return Ok(Request::Shutdown),
        Header::Hello { version: 6 } => return Ok(Request::TunnelHello),
        Header::TunnelDown { version: 6 } => return Ok(Request::TunnelDown),
        Header::Hello { version: 5 } => return Ok(Request::Hello),
        Header::VerificationResult {
            version: 5,
            attempt,
            cancel,
        } if !attempt.is_nil() => return Ok(Request::VerificationResult { attempt, cancel }),
        Header::Activate {
            version: version @ (5 | 6),
            verify,
            tunnel_dns,
            name: label,
            profile,
            source,
            directory,
            length,
        } if valid_profile_name(&label)
            && (version == 5 || !verify)
            && (version == 6 || tunnel_dns.is_none()) =>
        {
            resolver = tunnel_dns;
            tunnel = version == 6;
            name = Some(label);
            verifying = verify;
            (directory, length, Some(profile), false, source)
        }
        Header::Check { version: 3, origin } => {
            return Ok(Request::Check(moth_core::observations::origin(&origin)?));
        }
        Header::ProfileCheck {
            version: 3,
            origin,
            profile,
            generation,
        } if !profile.id.is_nil() && profile.revision != 0 => {
            return Ok(Request::ProfileCheck {
                origin: moth_core::observations::origin(&origin)?,
                profile,
                generation,
            });
        }
        Header::Observe { version: 3 } => return Ok(Request::Observe),
        Header::Status { version: 8 } => return Ok(Request::Menu),
        Header::Status { version: VERSION } => return Ok(Request::Status),
        Header::Down { version: VERSION } => return Ok(Request::Down),
        Header::Up {
            version: VERSION,
            directory,
            length,
        } => (directory, length, None, false, None),
        Header::ProfileUp {
            version: 2,
            directory,
            length,
            profile,
        } => (directory, length, Some(profile), false, None),
        Header::Switch {
            version: 2,
            directory,
            length,
            profile,
        } => (directory, length, Some(profile), true, None),
        Header::SessionInput {
            version: 4,
            source,
            profile,
            switch,
            directory,
            length,
        } => (directory, length, profile, switch, Some(source)),
        _ => return Err(Error::InvalidFrame),
    };
    if length > moth_core::INPUT_LIMIT
        || directory.contains(&0)
        || (switch && profile.is_none())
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
    input.source = source;
    input.name = name;
    if let Some(address) = resolver {
        input.tunnel_dns = address;
    }
    Ok(if tunnel {
        Request::TunnelUp(input)
    } else if verifying {
        Request::Verify(input)
    } else if input.name.is_some() {
        Request::Activate(input)
    } else if switch {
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
        Request::DaemonHello => Header::Hello { version: 7 },
        Request::DaemonReady => Header::DaemonReady { version: 7 },
        Request::Shutdown => Header::Shutdown { version: 7 },
        Request::TunnelHello => Header::Hello { version: 6 },
        Request::TunnelDown => Header::TunnelDown { version: 6 },
        Request::Hello => Header::Hello { version: 5 },
        Request::VerificationResult { attempt, cancel } => Header::VerificationResult {
            version: 5,
            attempt: *attempt,
            cancel: *cancel,
        },
        Request::TunnelUp(input) | Request::Activate(input) | Request::Verify(input) => {
            Header::Activate {
                tunnel_dns: matches!(request, Request::TunnelUp(_)).then_some(input.tunnel_dns),
                verify: matches!(request, Request::Verify(_)),
                version: if matches!(request, Request::TunnelUp(_)) {
                    6
                } else {
                    5
                },
                name: input
                    .name
                    .clone()
                    .filter(|n| valid_profile_name(n))
                    .ok_or(Error::InvalidFrame)?,
                profile: input.profile.ok_or(Error::InvalidFrame)?,
                source: input.source,
                directory: input.directory.as_os_str().as_bytes().into(),
                length: input.bytes.len(),
            }
        }
        Request::Observe => Header::Observe { version: 3 },
        Request::Check(origin) => Header::Check {
            version: 3,
            origin: origin.to_string(),
        },
        Request::ProfileCheck {
            origin,
            profile,
            generation,
        } => Header::ProfileCheck {
            version: 3,
            origin: origin.to_string(),
            profile: *profile,
            generation: *generation,
        },
        Request::Menu => Header::Status { version: 8 },
        Request::Status => Header::Status { version: VERSION },
        Request::Down => Header::Down { version: VERSION },
        Request::Up(input) | Request::Switch(input)
            if let Some(source) = input.source
                && (input.profile.is_some() || source != InputSource::Json) =>
        {
            let switch = matches!(request, Request::Switch(_));
            if switch && input.profile.is_none() {
                return Err(Error::InvalidFrame);
            }
            Header::SessionInput {
                version: 4,
                source,
                profile: input.profile,
                switch,
                directory: input.directory.as_os_str().as_bytes().into(),
                length: input.bytes.len(),
            }
        }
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
    if let Request::Up(input)
    | Request::Switch(input)
    | Request::Activate(input)
    | Request::TunnelUp(input)
    | Request::Verify(input) = request
    {
        w.write_all(&input.bytes)
            .await
            .map_err(|_| Error::Unavailable)?;
    }
    Ok(())
}

// Keep legacy enum values in versioned payloads. Supported peers ignore
// optional reply fields and current clients can restore the typed diagnosis.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum FaultDetail {
    TunnelOuterPath,
    TunnelNetworkCommit,
    TunnelForwardingUnverified,
    TunnelHelperLost,
    TunnelAttachmentTimeout,
    ProxyPortOccupied,
    CheckInProgress,
    #[serde(other)]
    Unknown,
}

impl FaultDetail {
    fn from_fault(fault: Fault) -> Option<Self> {
        match fault {
            Fault::TunnelOuterPath => Some(Self::TunnelOuterPath),
            Fault::TunnelNetworkCommit => Some(Self::TunnelNetworkCommit),
            Fault::TunnelForwardingUnverified => Some(Self::TunnelForwardingUnverified),
            Fault::TunnelHelperLost => Some(Self::TunnelHelperLost),
            Fault::TunnelAttachmentTimeout => Some(Self::TunnelAttachmentTimeout),
            Fault::ProxyPortOccupied => Some(Self::ProxyPortOccupied),
            Fault::CheckInProgress => Some(Self::CheckInProgress),
            _ => None,
        }
    }

    fn restore(self, coarse: Fault) -> Fault {
        match (self, coarse) {
            (Self::TunnelOuterPath, Fault::ReadinessRejected) => Fault::TunnelOuterPath,
            (Self::TunnelNetworkCommit, Fault::ReadinessRejected) => Fault::TunnelNetworkCommit,
            (Self::TunnelForwardingUnverified, Fault::ReadinessRejected) => {
                Fault::TunnelForwardingUnverified
            }
            (Self::TunnelHelperLost, Fault::Exited) => Fault::TunnelHelperLost,
            (Self::TunnelAttachmentTimeout, Fault::ReadinessTimeout) => {
                Fault::TunnelAttachmentTimeout
            }
            (Self::ProxyPortOccupied, Fault::EndpointConflict) => Fault::ProxyPortOccupied,
            (Self::CheckInProgress, Fault::Conflict) => Fault::CheckInProgress,
            _ => coarse,
        }
    }
}

fn coarse_fault(fault: Fault) -> Fault {
    match fault {
        Fault::TunnelOuterPath | Fault::TunnelNetworkCommit | Fault::TunnelForwardingUnverified => {
            Fault::ReadinessRejected
        }
        Fault::TunnelHelperLost => Fault::Exited,
        Fault::TunnelAttachmentTimeout => Fault::ReadinessTimeout,
        Fault::ProxyPortOccupied => Fault::EndpointConflict,
        Fault::CheckInProgress => Fault::Conflict,
        _ => fault,
    }
}

fn serialize_status_failure<S>(
    failure: &Option<Fault>,
    serializer: S,
) -> std::result::Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    failure.map(coarse_fault).serialize(serializer)
}

#[derive(Serialize, Deserialize)]
struct Reply {
    version: u8,
    result: Result<Status>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fault_detail: Option<FaultDetail>,
}
pub(crate) async fn write_reply(
    w: &mut (impl AsyncWrite + Unpin),
    result: Result<Status>,
) -> Result<()> {
    let fault = match &result {
        Err(Error::Lifecycle(fault)) => Some(*fault),
        _ => None,
    };
    write_json(
        w,
        &Reply {
            version: VERSION,
            result: result.map_err(|err| match err {
                Error::Lifecycle(fault) => Error::Lifecycle(coarse_fault(fault)),
                _ => err,
            }),
            fault_detail: fault.and_then(FaultDetail::from_fault),
        },
    )
    .await
}
pub(crate) async fn read_reply(
    r: &mut (impl AsyncRead + Unpin),
    expected_version: u8,
) -> Result<Status> {
    let Reply {
        version,
        result,
        fault_detail,
    } = read_json(r).await?;
    if version != VERSION {
        return Err(Error::InvalidFrame);
    }
    let restore = |fault| fault_detail.map_or(fault, |detail| detail.restore(fault));
    let mut s = result.map_err(|err| match err {
        Error::Lifecycle(fault) => Error::Lifecycle(restore(fault)),
        _ => err,
    })?;
    if (s.version == 8) != s.menu.is_some()
        || s.menu.as_ref().is_some_and(|m| {
            m.instance.is_nil()
                || m.measurements.len() > 32
                || m.measurements
                    .iter()
                    .any(|v| v.profile.id.is_nil() || v.profile.revision == 0)
        })
        || s.version != expected_version
        || (s.version == 3) != s.observations.is_some()
    {
        return Err(Error::InvalidFrame);
    }
    if let Some(detail) = s.fault_detail {
        s.failure = s.failure.map(|fault| detail.restore(fault));
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::Duration;

    #[test]
    fn render_only_actionable_guidance_for_lifecycle_errors() {
        assert_eq!(
            Error::Lifecycle(Fault::ProxyPortOccupied).to_string(),
            Fault::ProxyPortOccupied.guidance()
        );
    }

    #[tokio::test]
    async fn named_activation_round_trips_profile_and_private_payload() {
        let mut input = Input::new(vec![0, 255], "/".into());
        input.name = Some("office".into());
        input.profile = Some(ProfileRef {
            id: uuid::Uuid::new_v4(),
            revision: 3,
        });
        let mut frame = Vec::new();
        write_request(&mut frame, &Request::Activate(input.clone()))
            .await
            .unwrap();
        let Request::Activate(actual) = read_request(&mut frame.as_slice()).await.unwrap() else {
            panic!("named activation expected")
        };
        assert!(actual == input);
    }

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

    fn assert_encoded_request(encoded: &[u8], expected_header: &[u8], expected_body: &[u8]) {
        let (length, encoded) = encoded.split_at(4);
        let length = u32::from_be_bytes(length.try_into().unwrap()) as usize;
        assert!(length <= HEADER_LIMIT);
        let (header, body) = encoded.split_at(length);
        let header: serde_json::Value = serde_json::from_slice(header).unwrap();
        let expected_header: serde_json::Value = serde_json::from_slice(expected_header).unwrap();
        assert_eq!(header, expected_header);
        assert_eq!(body, expected_body);
    }

    #[tokio::test]
    async fn profile_requests_match_fixed_v2_frames() {
        let profile = ProfileRef {
            id: uuid::Uuid::from_u128(0x11223344_5566_7788_99aa_bbccddeeff00),
            revision: 7,
        };
        let directory = OsString::from_vec(vec![47, 255]);
        let mut input = Input::new(vec![0, 255, 10], directory.into());
        input.profile = Some(profile);
        let cases = [
            (
                Request::Up(input.clone()),
                br#"{"command":"profile_up","version":2,"profile":{"id":"11223344-5566-7788-99aa-bbccddeeff00","revision":7},"directory":[47,255],"length":3}"#.as_slice(),
            ),
            (
                Request::Switch(input.clone()),
                br#"{"command":"switch","version":2,"profile":{"id":"11223344-5566-7788-99aa-bbccddeeff00","revision":7},"directory":[47,255],"length":3}"#.as_slice(),
            ),
        ];
        for (request, header) in cases {
            let frame = [
                &(header.len() as u32).to_be_bytes()[..],
                header,
                &[0, 255, 10],
            ]
            .concat();
            let mut encoded = Vec::new();
            write_request(&mut encoded, &request).await.unwrap();
            assert_encoded_request(&encoded, header, &[0, 255, 10]);
            let mut frame = frame.as_slice();
            let decoded = read_request(&mut frame).await.unwrap();
            let actual = match (request, decoded) {
                (Request::Up(_), Request::Up(actual))
                | (Request::Switch(_), Request::Switch(actual)) => actual,
                _ => panic!("wrong profile command"),
            };
            assert!(actual == input);
            assert!(frame.is_empty());
        }
    }

    #[tokio::test]
    async fn provenance_requests_use_a_distinct_version() {
        let mut input = Input::new(vec![0, 255], "/".into());
        input.source = Some(InputSource::Json);
        let mut raw = Vec::new();
        write_request(&mut raw, &Request::Up(input.clone()))
            .await
            .unwrap();
        assert_encoded_request(
            &raw,
            br#"{"command":"up","version":1,"directory":[47],"length":2}"#,
            &[0, 255],
        );

        input.source = Some(InputSource::ShareLink);
        let mut raw = Vec::new();
        write_request(&mut raw, &Request::Up(input.clone()))
            .await
            .unwrap();
        assert_encoded_request(
            &raw,
            br#"{"command":"session_input","version":4,"source":"share_link","profile":null,"switch":false,"directory":[47],"length":2}"#,
            &[0, 255],
        );
        let Request::Up(decoded) = read_request(&mut raw.as_slice()).await.unwrap() else {
            panic!("wrong input command");
        };
        assert!(decoded == input);

        input.profile = Some(ProfileRef {
            id: uuid::Uuid::from_u128(1),
            revision: 1,
        });
        input.source = Some(InputSource::Subscription);
        let mut raw = Vec::new();
        write_request(&mut raw, &Request::Switch(input.clone()))
            .await
            .unwrap();
        let Request::Switch(decoded) = read_request(&mut raw.as_slice()).await.unwrap() else {
            panic!("wrong input command");
        };
        assert!(decoded == input);
    }

    #[tokio::test]
    async fn bodyless_requests_match_fixed_v1_and_v3_frames() {
        let check = moth_core::observations::origin("https://localhost:8443").unwrap();
        let profile = ProfileRef {
            id: uuid::Uuid::from_u128(1),
            revision: 7,
        };
        let generation: Generation = serde_json::from_str("5").unwrap();
        let cases = [
            (
                Request::Status,
                br#"{"command":"status","version":1}"#.as_slice(),
            ),
            (
                Request::Down,
                br#"{"command":"down","version":1}"#.as_slice(),
            ),
            (
                Request::Observe,
                br#"{"command":"observe","version":3}"#.as_slice(),
            ),
            (
                Request::Check(check.clone()),
                br#"{"command":"check","version":3,"origin":"https://localhost:8443/"}"#.as_slice(),
            ),
            (
                Request::ProfileCheck { origin: check.clone(), profile, generation },
                br#"{"command":"profile_check","version":3,"origin":"https://localhost:8443/","profile":{"id":"00000000-0000-0000-0000-000000000001","revision":7},"generation":5}"#.as_slice(),
            ),
        ];
        for (request, header) in cases {
            let frame = [&(header.len() as u32).to_be_bytes()[..], header].concat();
            let mut encoded = Vec::new();
            write_request(&mut encoded, &request).await.unwrap();
            assert_encoded_request(&encoded, header, &[]);
            let mut frame = frame.as_slice();
            match (request, read_request(&mut frame).await.unwrap()) {
                (Request::Status, Request::Status)
                | (Request::Down, Request::Down)
                | (Request::Observe, Request::Observe) => (),
                (Request::Check(expected), Request::Check(actual)) => assert_eq!(actual, expected),
                (
                    Request::ProfileCheck {
                        origin: expected,
                        profile: expected_profile,
                        generation: expected_generation,
                    },
                    Request::ProfileCheck {
                        origin: actual,
                        profile,
                        generation,
                    },
                ) => assert_eq!(
                    (actual, profile, generation),
                    (expected, expected_profile, expected_generation)
                ),
                _ => panic!("wrong bodyless command"),
            }
            assert!(frame.is_empty());
        }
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
        let profile = json!({"id":"11223344-5566-7788-99aa-bbccddeeff00","revision":7});
        let nil_profile = json!({"id":"00000000-0000-0000-0000-000000000000","revision":7});
        let zero_revision = json!({"id":"11223344-5566-7788-99aa-bbccddeeff00","revision":0});
        let oversized_body = moth_core::INPUT_LIMIT + 1;
        let mut cases = Vec::new();
        for (name, header, body) in [
            (
                "wrong raw version",
                json!({"version":2,"command":"status"}),
                &[][..],
            ),
            (
                "wrong profile version",
                json!({"version":1,"command":"profile_up","profile":profile,"directory":[47],"length":0}),
                &[],
            ),
            (
                "wrong observation version",
                json!({"version":2,"command":"observe"}),
                &[],
            ),
            (
                "unknown command",
                json!({"version":1,"command":"other"}),
                &[],
            ),
            (
                "nil profile ID",
                json!({"version":2,"command":"profile_up","profile":nil_profile,"directory":[47],"length":0}),
                &[],
            ),
            (
                "revision zero",
                json!({"version":2,"command":"switch","profile":zero_revision,"directory":[47],"length":0}),
                &[],
            ),
            (
                "relative directory",
                json!({"version":2,"command":"switch","profile":profile,"directory":[120],"length":0}),
                &[],
            ),
            (
                "oversized body",
                json!({"version":1,"command":"up","directory":[47],"length":oversized_body}),
                &[],
            ),
            (
                "truncated body",
                json!({"version":2,"command":"switch","profile":profile,"directory":[47],"length":3}),
                &[0, 255],
            ),
        ] {
            let mut frame = Vec::new();
            write_json(&mut frame, &header).await.unwrap();
            frame.extend_from_slice(body);
            cases.push((name, frame, Error::InvalidFrame));
        }
        cases.extend([
            (
                "oversized header",
                ((HEADER_LIMIT + 1) as u32).to_be_bytes().to_vec(),
                Error::InvalidFrame,
            ),
            ("truncated length", vec![0, 0], Error::Unavailable),
            (
                "truncated header",
                vec![0, 0, 0, 3, b'{'],
                Error::Unavailable,
            ),
        ]);

        for (name, frame, error) in cases {
            let (mut client, server) = tokio::net::UnixStream::pair().unwrap();
            let exchange = async {
                client.write_all(&frame).await.unwrap();
                client.shutdown().await.unwrap();
                read_reply(&mut client, 1).await.unwrap_err()
            };
            let serve = crate::server::serve_request(server, async |_| {
                panic!("{name} reached dispatch");
            });
            let (actual, shutdown) = tokio::join!(exchange, serve);
            assert!(shutdown.is_none());
            assert_eq!(actual, error, "{name}");
        }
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

#[cfg(test)]
mod listener_compatibility {
    use super::*;

    #[derive(Debug, PartialEq, Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum OldFault {
        EndpointConflict,
    }

    #[derive(Debug, PartialEq, Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum OldError {
        Lifecycle(OldFault),
    }

    #[derive(Debug, Deserialize)]
    struct OldStatus {
        version: u8,
        failure: OldFault,
    }

    #[derive(Deserialize)]
    struct OldReply {
        result: std::result::Result<OldStatus, OldError>,
    }

    #[tokio::test]
    async fn occupied_proxy_port_preserves_legacy_error_and_status_enums() {
        let mut bytes = Vec::new();
        write_reply(&mut bytes, Err(Error::Lifecycle(Fault::ProxyPortOccupied)))
            .await
            .unwrap();
        let old: OldReply = read_json(&mut bytes.as_slice()).await.unwrap();
        assert_eq!(
            old.result.unwrap_err(),
            OldError::Lifecycle(OldFault::EndpointConflict)
        );
        assert_eq!(
            read_reply(&mut bytes.as_slice(), 1).await.unwrap_err(),
            Error::Lifecycle(Fault::ProxyPortOccupied)
        );

        for version in [1, 3] {
            let snapshot = Snapshot {
                failure: Some(Fault::ProxyPortOccupied),
                ..Snapshot::default()
            };
            let status = if version == 1 {
                Status::from(snapshot)
            } else {
                Status::observed(snapshot)
            };
            bytes.clear();
            write_reply(&mut bytes, Ok(status)).await.unwrap();
            let old: OldReply = read_json(&mut bytes.as_slice()).await.unwrap();
            let old_status = old.result.unwrap();
            assert_eq!(old_status.version, version);
            assert_eq!(old_status.failure, OldFault::EndpointConflict);

            let current = read_reply(&mut bytes.as_slice(), version).await.unwrap();
            assert_eq!(current.failure, Some(Fault::ProxyPortOccupied));
            let json = serde_json::to_value(current).unwrap();
            assert_eq!(json["version"], version);
            assert_eq!(json["failure"], "endpoint_conflict");
            assert_eq!(json["fault_detail"], "proxy_port_occupied");
        }
    }

    #[tokio::test]
    async fn omitted_or_unknown_detail_keeps_listener_evidence_inconclusive() {
        for detail in [serde_json::Value::Null, "future_fault".into()] {
            let mut bytes = Vec::new();
            let mut reply =
                serde_json::json!({"version":1,"result":{"Err":{"lifecycle":"endpoint_conflict"}}});
            if !detail.is_null() {
                reply["fault_detail"] = detail;
            }
            write_json(&mut bytes, &reply).await.unwrap();
            assert_eq!(
                read_reply(&mut bytes.as_slice(), 1).await.unwrap_err(),
                Error::Lifecycle(Fault::EndpointConflict)
            );
        }
    }
}

#[cfg(test)]
mod check_wire_compatibility {
    use super::*;
    use moth_core::observations::{Check, CheckProgress, Protocol};

    #[derive(Debug, Deserialize)]
    struct LegacyObservations {
        protocol: Option<Protocol>,
        check: Option<Check>,
        traffic: Option<serde_json::Value>,
    }

    #[derive(Debug, Deserialize)]
    struct LegacyStatus {
        version: u8,
        observations: LegacyObservations,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum LegacyFault {
        Conflict,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum LegacyError {
        Lifecycle(LegacyFault),
    }

    #[derive(Debug, Deserialize)]
    struct LegacyReply {
        version: u8,
        result: std::result::Result<LegacyStatus, LegacyError>,
    }

    #[tokio::test]
    async fn observation_extension_preserves_the_supported_v3_reply() {
        const LEGACY: &[u8] = br#"{"version":1,"result":{"Ok":{"version":3,"observations":{"protocol":"socks5","check":{"observed_at_unix_ms":42,"outcome":"reachable","elapsed_ms":3},"traffic":null},"generation":2,"phase":"connected","process":"running","ready_at_unix_ms":31,"end_to_end":"reachable","failure":null,"cleanup_failed":false,"outstanding":["worker","child"]}}}"#;
        let frame = [&(LEGACY.len() as u32).to_be_bytes()[..], LEGACY].concat();
        let mut current = read_reply(&mut frame.as_slice(), 3).await.unwrap();
        assert_eq!(current.identity, None);
        let old = current.observations.unwrap();
        assert_eq!(old.check_progress, None);
        assert_eq!(old.check.unwrap().observed_at_unix_ms, 42);
        let observations = current.observations.as_mut().unwrap();
        observations.check_progress = Some(CheckProgress::Checking);
        current.identity = Some(SessionIdentity {
            source: Some(InputSource::Json),
            outbound: None,
        });
        let mut frame = Vec::new();
        write_reply(&mut frame, Ok(current)).await.unwrap();
        let legacy: LegacyReply = read_json(&mut frame.as_slice()).await.unwrap();
        assert_eq!(legacy.version, 1);
        let status = legacy.result.unwrap();
        assert_eq!(status.version, 3);
        assert_eq!(status.observations.protocol, old.protocol);
        assert_eq!(status.observations.check, old.check);
        assert!(status.observations.traffic.is_none());
        let current = read_reply(&mut frame.as_slice(), 3).await.unwrap();
        assert_eq!(current.identity.unwrap().source, Some(InputSource::Json));
        let observations = current.observations.unwrap();
        assert_eq!(observations.check_progress, Some(CheckProgress::Checking));
    }

    #[tokio::test]
    async fn overlap_diagnostic_retains_the_legacy_conflict() {
        let mut frame = Vec::new();
        write_reply(&mut frame, Err(Error::Lifecycle(Fault::CheckInProgress)))
            .await
            .unwrap();
        let legacy: LegacyReply = read_json(&mut frame.as_slice()).await.unwrap();
        assert_eq!(
            legacy.result.unwrap_err(),
            LegacyError::Lifecycle(LegacyFault::Conflict)
        );
        assert_eq!(
            read_reply(&mut frame.as_slice(), 3).await.unwrap_err(),
            Error::Lifecycle(Fault::CheckInProgress)
        );
    }
}

#[cfg(test)]
mod tunnel_protocol_tests {
    use super::*;

    #[tokio::test]
    async fn tunnel_input_roundtrips_as_a_distinct_pinned_command() {
        let mut input = Input::new(b"private fixture".to_vec(), "/".into());
        input.profile = Some(ProfileRef {
            id: uuid::Uuid::from_u128(42),
            revision: 1,
        });
        input.name = Some("lab".into());
        input.tunnel_dns = "2001:db8::53".parse().unwrap();
        let mut frame = Vec::new();
        write_request(&mut frame, &Request::TunnelUp(input.clone()))
            .await
            .unwrap();
        assert!(
            matches!(read_request(&mut frame.as_slice()).await.unwrap(), Request::TunnelUp(saved) if saved == input)
        );
    }
}

/// Only exchanged over a private socketpair with the session's own worker.
#[derive(Serialize, Deserialize)]
pub enum ProxyUpdate {
    Preflight,
    Event(moth_core::lifecycle::Event),
    Drained,
}

pub async fn send_proxy_input(w: &mut (impl AsyncWrite + Unpin), input: Input) -> Result<()> {
    write_request(w, &Request::Up(input)).await
}

pub async fn receive_proxy_input(r: &mut (impl AsyncRead + Unpin)) -> Result<Input> {
    match read_request(r).await? {
        Request::Up(input) => Ok(input),
        _ => Err(Error::InvalidFrame),
    }
}

pub async fn send_proxy_update(
    w: &mut (impl AsyncWrite + Unpin),
    update: ProxyUpdate,
) -> Result<()> {
    write_json(w, &update).await
}

pub async fn receive_proxy_update(r: &mut (impl AsyncRead + Unpin)) -> Result<ProxyUpdate> {
    read_json(r).await
}

/// Private worker socketpair. The pinned input uses the same bounds and checks as client IPC.
pub async fn send_tunnel_input(w: &mut (impl AsyncWrite + Unpin), input: Input) -> Result<()> {
    write_request(w, &Request::TunnelUp(input)).await
}
pub async fn receive_tunnel_input(r: &mut (impl AsyncRead + Unpin)) -> Result<Input> {
    match read_request(r).await? {
        Request::TunnelUp(input) => Ok(input),
        _ => Err(Error::InvalidFrame),
    }
}

#[cfg(test)]
mod menu_tests {
    use super::*;
    #[tokio::test]
    async fn menu_read_rejects_legacy_and_malformed_replies() {
        let mut frame = Vec::new();
        write_request(&mut frame, &Request::Menu).await.unwrap();
        assert!(matches!(
            read_request(&mut frame.as_slice()).await,
            Ok(Request::Menu)
        ));
        for version in [1, 8] {
            let mut status = Status::from(Snapshot::default());
            status.version = version;
            let mut bytes = Vec::new();
            write_reply(&mut bytes, Ok(status)).await.unwrap();
            assert_eq!(
                read_reply(&mut bytes.as_slice(), 8).await.unwrap_err(),
                Error::InvalidFrame
            );
        }
        let mut status = Status::from(Snapshot::default());
        status.version = 8;
        status.menu = Some(MenuData {
            instance: uuid::Uuid::from_u128(1),
            measurements: vec![
                Measurement {
                    profile: ProfileRef {
                        id: uuid::Uuid::from_u128(2),
                        revision: 1
                    },
                    elapsed_ms: 5,
                    completed_at_ms: 1
                };
                33
            ],
        });
        let mut bytes = Vec::new();
        write_reply(&mut bytes, Ok(status)).await.unwrap();
        assert_eq!(
            read_reply(&mut bytes.as_slice(), 8).await.unwrap_err(),
            Error::InvalidFrame
        );
    }
}
