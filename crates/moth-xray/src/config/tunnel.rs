use moth_core::lifecycle::{Fault, Input};

/// Derive an engine-only snapshot from a pinned, strictly validated proxy profile.
pub fn prepare(input: &Input) -> Result<Vec<u8>, Fault> {
    snapshot(document(input)?)
}

fn document(input: &Input) -> Result<serde_json::Value, Fault> {
    let dns = input.tunnel_dns.to_canonical();
    let local = match dns {
        std::net::IpAddr::V4(v4) => v4.is_broadcast() || v4.is_link_local(),
        std::net::IpAddr::V6(v6) => v6.is_unicast_link_local(),
    };
    if local || dns.is_unspecified() || dns.is_multicast() || dns.is_loopback() {
        return Err(Fault::InvalidConfig);
    }
    if input.profile.is_none_or(|pin| pin.revision == 0)
        || input.bytes.len() > moth_core::INPUT_LIMIT
    {
        return Err(Fault::InvalidConfig);
    }
    super::validate(&input.bytes).map_err(|_| Fault::InvalidConfig)?;
    let mut document: serde_json::Value =
        serde_json::from_slice(&input.bytes).map_err(|_| Fault::InvalidConfig)?;
    document["inbounds"] = serde_json::json!([{
        "protocol": "tun",
        "settings": { "mtu": 1500, "autoOutboundsInterface": "", "autoSystemRoutingTable": [] }
    }]);
    Ok(document)
}

fn snapshot(document: serde_json::Value) -> Result<Vec<u8>, Fault> {
    let bytes = serde_json::to_vec(&document).map_err(|_| Fault::InvalidConfig)?;
    if bytes.len() > moth_core::INPUT_LIMIT {
        return Err(Fault::InvalidConfig);
    }
    Ok(bytes)
}

#[cfg(target_os = "macos")]
pub(crate) struct PacketConfig(serde_json::Value);

#[cfg(target_os = "macos")]
impl PacketConfig {
    pub(crate) fn new(input: &Input) -> Result<Self, Fault> {
        document(input).map(Self)
    }

    pub(crate) fn server(&self) -> Result<&str, Fault> {
        let settings = &self.0["outbounds"][0]["settings"];
        settings
            .get("address")
            .or_else(|| settings.pointer("/servers/0/address"))
            .or_else(|| settings.pointer("/vnext/0/address"))
            .and_then(serde_json::Value::as_str)
            .ok_or(Fault::InvalidConfig)
    }

    pub(crate) fn bind(
        mut self,
        interface: &str,
        address: std::net::IpAddr,
        probe: &std::path::Path,
        dns: std::net::IpAddr,
    ) -> Result<Vec<u8>, Fault> {
        let server = self.server()?.to_owned();
        if server.parse::<std::net::IpAddr>().is_err() {
            self.0["dns"] = serde_json::json!({"hosts": { (server): address.to_string() }});
        }
        self.0["outbounds"][0]["streamSettings"]["sockopt"] = serde_json::json!({
            "interface": interface,
            "domainStrategy": if address.is_ipv4() { "ForceIPv4" } else { "ForceIPv6" }
        });
        self.0["inbounds"]
            .as_array_mut()
            .ok_or(Fault::InvalidConfig)?
            .push(serde_json::json!({
                "listen": probe.to_str().ok_or(Fault::InvalidConfig)?,
                "protocol": "dokodemo-door",
                "settings": { "address": dns, "port": 53, "network": "tcp" }
            }));
        snapshot(self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn profile() -> Input {
        let mut input = Input::new(br#"{
            "inbounds":[{"protocol":"socks","listen":"127.0.0.1","port":1080}],
            "outbounds":[{"protocol":"trojan","settings":{"address":"example.invalid","port":443,"password":"fixture"}}]
        }"#.to_vec(), PathBuf::from("/"));
        input.profile = Some(moth_core::lifecycle::ProfileRef {
            id: "00000000-0000-4000-8000-000000000001".parse().unwrap(),
            revision: 1,
        });
        input
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn pinned_tunnel_input_keeps_the_outbound_and_disables_engine_route_setup() {
        let input = profile();
        let original: serde_json::Value = serde_json::from_slice(&input.bytes).unwrap();
        let bytes = PacketConfig::new(&input)
            .unwrap()
            .bind(
                "en3",
                "192.0.2.1".parse().unwrap(),
                "/tmp/test-socket".as_ref(),
                input.tunnel_dns,
            )
            .unwrap();
        let derived: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            derived["outbounds"][0]["settings"],
            original["outbounds"][0]["settings"]
        );
        assert_eq!(
            derived["outbounds"][0]["streamSettings"]["sockopt"]["interface"],
            "en3"
        );
        assert_eq!(
            derived["inbounds"][0],
            serde_json::json!({
                "protocol":"tun","settings":{"mtu":1500,"autoOutboundsInterface":"","autoSystemRoutingTable":[]}
            })
        );
        assert!(super::super::validate(&input.bytes).is_ok());
        assert!(super::super::validate(&bytes).is_err());
    }

    #[test]
    #[cfg(target_os = "macos")]
    #[ignore = "requires installed Xray 26.11.9"]
    fn installed_engine_accepts_derived_tunnel_snapshot() {
        use std::{
            io::Write,
            process::{Command, Stdio},
        };
        let mut engine = Command::new("xray")
            .args(["run", "-test", "-format", "json", "-c", "stdin:"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        engine
            .stdin
            .take()
            .unwrap()
            .write_all(
                &PacketConfig::new(&profile())
                    .unwrap()
                    .bind(
                        "lo0",
                        "::1".parse().unwrap(),
                        "/tmp/test-socket".as_ref(),
                        profile().tunnel_dns,
                    )
                    .unwrap(),
            )
            .unwrap();
        assert!(engine.wait().unwrap().success());
    }

    #[test]
    fn tunnel_preflight_rejects_resolvers_that_cannot_be_forwarded() {
        let mut input = profile();
        for address in [
            "0.0.0.0",
            "127.0.0.1",
            "224.0.0.251",
            "255.255.255.255",
            "169.254.1.1",
            "::",
            "::1",
            "ff02::fb",
            "fe80::53",
            "::ffff:127.0.0.1",
        ] {
            input.tunnel_dns = address.parse().unwrap();
            assert!(super::prepare(&input).is_err(), "{address}");
            assert!(super::super::validate(&input.bytes).is_ok());
        }
    }

    #[test]
    fn tunnel_preflight_requires_a_valid_pin_and_strict_profile_input() {
        let mut input = profile();
        input.profile.as_mut().unwrap().revision = 0;
        assert!(super::prepare(&input).is_err());
        input.profile = None;
        assert!(super::prepare(&input).is_err());
        let mut input = profile();
        input.bytes = br#"{"inbounds":[],"outbounds":[],"routing":{}}"#.as_slice().into();
        assert!(super::prepare(&input).is_err());
    }
}
