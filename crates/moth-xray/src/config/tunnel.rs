use moth_core::lifecycle::{Fault, Input};

/// Derive an engine-only snapshot from a pinned, strictly validated proxy profile.
pub fn prepare(input: &Input) -> Result<Vec<u8>, Fault> {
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
    let bytes = serde_json::to_vec(&document).map_err(|_| Fault::InvalidConfig)?;
    if bytes.len() > moth_core::INPUT_LIMIT {
        return Err(Fault::InvalidConfig);
    }
    Ok(bytes)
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
    fn pinned_tunnel_input_keeps_the_outbound_and_disables_engine_route_setup() {
        let input = profile();
        let original: serde_json::Value = serde_json::from_slice(&input.bytes).unwrap();
        let bytes = super::prepare(&input).unwrap();
        let derived: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(derived["outbounds"], original["outbounds"]);
        assert_eq!(
            derived["inbounds"],
            serde_json::json!([{
                "protocol":"tun","settings":{"mtu":1500,"autoOutboundsInterface":"","autoSystemRoutingTable":[]}
            }])
        );
        assert!(super::super::validate(&input.bytes).is_ok());
        assert!(super::super::validate(&bytes).is_err());
    }

    #[test]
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
            .write_all(&super::prepare(&profile()).unwrap())
            .unwrap();
        assert!(engine.wait().unwrap().success());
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
