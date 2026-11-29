use crate::{
    catalog::{Error, INVALID, Profile, Result, Source, Store, check_name},
    share_link,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::blocking::Client;
use std::{collections::BTreeMap, io::Read, time::Duration};
use url::Url;
use uuid::Uuid;

const LIMIT: usize = 2 * 1024 * 1024;
const UNKNOWN: Error = Error::stage("Unknown subscription ID.");
fn endpoint(value: &str) -> Result<Url> {
    let url = Url::parse(value).map_err(|_| INVALID)?;
    if value.len() > 8192
        || value.chars().any(char::is_whitespace)
        || url.scheme() != "https"
        || url.host().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return Err(INVALID);
    }
    Ok(url)
}
pub fn add(store: &Store, name: String, value: &str) -> Result<Uuid> {
    check_name(&name)?;
    let url = endpoint(value)?.to_string();
    store.update(|c| {
        let id = Uuid::new_v4();
        c.sources.insert(
            id,
            Source {
                name,
                url,
                revision: 1,
            },
        );
        Ok(id)
    })
}
pub fn remove(store: &Store, id: Uuid) -> Result<()> {
    store.update(|c| {
        c.sources.remove(&id).ok_or(UNKNOWN)?;
        c.profiles.retain(|_, p| p.source != Some(id));
        Ok(())
    })
}
struct Feed {
    profiles: BTreeMap<String, Profile>,
    skipped: usize,
}
fn parse(data: &[u8], source: Uuid) -> Result<Feed> {
    if data.len() > LIMIT {
        return Err(INVALID);
    }
    let raw = std::str::from_utf8(data).map_err(|_| INVALID)?;
    let decoded;
    let lines = if raw.contains("://") {
        raw
    } else {
        let compact: Vec<_> = data
            .iter()
            .copied()
            .filter(|b| !b.is_ascii_whitespace())
            .collect();
        decoded = STANDARD.decode(compact).map_err(|_| INVALID)?;
        std::str::from_utf8(&decoded).map_err(|_| INVALID)?
    };
    let mut profiles = BTreeMap::new();
    let mut skipped = 0;
    let mut count = 0;
    for (i, line) in lines.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        count += 1;
        if count > 1000 {
            return Err(Error::stage("Subscription exceeds the entry limit."));
        }
        let error = Error::InvalidSubscriptionEntry(i + 1);
        let (scheme, _) = line.split_once("://").ok_or(error)?;
        if matches!(
            scheme.to_ascii_lowercase().as_str(),
            "vmess" | "ss" | "hysteria2" | "tuic" | "wireguard"
        ) {
            skipped += 1;
            continue;
        }
        if !share_link::supported_scheme(scheme) {
            return Err(error);
        }
        let input = share_link::parse(line).map_err(|_| error)?;
        let mut profile = Profile::manual("Server".into(), input)?;
        profile.source = Some(source);
        profiles.entry(profile.key().to_owned()).or_insert(profile);
    }
    if profiles.is_empty() {
        return Err(Error::stage("Subscription contains no supported profiles."));
    }
    Ok(Feed { profiles, skipped })
}
fn publish(store: &Store, id: Uuid, revision: u64, feed: Feed) -> Result<(usize, usize)> {
    store.update(|c| {
        let source = c.sources.get_mut(&id).ok_or(UNKNOWN)?;
        if source.revision != revision {
            return Err(Error::stage(
                "Subscription changed during refresh. Retry explicitly.",
            ));
        }
        source.revision = revision.checked_add(1).ok_or(INVALID)?;
        let mut old = BTreeMap::new();
        c.profiles.retain(|pid, p| {
            if p.source == Some(id) {
                old.insert(p.key().to_owned(), *pid);
                false
            } else {
                true
            }
        });
        let count = feed.profiles.len();
        for (key, mut p) in feed.profiles {
            let pid = old.remove(&key).unwrap_or_else(Uuid::new_v4);
            p.name = format!("Server {}", &pid.simple().to_string()[..8]);
            c.profiles.insert(pid, p);
        }
        Ok((count, feed.skipped))
    })
}
fn fetch(client: Client, url: Url) -> Result<Vec<u8>> {
    let mut response = client
        .get(url)
        .timeout(Duration::from_secs(15))
        .send()
        .map_err(|_| Error::stage("HTTPS subscription request failed."))?;
    if !response.status().is_success() {
        return Err(Error::stage(
            "Subscription server returned an unsuccessful response.",
        ));
    }
    let mut data = Vec::new();
    (&mut response)
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut data)
        .map_err(|_| Error::stage("Subscription transfer failed."))?;
    if data.len() > LIMIT {
        return Err(Error::stage("Subscription exceeds the size limit."));
    }
    Ok(data)
}
pub fn refresh(store: &Store, id: Uuid) -> Result<(usize, usize)> {
    let source = store.read()?.sources.remove(&id).ok_or(UNKNOWN)?;
    let client = Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .build()
        .map_err(|_| Error::stage("Cannot initialize HTTPS client."))?;
    let data = fetch(client, endpoint(&source.url)?)?;
    publish(store, id, source.revision, parse(&data, id)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use moth_core::lifecycle::ProfileRef;
    use std::{fs, path::PathBuf};

    const CREDENTIAL: &str = "01234567-89ab-4def-8123-456789abcdef";

    fn link(port: u16) -> String {
        format!("vless://{CREDENTIAL}@edge.example.invalid:{port}?security=tls")
    }

    struct Fixture {
        _directory: tempfile::TempDir,
        path: PathBuf,
        store: Store,
        manual: Uuid,
        source: Uuid,
    }

    impl Fixture {
        fn new() -> Self {
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("catalog");
            let store = Store::open(path.clone()).unwrap();
            let input = share_link::parse(&link(443)).unwrap();
            let manual = store
                .add(Profile::manual("Manual".into(), input).unwrap())
                .unwrap();
            let source = add(
                &store,
                "Fixture".into(),
                "https://feed.example.invalid/private-token",
            )
            .unwrap();
            Self {
                _directory: directory,
                path,
                store,
                manual,
                source,
            }
        }

        fn reopen(&self) -> Store {
            Store::open(self.path.clone()).unwrap()
        }

        fn bytes(&self) -> Vec<u8> {
            fs::read(self.path.join("catalog.toml")).unwrap()
        }

        fn parse(&self, text: &str) -> Result<Feed> {
            parse(text.as_bytes(), self.source)
        }

        fn publish(&self, revision: u64, feed: Feed) -> Result<(usize, usize)> {
            publish(&self.store, self.source, revision, feed)
        }

        fn members(&self, catalog: &crate::catalog::Catalog) -> BTreeMap<String, Uuid> {
            catalog
                .profiles
                .iter()
                .filter(|(_, profile)| profile.source == Some(self.source))
                .map(|(&id, profile)| (profile.key().to_owned(), id))
                .collect()
        }
    }

    #[test]
    fn plain_and_reordered_base64_feeds_publish_the_same_profile_ids() {
        let fixture = Fixture::new();
        let manual = fixture.store.lookup(fixture.manual).unwrap();
        let first = link(443);
        let second = "trojan://private%2Bpassword@edge.example.invalid:444?type=ws&path=%2Fsocket";
        let plain =
            format!("{first}#One\r\n{second}#Two\r\n{first}#Duplicate\r\nvmess://unsupported\r\n");
        let decoded =
            format!("vmess://unsupported\n{second}#Renamed\n\n{first}#One\n{first}&type=raw\n");
        let encoded = STANDARD.encode(decoded);
        let plain_feed = fixture.parse(&plain).unwrap();
        let base64_feed = fixture.parse(&encoded).unwrap();
        let keys = plain_feed.profiles.keys().collect::<Vec<_>>();
        assert_eq!(keys.len(), 2);
        assert_eq!(keys, base64_feed.profiles.keys().collect::<Vec<_>>());
        assert_eq!(plain_feed.skipped, 1);
        assert_eq!(base64_feed.skipped, 1);

        assert_eq!(fixture.publish(1, plain_feed).unwrap(), (2, 1));
        let first_revision = fixture.reopen().read().unwrap();
        let members = fixture.members(&first_revision);
        assert_eq!(first_revision.sources[&fixture.source].revision, 2);
        assert_eq!(first_revision.profiles.len(), 3);
        assert_eq!(members.len(), 2);

        assert_eq!(fixture.publish(2, base64_feed).unwrap(), (2, 1));
        let reopened = fixture.reopen();
        let second_revision = reopened.read().unwrap();
        assert_eq!(second_revision.sources[&fixture.source].revision, 3);
        assert_eq!(second_revision.profiles.len(), 3);
        assert_eq!(fixture.members(&second_revision), members);
        assert!(
            reopened
                .lookup(fixture.manual)
                .is_ok_and(|input| input == manual)
        );
    }

    #[test]
    fn malformed_trailing_entry_leaves_the_committed_revision_intact() {
        let fixture = Fixture::new();
        fixture
            .publish(1, fixture.parse(&link(443)).unwrap())
            .unwrap();
        let before = fixture.bytes();
        let committed = fixture.members(&fixture.store.read().unwrap());

        let error = fixture
            .parse(&format!(
                "{}\ntrojan://private-password@edge.example.invalid:0?security=tls",
                link(444)
            ))
            .and_then(|feed| fixture.publish(2, feed))
            .unwrap_err()
            .to_string();
        assert_eq!(error, "Invalid subscription entry. (line 2)");
        assert!(!error.contains(CREDENTIAL));
        assert!(!error.contains("private-password"));
        let reopened = fixture.reopen().read().unwrap();
        assert_eq!(reopened.sources[&fixture.source].revision, 2);
        assert_eq!(reopened.profiles.len(), 2);
        assert!(reopened.profiles.contains_key(&fixture.manual));
        assert_eq!(fixture.members(&reopened), committed);
        assert_eq!(fixture.bytes(), before);
    }

    #[test]
    fn stale_publication_preserves_a_newer_revision_and_the_previous_captured_input() {
        let fixture = Fixture::new();
        let first = link(443);
        fixture.publish(1, fixture.parse(&first).unwrap()).unwrap();
        let initial = fixture.store.read().unwrap();
        let original_id = *fixture.members(&initial).values().next().unwrap();
        let captured = fixture.store.lookup(original_id).unwrap();

        let stale = fixture.parse(&link(444)).unwrap();
        let latest = link(445);
        fixture.publish(2, fixture.parse(&latest).unwrap()).unwrap();
        let before = fixture.bytes();
        let committed = fixture.members(&fixture.store.read().unwrap());

        let error = fixture.publish(2, stale).unwrap_err().to_string();
        assert_eq!(
            error,
            "Subscription changed during refresh. Retry explicitly."
        );
        assert!(!error.contains(CREDENTIAL));
        let reopened = fixture.reopen();
        let catalog = reopened.read().unwrap();
        assert_eq!(catalog.sources[&fixture.source].revision, 3);
        assert_eq!(catalog.profiles.len(), 2);
        assert!(catalog.profiles.contains_key(&fixture.manual));
        assert_eq!(fixture.members(&catalog), committed);
        assert_eq!(committed.len(), 1);
        assert_eq!(
            committed.keys().next().unwrap().as_bytes(),
            &*share_link::parse(&latest).unwrap().bytes
        );
        assert_eq!(fixture.bytes(), before);
        assert!(reopened.lookup(original_id).is_err());
        assert_eq!(
            captured.profile,
            Some(ProfileRef {
                id: original_id,
                revision: 1
            })
        );
        assert_eq!(captured.bytes, share_link::parse(&first).unwrap().bytes);
    }

    #[test]
    fn stale_publication_cannot_restore_a_removed_source_or_members() {
        let fixture = Fixture::new();
        fixture
            .publish(1, fixture.parse(&link(443)).unwrap())
            .unwrap();
        let pending = fixture.parse(&link(444)).unwrap();
        let manual = fixture.store.lookup(fixture.manual).unwrap();
        remove(&fixture.store, fixture.source).unwrap();
        let before = fixture.bytes();

        let error = fixture.publish(2, pending).unwrap_err().to_string();
        assert_eq!(error, "Unknown subscription ID.");
        assert!(!error.contains(CREDENTIAL));
        let reopened = fixture.reopen();
        let catalog = reopened.read().unwrap();
        assert!(catalog.sources.is_empty());
        assert_eq!(
            catalog.profiles.keys().copied().collect::<Vec<_>>(),
            vec![fixture.manual]
        );
        assert!(
            reopened
                .lookup(fixture.manual)
                .is_ok_and(|input| input == manual)
        );
        assert_eq!(fixture.bytes(), before);
    }
}
