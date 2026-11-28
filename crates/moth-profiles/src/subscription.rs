use crate::{
    catalog::{Error, INVALID, Profile, Result, Source, Store, check_name},
    vless,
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
        let error = Error("Invalid subscription entry.", Some(i + 1));
        let (scheme, _) = line.split_once("://").ok_or(error)?;
        if matches!(
            scheme,
            "vmess" | "trojan" | "ss" | "hysteria2" | "tuic" | "wireguard"
        ) {
            skipped += 1;
            continue;
        }
        if scheme != "vless" {
            return Err(error);
        }
        let input = vless::parse(line).map_err(|_| error)?;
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
