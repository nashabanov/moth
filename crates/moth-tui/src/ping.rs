use moth_core::lifecycle::Input;
use std::{fmt, future::Future, pin::Pin};
use tokio::sync::oneshot;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Method {
    Tcp,
    Icmp,
    Proxy(String),
}

impl Method {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Tcp => "TCP",
            Self::Icmp => "ICMP",
            Self::Proxy(_) => "Via proxy",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Measurement {
    pub elapsed_ms: u64,
    pub observed_at_unix_ms: u64,
}

impl fmt::Display for Measurement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ms at {}", self.elapsed_ms, self.observed_at_unix_ms)
    }
}

pub type Probe = fn(
    Input,
    Method,
    oneshot::Receiver<()>,
) -> Pin<Box<dyn Future<Output = Result<Measurement, String>> + Send>>;
