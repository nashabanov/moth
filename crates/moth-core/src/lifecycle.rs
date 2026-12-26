use crate::observations::{Check, CheckProgress, InputSource, Outbound, SessionIdentity};
use std::{collections::BTreeSet, path::PathBuf, sync::Arc, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProfileRef {
    pub id: uuid::Uuid,
    pub revision: u64,
}

pub fn valid_profile_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 80
        && name.trim() == name
        && !name.contains("://")
        && name
            .chars()
            .all(|c| c.is_ascii_punctuation() || c.escape_debug().next() == Some(c))
}

pub const DEFAULT_TUNNEL_DNS: std::net::IpAddr =
    std::net::IpAddr::V4(std::net::Ipv4Addr::new(1, 1, 1, 1));

#[derive(Clone, PartialEq, Eq)]
pub struct Input {
    pub name: Option<String>,
    pub profile: Option<ProfileRef>,
    pub source: Option<InputSource>,
    pub tunnel_dns: std::net::IpAddr,
    pub bytes: Arc<[u8]>,
    pub directory: PathBuf,
}

impl Input {
    pub fn new(bytes: Vec<u8>, directory: PathBuf) -> Self {
        Self {
            name: None,
            profile: None,
            source: None,
            tunnel_dns: DEFAULT_TUNNEL_DNS,
            bytes: bytes.into(),
            directory,
        }
    }

    fn same_launch(&self, other: &Self) -> bool {
        // Provenance is captured at admission and does not change the launch input.
        self.profile == other.profile
            && self.directory == other.directory
            && self.bytes == other.bytes
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Generation(u64);
impl std::fmt::Display for Generation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Disconnected,
    Connecting,
    Connected,
    Disconnecting,
    Failed,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Resource {
    Worker,
    Snapshot,
    Helper,
    Sampler,
    Spawn,
    Child,
    Probe,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Process {
    #[default]
    Absent,
    Running,
    Reaped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fault {
    TunnelOuterPath,
    TunnelNetworkCommit,
    TunnelForwardingUnverified,
    TunnelHelperLost,
    TunnelAttachmentTimeout,
    Cancelled,
    Conflict,
    CheckInProgress,
    InvalidConfig,
    MissingBinary,
    DiscoveryTimeout,
    UnsupportedVersion,
    Validation,
    Spawn,
    EndpointConflict,
    ProxyPortOccupied,
    ReadinessRejected,
    ReadinessTimeout,
    Exited,
    Cleanup,
    ControllerClosed,
}

impl Fault {
    pub fn guidance(self) -> &'static str {
        match self {
            Self::TunnelOuterPath => {
                "Could not reach the profile resolver through the selected server. Check the server and tunnel_dns in moth edit."
            }
            Self::TunnelNetworkCommit => {
                "Could not install the tunnel routes and resolver. Check for conflicting system routes or VPNs and retry after cleanup."
            }
            Self::TunnelForwardingUnverified => {
                "Could not verify dual-stack forwarding and the system resolver. Check network connectivity and the profile resolver before retrying."
            }
            Self::TunnelHelperLost => {
                "Lost the tunnel helper connection. Check moth status and retry after cleanup."
            }
            Self::TunnelAttachmentTimeout => {
                "Xray did not attach to the tunnel before the deadline. Check the installed Xray version."
            }
            Self::Cancelled => {
                "The session request was cancelled. Check moth status before retrying."
            }
            Self::Conflict => {
                "The request conflicts with the current session. Wait for cleanup or stop the current session before changing input."
            }
            Self::CheckInProgress => {
                "A destination check is already in progress. Use moth status and retry after it completes."
            }
            Self::InvalidConfig => {
                "Could not prepare the profile configuration. Check the file and the supported Xray JSON fields in docs/profiles.md."
            }
            Self::MissingBinary => {
                "Could not find the Xray executable. Install Xray 26.11.9 on PATH or reinstall the moth-xray formula."
            }
            Self::DiscoveryTimeout => {
                "Engine discovery timed out. Check that the config directory and executable are locally accessible."
            }
            Self::UnsupportedVersion => {
                "Could not verify the Xray version. Expected 26.11.9. Check the first Xray on PATH with xray version or verify moth-xray. Restart the daemon after changing PATH."
            }
            Self::Validation => {
                "The Xray configuration check did not pass. Check the config locally with xray run -test -config PATH."
            }
            Self::Spawn => {
                "Could not start Xray. Check the executable permissions and the config directory."
            }
            Self::EndpointConflict => {
                "Could not verify ownership of the configured loopback proxy listener. Inspect its owner and check that system lsof is available before retrying."
            }
            Self::ProxyPortOccupied => {
                "The configured loopback proxy port had a listener before launch. Inspect the configured loopback proxy listener and verify its owner before retrying."
            }
            Self::ReadinessRejected => {
                "The local proxy handshake failed. Check that the loopback listener speaks the configured HTTP or unauthenticated SOCKS5 protocol."
            }
            Self::ReadinessTimeout => {
                "Could not confirm proxy readiness in time. Check the configured loopback listener and retry."
            }
            Self::Exited => {
                "Xray stopped unexpectedly. Check the local engine and port availability before retrying."
            }
            Self::Cleanup => {
                "Cleanup is incomplete. Retry shutdown to release the outstanding resources."
            }
            Self::ControllerClosed => {
                "The session controller closed. Check signal handling and restart the foreground host."
            }
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reachability {
    #[default]
    Untested,
    Reachable,
    CheckFailed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub name: Option<String>,
    pub endpoint: Option<std::net::SocketAddr>,
    pub identity: SessionIdentity,
    pub observations: crate::observations::Observations,
    pub profile: Option<ProfileRef>,
    pub generation: Generation,
    pub phase: Phase,
    pub process: Process,
    pub ready_at: Option<Duration>,
    pub end_to_end: Reachability,
    pub owned: BTreeSet<Resource>,
    pub failure: Option<Fault>,
    pub cleanup_failed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Up {
    Start,
    Join,
    Ready,
    Conflict,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Down {
    Drain { cancel_up: bool },
    Join,
    Done,
}
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub enum Event {
    WorkerLost,
    Releasing,
    EngineRefusedConnection,
    EngineBindConflict,
    Acquired(Resource),
    Released(Resource),
    Spawned,
    Listener(std::net::SocketAddr),
    Ready(Duration),
    Protocol(crate::observations::Protocol),
    VerifiedOutbound(Outbound, Option<InputSource>),
    Failure(Fault),
    CleanupFailed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckId {
    generation: Generation,
    sequence: u64,
}

#[derive(Default)]
pub struct Model {
    status: Snapshot,
    input: Option<Input>,
    next_check: u64,
    pending_check: Option<CheckId>,
    listener: Option<std::net::SocketAddr>,
}

impl Model {
    pub(crate) fn after(generation: Generation) -> Self {
        Self {
            status: Snapshot {
                generation,
                ..Default::default()
            },
            ..Default::default()
        }
    }
    pub fn status(&self) -> &Snapshot {
        &self.status
    }

    pub fn up(&mut self, input: Input) -> Up {
        let same_launch = self
            .input
            .as_ref()
            .is_some_and(|current| current.same_launch(&input));
        match self.status.phase {
            Phase::Connecting if same_launch => Up::Join,
            Phase::Connected if same_launch => Up::Ready,
            Phase::Disconnected | Phase::Failed if self.status.owned.is_empty() => {
                let profile = input.profile;
                let source = input.source;
                let name = input.name.clone();
                self.listener = None;
                self.input = Some(input);
                self.status = Snapshot {
                    profile,
                    name,
                    identity: SessionIdentity {
                        source,
                        outbound: None,
                    },
                    generation: Generation(self.status.generation.0 + 1),
                    phase: Phase::Connecting,
                    owned: BTreeSet::from([Resource::Worker]),
                    ..Default::default()
                };
                Up::Start
            }
            _ => Up::Conflict,
        }
    }

    pub fn begin_check(&mut self) -> Result<CheckId, Fault> {
        if self.status.phase != Phase::Connected {
            return Err(Fault::Conflict);
        }
        if self.pending_check.is_some() {
            return Err(Fault::CheckInProgress);
        }
        let id = CheckId {
            generation: self.status.generation,
            sequence: self.next_check,
        };
        self.next_check += 1;
        self.pending_check = Some(id);
        self.status.observations.check_progress = Some(CheckProgress::Checking);
        Ok(id)
    }

    pub fn complete_check(&mut self, id: CheckId, result: Check) -> bool {
        if self.pending_check != Some(id) {
            return false;
        }
        self.clear_pending_check();
        self.status.observations.check = Some(result);
        true
    }

    pub(crate) fn clear_pending_check(&mut self) {
        self.pending_check = None;
        self.status.observations.check_progress = Some(CheckProgress::Idle);
    }

    pub fn down(&mut self) -> Down {
        let phase = self.status.phase;
        match phase {
            Phase::Disconnected => Down::Done,
            Phase::Disconnecting => Down::Join,
            Phase::Failed if self.status.owned.is_empty() => {
                self.status = Snapshot {
                    generation: self.status.generation,
                    ..Default::default()
                };
                Down::Done
            }
            _ => {
                self.clear_pending_check();
                self.status.phase = Phase::Disconnecting;
                self.status.endpoint = None;
                self.status.ready_at = None;
                self.status.cleanup_failed = false;
                Down::Drain {
                    cancel_up: phase == Phase::Connecting,
                }
            }
        }
    }

    pub fn observe(&mut self, generation: Generation, event: Event) {
        let s = &mut self.status;
        if s.generation != generation || s.owned.is_empty() {
            return;
        }
        match event {
            Event::VerifiedOutbound(outbound, source) if s.phase == Phase::Connecting => {
                s.identity.outbound = Some(outbound);
                if s.identity.source.is_none() {
                    s.identity.source = source;
                }
            }
            Event::Protocol(protocol) if s.phase == Phase::Connecting => {
                s.observations.protocol = Some(protocol)
            }
            Event::Acquired(kind) => {
                s.owned.insert(kind);
            }
            Event::Spawned => {
                s.owned.remove(&Resource::Spawn);
                s.owned.insert(Resource::Child);
                s.process = Process::Running;
            }
            Event::Listener(address) if s.phase == Phase::Connecting => {
                self.listener = Some(address)
            }
            Event::Ready(time) if s.phase == Phase::Connecting && s.process == Process::Running => {
                s.endpoint = self.listener;
                s.ready_at = Some(time);
                s.phase = Phase::Connected;
            }
            Event::Failure(cause) if matches!(s.phase, Phase::Connecting | Phase::Connected) => {
                s.failure = Some(cause);
                s.ready_at = None;
                s.phase = Phase::Disconnecting;
            }
            Event::WorkerLost => {
                s.failure.get_or_insert(Fault::Exited);
                s.ready_at = None;
                if !s.cleanup_failed {
                    s.phase = Phase::Disconnecting;
                }
            }
            Event::CleanupFailed => {
                s.cleanup_failed = true;
                s.ready_at = None;
                s.phase = Phase::Failed;
            }
            Event::Released(kind) => {
                if s.owned.remove(&kind) && kind == Resource::Child {
                    s.process = Process::Reaped;
                }
                if s.owned.is_empty() {
                    self.input = None;
                    s.phase = if s.failure.is_some() || s.cleanup_failed {
                        Phase::Failed
                    } else {
                        s.observations = Default::default();
                        s.profile = None;
                        s.name = None;
                        s.identity = SessionIdentity::default();
                        Phase::Disconnected
                    };
                }
            }
            _ => {}
        }
        if s.phase != Phase::Connected {
            s.endpoint = None;
            self.clear_pending_check();
        }
    }
}
