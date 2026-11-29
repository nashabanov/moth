//! Self-contained, client-side structured transport settings.
use super::{Reality, Tls, Xhttp, valid_host_header};
use serde::{Deserialize, Deserializer, de};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(untagged)]
enum Range {
    Single(i32),
    Text(String),
}

impl Range {
    fn within(&self, min: i32) -> bool {
        match self {
            Self::Single(n) => *n >= min,
            Self::Text(text) => {
                let (a, b) = text.split_once('-').unwrap_or((text, text));
                matches!((a.parse::<i32>(), b.parse::<i32>()), (Ok(a), Ok(b)) if min <= a && a <= b)
            }
        }
    }
}

#[derive(Default)]
struct Headers(BTreeMap<String, String>);

impl<'de> Deserialize<'de> for Headers {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl<'de> de::Visitor<'de> for Visitor {
            type Value = Headers;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("unique HTTP headers")
            }
            fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<Headers, A::Error> {
                let mut result = Headers::default();
                while let Some((name, value)) = map.next_entry::<String, String>()? {
                    let name = name.to_ascii_lowercase();
                    if name.is_empty()
                        || name == "host"
                        || !name
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
                        || value.chars().any(char::is_control)
                        || result.0.insert(name, value).is_some()
                    {
                        return Err(de::Error::custom("invalid or repeated HTTP header"));
                    }
                }
                Ok(result)
            }
        }
        d.deserialize_map(Visitor)
    }
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, rename_all = "camelCase", default)]
struct Xmux {
    max_concurrency: Option<Range>,
    max_connections: Option<Range>,
    c_max_reuse_times: Option<Range>,
    h_max_request_times: Option<Range>,
    h_max_reusable_secs: Option<Range>,
    h_keep_alive_period: Option<i32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Download {
    address: String,
    port: u16,
    network: String,
    security: String,
    xhttp_settings: Xhttp,
    tls_settings: Option<Tls>,
    reality_settings: Option<Reality>,
}

impl Download {
    fn valid(&self) -> bool {
        self.port > 0
            && !self.address.is_empty()
            && self
                .address
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".:-".contains(&b))
            && self.network == "xhttp"
            && self.xhttp_settings.valid(false)
            && match self.security.as_str() {
                "tls" => {
                    self.reality_settings.is_none()
                        && self.tls_settings.as_ref().is_none_or(Tls::valid)
                }
                "reality" => {
                    self.tls_settings.is_none()
                        && self.reality_settings.as_ref().is_some_and(Reality::valid)
                }
                _ => false,
            }
    }
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, rename_all = "camelCase", default)]
pub(super) struct Extra {
    #[serde(rename = "headers")]
    headers: Option<Headers>,
    x_padding_bytes: Option<Range>,
    sc_max_each_post_bytes: Option<Range>,
    sc_min_posts_interval_ms: Option<Range>,
    xmux: Option<Xmux>,
    download_settings: Option<Box<Download>>,
}

impl Xmux {
    fn valid(&self) -> bool {
        !(self.max_concurrency.is_some() && self.max_connections.is_some())
            && [
                &self.max_concurrency,
                &self.max_connections,
                &self.c_max_reuse_times,
                &self.h_max_request_times,
                &self.h_max_reusable_secs,
            ]
            .into_iter()
            .flatten()
            .all(|r| r.within(0))
            && self.h_keep_alive_period.is_none_or(|n| n >= 0)
    }
}

impl Extra {
    pub(super) fn empty(&self) -> bool {
        self.headers.is_none()
            && self.x_padding_bytes.is_none()
            && self.sc_max_each_post_bytes.is_none()
            && self.sc_min_posts_interval_ms.is_none()
            && self.xmux.is_none()
            && self.download_settings.is_none()
    }
    pub(super) fn valid(&self, allow_split: bool) -> bool {
        self.x_padding_bytes.as_ref().is_none_or(|r| r.within(1))
            && self
                .sc_max_each_post_bytes
                .as_ref()
                .is_none_or(|r| r.within(1))
            && self
                .sc_min_posts_interval_ms
                .as_ref()
                .is_none_or(|r| r.within(0))
            && self.xmux.as_ref().is_none_or(Xmux::valid)
            && self
                .download_settings
                .as_ref()
                .is_none_or(|d| allow_split && d.valid())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FinalMask {
    tcp: Option<Vec<Mask>>,
    udp: Option<Vec<Mask>>,
    // libXray writes null for unused QUIC settings. Only that encoding is portable here.
    #[serde(default, rename = "quicParams")]
    _quic_params: (),
}

#[derive(Deserialize)]
#[serde(
    deny_unknown_fields,
    tag = "type",
    content = "settings",
    rename_all = "kebab-case"
)]
enum Mask {
    Sudoku(Password),
    Salamander(Password),
    MkcpLegacy(LegacyMask),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Password {
    password: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyMask {
    header: Option<String>,
    #[serde(rename = "value")]
    _value: Option<String>,
}

impl FinalMask {
    pub(super) fn valid(&self, network: &str) -> bool {
        let tcp = self.tcp.as_deref().unwrap_or_default();
        let udp = self.udp.as_deref().unwrap_or_default();
        if matches!(network, "raw" | "tcp") {
            return udp.is_empty()
                && !tcp.is_empty()
                && tcp
                    .iter()
                    .all(|m| matches!(m, Mask::Sudoku(p) if !p.password.is_empty()));
        }
        network == "kcp"
            && tcp.is_empty()
            && !udp.is_empty()
            && udp.iter().all(|m| match m {
                Mask::Sudoku(p) | Mask::Salamander(p) => !p.password.is_empty(),
                Mask::MkcpLegacy(p) => matches!(
                    p.header.as_deref(),
                    None | Some("" | "dns" | "srtp" | "utp" | "wechat" | "dtls" | "wireguard")
                ),
            })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Raw {
    header: RawHeader,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawHeader {
    #[serde(rename = "type")]
    kind: String,
    request: Option<RawRequest>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRequest {
    path: Option<Vec<String>>,
    headers: Option<RawHosts>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawHosts {
    #[serde(rename = "Host")]
    host: Vec<String>,
}

impl Raw {
    pub(super) fn valid(&self) -> bool {
        self.header.kind == "http"
            && self.header.request.as_ref().is_none_or(|r| {
                r.path.as_ref().is_none_or(|paths| {
                    paths
                        .iter()
                        .all(|p| p.starts_with('/') && !p.chars().any(char::is_control))
                }) && r
                    .headers
                    .as_ref()
                    .is_none_or(|h| h.host.iter().all(|v| !v.is_empty() && valid_host_header(v)))
            })
    }
}

// Validate the original text before converting to Value, which coalesces duplicate members.
pub fn parse_extra(text: &str, allow_split: bool) -> Option<serde_json::Value> {
    serde_json::from_str::<Extra>(text)
        .ok()
        .filter(|v| v.valid(allow_split))?;
    serde_json::from_str(text).ok()
}
pub fn parse_final_mask(text: &str, network: &str) -> Option<serde_json::Value> {
    serde_json::from_str::<FinalMask>(text)
        .ok()
        .filter(|v| v.valid(network))?;
    serde_json::from_str(text).ok()
}
