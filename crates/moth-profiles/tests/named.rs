use moth_profiles::catalog::Store;
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
};

const LINK: &str = "trojan://synthetic@example.invalid:443";
fn document(name: &str) -> String {
    format!("[profiles.'{name}']\nurl = '{LINK}'\n")
}
// Serialize the pre-release format independently of the migration reader.
fn write_legacy(store: &Store, count: u128) {
    let source = uuid::Uuid::from_u128(42);
    let mut profiles = std::collections::BTreeMap::new();
    for index in 1..=count {
        let cfg = moth_profiles::share_link::parse(LINK).unwrap();
        let mut profile = serde_json::json!({
            "name":"Office", "revision":1, "config":std::str::from_utf8(&cfg.bytes).unwrap(),
            "directory":[47]
        });
        if index == 2 {
            profile["source"] = serde_json::json!(source);
        }
        profiles.insert(uuid::Uuid::from_u128(index).to_string(), profile);
    }
    let data = serde_json::json!({"version":1, "profiles":profiles, "sources":{
        source.to_string(): {"name":"Provider","url":"https://secret.invalid","revision":1}
    }});
    let path = store.path().join("catalog.toml");
    fs::write(&path, toml::to_string(&data).unwrap()).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
}
#[test]
fn publish_all_or_nothing_and_pin_identity() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::open(root.path().join("profiles")).unwrap();
    let initial = store.named().unwrap();
    assert!(initial.rows().is_empty());
    let saved = store.save(&initial, &document("home office")).unwrap();
    let pin = saved.resolve("home office").unwrap().profile.unwrap();
    assert!(store.save(&initial, "").is_err());
    assert!(
        store
            .save(
                &saved,
                &(document("home office") + "[profiles.broken]\nfile='absent'")
            )
            .is_err()
    );
    let unchanged = store
        .save(&saved, &(document("home office") + "# comment"))
        .unwrap();
    assert_eq!(unchanged.resolve("home office").unwrap().profile, Some(pin));
    let removed = store.save(&unchanged, "").unwrap();
    let added = store.save(&removed, &document("home office")).unwrap();
    assert_ne!(
        added.resolve("home office").unwrap().profile.unwrap().id,
        pin.id
    );
}
#[test]
fn private_file_is_pinned_and_revalidated_at_save() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("profiles");
    let store = Store::open(path.clone()).unwrap();
    let source = path.join("source.json");
    let input = moth_profiles::share_link::parse(LINK).unwrap();
    fs::write(&source, &input.bytes).unwrap();
    fs::set_permissions(&source, fs::Permissions::from_mode(0o600)).unwrap();
    let doc = "[profiles.home]\nfile='source.json'";
    let saved = store.save(&store.named().unwrap(), doc).unwrap();
    let pinned = saved.resolve("home").unwrap();
    assert_eq!(pinned.bytes, input.bytes);
    assert_eq!(pinned.directory, path.canonicalize().unwrap());
    fs::set_permissions(&source, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(store.save(&saved, doc).is_err());
    fs::set_permissions(&source, fs::Permissions::from_mode(0o600)).unwrap();
    let mut changed = input.bytes.to_vec();
    changed.push(b' ');
    fs::write(&source, changed).unwrap();
    let saved = store.save(&saved, doc).unwrap();
    assert_eq!(saved.rows()[0].1.revision, 2);
    let pinned = saved.resolve("home").unwrap();
    fs::rename(&source, path.join("original")).unwrap();
    assert!(store.save(&saved, doc).is_err());
    symlink(path.join("original"), &source).unwrap();
    assert!(store.save(&saved, doc).is_err());
    assert_eq!(
        store.named().unwrap().resolve("home").unwrap().profile,
        pinned.profile
    );
}

#[test]
fn legacy_draft_is_reviewed_once_and_retains_execution_context() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("store");
    let store = Store::open(path.clone()).unwrap();
    write_legacy(&store, 2);
    let id = uuid::Uuid::from_u128(1);
    let original = fs::read(path.join("catalog.toml")).unwrap();
    let mut draft = store.edit_draft().unwrap();
    let document = fs::read_to_string(draft.path()).unwrap();
    assert!(document.contains("Office") && document.contains("file"));
    assert!(!document.contains("trojan://"));
    assert_eq!(draft.apply(&store).unwrap(), 2);
    drop(draft);
    let saved = store.named().unwrap();
    assert!(saved.rows().iter().any(|(_, pin)| pin.id == id));
    let next = store.save(&saved, saved.document()).unwrap();
    for (name, pin) in next.rows() {
        assert_eq!(pin.revision, 1);
        assert_eq!(
            next.resolve(&name).unwrap().directory,
            std::path::Path::new("/")
        );
    }
    store.save(&next, "").unwrap();
    assert!(
        fs::read_to_string(store.edit_draft().unwrap().path())
            .unwrap()
            .is_empty()
    );
    assert_eq!(fs::read(path.join("catalog.toml")).unwrap(), original);
}

#[test]
fn reject_ambiguous_inputs_and_preserve_private_snapshot() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("store");
    let store = Store::open(path.clone()).unwrap();
    let base = store
        .save(&store.named().unwrap(), &document("office"))
        .unwrap();
    let snapshot = path.join("profiles-v1.toml");
    let original = fs::read(&snapshot).unwrap();
    assert_eq!(
        fs::metadata(&snapshot).unwrap().permissions().mode() & 0o777,
        0o600
    );
    for invalid in [
        "[profiles.office]\nurl='secret'\nfile='secret'",
        "[profiles.office]\nurl='secret'\nurl='secret'",
        "[profiles.office]\nother='secret'",
        "[profiles.' name ']\nurl='secret'",
        "[profiles.'trojan://secret']\nurl='secret'",
    ] {
        let error = store.save(&base, invalid).err().unwrap().to_string();
        assert!(!error.contains("secret"));
    }
    assert!(
        store
            .save(&base, &" ".repeat(16 * 1024 * 1024 + 1))
            .is_err()
    );
    assert_eq!(fs::read(&snapshot).unwrap(), original);
    let renamed = store.save(&base, &document("renamed")).unwrap();
    assert_ne!(base.rows()[0].1.id, renamed.rows()[0].1.id);
    fs::set_permissions(&snapshot, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(store.named().is_err());
}

#[test]
fn named_urls_pin_all_supported_transport_security_combinations() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::open(root.path().join("profiles")).unwrap();
    let mut docs = String::new();
    let mut links = vec![];
    for (scheme, credential) in [
        ("trojan", "synthetic"),
        ("vless", "01234567-89ab-4def-8123-456789abcdef"),
    ] {
        for transport in ["raw", "ws", "httpupgrade", "grpc", "xhttp"] {
            for security in ["tls", "reality"] {
                if security == "reality" && !matches!(transport, "raw" | "xhttp") {
                    continue;
                }
                let variants: &[&str] = match transport {
                    "grpc" => &["&serviceName=test"],
                    "xhttp" => &[
                        "&mode=auto",
                        "&mode=packet-up",
                        "&mode=stream-up",
                        "&mode=stream-one",
                    ],
                    "raw" if scheme == "vless" => &["", "&flow=xtls-rprx-vision"],
                    _ => &[""],
                };
                for variant in variants {
                    let reality = if security == "reality" {
                        "&pbk=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
                    } else {
                        ""
                    };
                    let link = format!(
                        "{scheme}://{credential}@edge.invalid:443?type={transport}&security={security}{reality}{variant}"
                    );
                    docs.push_str(&format!("[profiles.p{}]\nurl='{link}'\n", links.len()));
                    links.push(link);
                }
            }
        }
    }
    let saved = store.save(&store.named().unwrap(), &docs).unwrap();
    assert_eq!(links.len(), 28);
    for (index, link) in links.iter().enumerate() {
        let want = moth_profiles::share_link::parse(link).unwrap();
        assert_eq!(
            saved.resolve(&format!("p{index}")).unwrap().bytes,
            want.bytes
        );
    }
}

#[test]
fn stale_legacy_drafts_cannot_republish_or_leak_unaccepted_files() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("store");
    let store = Store::open(path.clone()).unwrap();
    write_legacy(&store, 1);
    let mut draft = store.edit_draft().unwrap();
    write_legacy(&store, 2);
    assert!(draft.apply(&store).is_err());
    drop(draft);
    assert!(!path.join("profiles-v1.toml").exists());
    assert!(
        !fs::read_dir(&path)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("imported-"))
    );
    let catalog = path.join("catalog.toml");
    let legacy = fs::read_to_string(&catalog)
        .unwrap()
        .lines()
        .filter(|l| !l.starts_with("input_source"))
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(&catalog, &legacy).unwrap();
    fs::set_permissions(&catalog, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(store.edit_draft().is_err());
    fs::set_permissions(&catalog, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(store.edit_draft().unwrap().apply(&store).unwrap(), 2);
    assert_eq!(fs::read_to_string(catalog).unwrap(), legacy);
}

#[test]
fn report_the_invalid_field_and_line_without_echoing_its_value() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::open(root.path().join("profiles")).unwrap();
    let base = store
        .save(&store.named().unwrap(), &document("家庭 🏡"))
        .unwrap();
    for (field, value) in [("url", "bad-secret"), ("file", "missing-secret")] {
        let doc = format!("{}\n[profiles.two]\n{field}='{value}'", base.document());
        let error = store.save(&base, &doc).err().unwrap().to_string();
        assert!(
            error.contains(field) && error.contains("line 5") && !error.contains(value),
            "{error}"
        );
    }
}

#[test]
fn failed_legacy_validation_preserves_original_and_allows_explicit_omission() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::open(root.path().join("store")).unwrap();
    write_legacy(&store, 2);
    let path = store.path().join("catalog.toml");
    let mut catalog: toml::Value = toml::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    let second = uuid::Uuid::from_u128(2).to_string();
    let missing = root.path().join("missing-working-directory");
    catalog["profiles"][&second]["directory"] = toml::Value::Array(
        missing
            .as_os_str()
            .as_encoded_bytes()
            .iter()
            .map(|&x| toml::Value::Integer(i64::from(x)))
            .collect(),
    );
    let original = toml::to_string(&catalog).unwrap();
    fs::write(&path, &original).unwrap();
    let mut draft = store.edit_draft().unwrap();
    let error = draft.apply(&store).unwrap_err().to_string();
    assert!(error.contains("working directory") && !error.contains("missing-working-directory"));
    assert!(!store.path().join("profiles-v1.toml").exists());
    let mut document: toml::Value =
        toml::from_str(&fs::read_to_string(draft.path()).unwrap()).unwrap();
    document["profiles"]
        .as_table_mut()
        .unwrap()
        .remove("Office (2)")
        .unwrap();
    fs::write(draft.path(), toml::to_string(&document).unwrap()).unwrap();
    assert_eq!(draft.apply(&store).unwrap(), 1);
    let sidecars = fs::read_dir(store.path())
        .unwrap()
        .flatten()
        .find(|e| e.file_name().to_string_lossy().starts_with("imported-"))
        .unwrap();
    assert_eq!(fs::read_dir(sidecars.path()).unwrap().count(), 1);
    assert_eq!(fs::read_to_string(path).unwrap(), original);
}

#[test]
fn invalid_grpc_link_reports_each_incompatible_parameter_together() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::open(root.path().join("profiles")).unwrap();
    let base = store
        .save(&store.named().unwrap(), &document("existing"))
        .unwrap();
    for scheme in ["trojan", "vless"] {
        let doc = format!(
            "# review\n[profiles.office]\nurl='{scheme}://secret@private.invalid:443?type=grpc&mode=guna&authority=a%20b&serviceName=&security=invalid'"
        );
        let error = store.save(&base, &doc).err().unwrap().to_string();
        for expected in [
            "line 3",
            "security",
            "gRPC",
            "TLS",
            "gun or multi",
            "authority: omit whitespace",
        ] {
            assert!(error.contains(expected), "{error}");
        }
        assert!(!error.contains("serviceName"));
        assert!(!error.contains("secret") && !error.contains("private.invalid"));

        let error = store
            .save(&base, &doc.replace("type=grpc", "type=%GG"))
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains("type: use valid percent"), "{error}");
        assert!(
            !error.contains("mode:") && !error.contains("authority:"),
            "{error}"
        );
    }
    assert_eq!(store.named().unwrap().rows(), base.rows());
}

#[test]
fn rejected_document_locates_safe_syntax_and_schema_corrections() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::open(root.path().join("profiles")).unwrap();
    let saved = store
        .save(&store.named().unwrap(), &document("home"))
        .unwrap();
    let snapshot = store.path().join("profiles-v1.toml");
    let original = fs::read(&snapshot).unwrap();
    for (draft, expected) in [
        (
            "# comment\n[profiles.office\n",
            &["line 2", "header", "]"][..],
        ),
        (
            "# comment\n[profiles.office]\nurl='secret'\nfile='secret'",
            &["line 4", "exactly one", "url", "file"],
        ),
        (
            "# comment\n[profiles.office]\nsecret_key='secret_value'",
            &["line 3", "unknown", "url", "file"],
        ),
        (
            "# comment\n[profiles.office]\nurl=42",
            &["line 3", "url field", "string"],
        ),
        (
            "# comment\n[profiles.office]\nfile=42",
            &["line 3", "file field", "string"],
        ),
        (
            "# comment\n[profiles.office]",
            &["line 2", "exactly one", "url", "file"],
        ),
        (
            "[profiles.'']\nurl='secret'",
            &["line 1", "name", "1 to 80 bytes"],
        ),
    ] {
        let error = store.save(&saved, draft).err().unwrap().to_string();
        assert!(error.contains("profiles.toml"), "{error}");
        for word in expected {
            assert!(error.contains(word), "{error}");
        }
        assert!(!error.contains("secret"));
        assert_eq!(fs::read(&snapshot).unwrap(), original);
    }
}

#[test]
fn tunnel_dns_changes_the_pin_only_when_the_effective_resolver_changes() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::open(root.path().join("profiles")).unwrap();
    let doc = "[profiles.lab]\nurl='trojan://synthetic@127.0.0.1:443'\n";
    let initial = store.save(&store.named().unwrap(), doc).unwrap();
    let explicit = store
        .save(&initial, &format!("{doc}tunnel_dns='1.1.1.1'\n"))
        .unwrap();
    assert_eq!(explicit.rows(), initial.rows());
    assert_eq!(
        explicit.resolve("lab").unwrap().tunnel_dns.to_string(),
        "1.1.1.1"
    );
    let custom = store
        .save(&explicit, &format!("{doc}tunnel_dns='2001:db8::53'\n"))
        .unwrap();
    assert_eq!(
        store
            .named()
            .unwrap()
            .resolve("lab")
            .unwrap()
            .tunnel_dns
            .to_string(),
        "2001:db8::53"
    );
    assert_eq!(
        custom.rows()[0].1.revision,
        initial.rows()[0].1.revision + 1
    );
}
