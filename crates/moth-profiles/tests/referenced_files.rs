use moth_profiles::catalog::Store;
use std::{fs, os::unix::fs::PermissionsExt};

const DOC: &str = "# synthetic\n[profiles.test]\nfile = 'secret-path.json'\n";

#[test]
fn import_explains_missing_and_nonprivate_files_without_disclosing_paths() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::open(root.path().join("profiles")).unwrap();
    let base = store.named().unwrap();
    let error = store.save(&base, DOC).err().unwrap().to_string();
    for part in ["profiles", "file", "line 3", "missing", "Restore"] {
        assert!(error.contains(part), "{error}");
    }
    assert!(!error.contains("secret-path"));

    let path = store.path().join("secret-path.json");
    fs::write(&path, "{}").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    let error = store.save(&base, DOC).err().unwrap().to_string();
    for part in ["file", "line 3", "private", "0600"] {
        assert!(error.contains(part), "{error}");
    }
    assert!(!error.contains("missing") && !error.contains("secret-path"));
}

#[test]
fn rejected_json_reports_the_inner_location_or_inbound_rule_and_preserves_the_pin() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::open(root.path().join("profiles")).unwrap();
    let path = store.path().join("secret-path.json");
    let input =
        moth_profiles::share_link::parse("trojan://private-key@example.invalid:443").unwrap();
    fs::write(&path, &input.bytes).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let saved = store.save(&store.named().unwrap(), DOC).unwrap();
    let mut config: serde_json::Value = serde_json::from_slice(&input.bytes).unwrap();
    config["inbounds"][0]["protocol"] = "private-protocol".into();
    let mut invalid_port = config.clone();
    invalid_port["inbounds"][0]["port"] = 65536.into();
    let mut invalid_listen = config.clone();
    invalid_listen["inbounds"][0]["listen"] = "private-key".into();
    for (content, expected) in [
        (invalid_port.to_string(), &["inbounds[0].port", "65535"][..]),
        (
            invalid_listen.to_string(),
            &["inbounds[0].listen", "loopback"][..],
        ),
        (
            "{\n \"inbounds\": !\n}".into(),
            &["JSON line 2", "column 14", "JSON syntax"][..],
        ),
        ("{\n \"inbounds\" []}".into(), &["JSON line 2", "colon"][..]),
        (
            config.to_string(),
            &["inbounds[0].protocol", "socks", "http"][..],
        ),
    ] {
        fs::write(&path, content).unwrap();
        let error = store.save(&saved, DOC).err().unwrap().to_string();
        for part in ["profiles.toml", "file", "line 3"]
            .into_iter()
            .chain(expected.iter().copied())
        {
            assert!(error.contains(part), "{error}");
        }
        for secret in [
            "secret-path",
            "private-protocol",
            "private-key",
            "example.invalid",
            "!",
        ] {
            assert!(!error.contains(secret), "{error}");
        }
        let current = store.named().unwrap();
        assert_eq!(current.rows(), saved.rows());
        assert_eq!(current.resolve("test").unwrap().bytes, input.bytes);
    }
}
