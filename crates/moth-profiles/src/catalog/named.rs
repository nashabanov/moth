use super::*;
use std::path::Path;

pub const TEMPLATE: &str = "# Add one table per connection. Save and close to apply.\n# [profiles.office]\n# url = \"trojan://password@proxy.example.invalid:443\"\n";
const SNAPSHOT: &str = "profiles-v1.toml";
const FILE_ERROR: Error =
    Error::stage("Check the file field. Use a private, supported regular JSON file.");

#[derive(Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Document {
    profiles: BTreeMap<String, toml::Spanned<Entry>>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    #[serde(
        default,
        deserialize_with = "dns_field",
        skip_serializing_if = "Option::is_none"
    )]
    tunnel_dns: Option<std::net::IpAddr>,
    #[serde(default, deserialize_with = "url_field")]
    url: Option<toml::Spanned<String>>,
    #[serde(default, deserialize_with = "file_field")]
    file: Option<toml::Spanned<PathBuf>>,
}

const DNS_TYPE: &str = "Set tunnel_dns to a quoted IPv4 or IPv6 resolver address.";

fn dns_field<'de, D: serde::Deserializer<'de>>(
    de: D,
) -> std::result::Result<Option<std::net::IpAddr>, D::Error> {
    std::net::IpAddr::deserialize(de)
        .map(Some)
        .map_err(|_| serde::de::Error::custom(DNS_TYPE))
}

const URL_TYPE: &str = "Set the url field to a quoted share-link string.";
const FILE_TYPE: &str = "Set the file field to a quoted path string.";

fn url_field<'de, D: serde::Deserializer<'de>>(
    de: D,
) -> std::result::Result<Option<toml::Spanned<String>>, D::Error> {
    Option::deserialize(de).map_err(|_| serde::de::Error::custom(URL_TYPE))
}

fn file_field<'de, D: serde::Deserializer<'de>>(
    de: D,
) -> std::result::Result<Option<toml::Spanned<PathBuf>>, D::Error> {
    Option::deserialize(de).map_err(|_| serde::de::Error::custom(FILE_TYPE))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamedProfiles {
    version: u32,
    publication: Option<Uuid>,
    document: String,
    profiles: BTreeMap<Uuid, Profile>,
    #[serde(default)]
    migrated_contexts: BTreeMap<String, Vec<u8>>,
}
impl Default for NamedProfiles {
    fn default() -> Self {
        Self {
            version: 1,
            publication: None,
            document: TEMPLATE.into(),
            profiles: BTreeMap::new(),
            migrated_contexts: BTreeMap::new(),
        }
    }
}
impl NamedProfiles {
    pub fn document(&self) -> &str {
        &self.document
    }
    pub fn rows(&self) -> Vec<(String, ProfileRef)> {
        let mut rows: Vec<_> = self
            .profiles
            .iter()
            .map(|(id, p)| {
                (
                    p.name.clone(),
                    ProfileRef {
                        id: *id,
                        revision: p.revision,
                    },
                )
            })
            .collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        rows
    }
    pub fn resolve(&self, name: &str) -> Result<Input> {
        self.profiles
            .iter()
            .find(|(_, p)| p.name == name)
            .map(|(id, p)| {
                let mut input = p.input(*id);
                input.name = Some(p.name.clone());
                input
            })
            .ok_or(Error::stage(
                "Unknown saved profile. Check the name in moth edit.",
            ))
    }
}

fn line_at(text: &str, offset: usize) -> usize {
    1 + text.as_bytes()[..offset]
        .iter()
        .filter(|&&c| c == b'\n')
        .count()
}

fn document_error(text: &str, error: toml::de::Error) -> Error {
    // Parser messages may quote private keys and values. Only select static guidance.
    let help = match error.message() {
        "unclosed table, expected `]`" => "Close the table header with ].",
        "duplicate key" => "Define each table and field only once.",
        msg if msg.starts_with("unknown field ") => {
            "Remove the unknown field. Use [profiles.name] tables containing url or file."
        }
        URL_TYPE => URL_TYPE,
        FILE_TYPE => FILE_TYPE,
        DNS_TYPE => DNS_TYPE,
        msg if msg.starts_with("invalid type:") => {
            "Use a [profiles.name] table with a string url or file field."
        }
        _ => "Check the TOML syntax around the table header, field name and quoted value.",
    };
    Error::Document {
        line: error.span().map(|span| line_at(text, span.start)),
        help,
    }
}

const NAME_HELP: &str =
    "Choose a printable profile name of 1 to 80 bytes. Omit links and surrounding whitespace.";

fn validate_name(name: &str) -> Result<()> {
    if !moth_core::lifecycle::valid_profile_name(name) {
        return Err(Error::stage(NAME_HELP));
    }
    Ok(())
}

fn read_private(path: &Path, limit: usize) -> io::Result<String> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    verify(&file).map_err(|_| io::Error::from(io::ErrorKind::PermissionDenied))?;
    let mut text = String::new();
    file.take(limit as u64 + 1).read_to_string(&mut text)?;
    if text.len() > limit {
        return Err(io::Error::from(io::ErrorKind::FileTooLarge));
    }
    Ok(text)
}

impl Store {
    pub fn named(&self) -> Result<NamedProfiles> {
        let text = match read_private(&self.0.join(SNAPSHOT), LIMIT) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(NamedProfiles::default()),
            Err(_) => return Err(STORAGE),
        };
        let saved: NamedProfiles = toml::from_str(&text).map_err(|_| STORAGE)?;
        if saved.version != 1
            || saved.publication.is_none()
            || saved.profiles.values().any(|p| {
                validate_name(&p.name).is_err()
                    || p.revision == 0
                    || p.config.len() > moth_core::INPUT_LIMIT
                    || !p.directory.starts_with(b"/")
                    || p.directory.contains(&0)
            })
        {
            return Err(STORAGE);
        }
        Ok(saved)
    }
    pub fn save(&self, base: &NamedProfiles, text: &str) -> Result<NamedProfiles> {
        self.save_checked(base, text, None, None)
    }
    fn save_checked(
        &self,
        base: &NamedProfiles,
        text: &str,
        legacy: Option<&str>,
        migration_stage: Option<&Path>,
    ) -> Result<NamedProfiles> {
        if text.len() > LIMIT {
            return Err(Error::stage("The profiles document exceeds 16 MiB."));
        }
        let document: Document = toml::from_str(text).map_err(|e| document_error(text, e))?;
        let line = |start| line_at(text, start);
        let mut next = NamedProfiles {
            document: text.into(),
            publication: Some(Uuid::new_v4()),
            ..Default::default()
        };
        let mut total = text.len();
        let previous: BTreeMap<_, _> = base
            .profiles
            .iter()
            .map(|(id, p)| (p.name.as_str(), (id, p)))
            .collect();
        for (name, entry) in document.profiles {
            let table_start = entry.span().start;
            let entry = entry.into_inner();
            validate_name(&name).map_err(|_| Error::Document {
                line: Some(line(table_start)),
                help: NAME_HELP,
            })?;
            let source_error = |start| Error::Document {
                line: Some(line(start)),
                help: "Supply exactly one source field, url or file.",
            };
            let mut input = match (entry.url, entry.file) {
                (Some(url), None) => {
                    crate::share_link::parse_link(url.get_ref()).map_err(|reason| {
                        Error::ShareLink {
                            line: Some(line(url.span().start)),
                            reason,
                        }
                    })?
                }
                (None, Some(file)) => {
                    let start = file.span().start;
                    let error = |help| Error::InvalidField {
                        field: "file",
                        line: line(start),
                        help,
                    };
                    const MISSING: &str =
                        "The referenced file is missing. Restore it or update the file field.";
                    const PRIVATE_FILE: &str = "Check ownership and permissions of the file and parent directories. Reference a private regular file you own with mode 0600, one hard link and no final symlink.";
                    let path = private_path(self.0.join(file.into_inner())).map_err(|reason| {
                        error(match reason {
                            moth_user_paths::UnsafePath::Missing => MISSING,
                            moth_user_paths::UnsafePath::Unverified => PRIVATE_FILE,
                        })
                    })?;
                    let bytes = read_private(&path, moth_core::INPUT_LIMIT).map_err(|reason| {
                        error(match reason.kind() {
                            io::ErrorKind::NotFound => MISSING,
                            io::ErrorKind::InvalidData => "Save the referenced JSON as UTF-8.",
                            io::ErrorKind::FileTooLarge => {
                                "Reduce the referenced JSON to at most 1 MiB."
                            }
                            _ => PRIVATE_FILE,
                        })
                    })?;
                    let mut input =
                        Input::new(bytes.into_bytes(), path.parent().ok_or(FILE_ERROR)?.into());
                    config::validate(&input.bytes).map_err(|reason| Error::ReferencedJson {
                        line: line(start),
                        reason,
                    })?;
                    if let Some((reference, context)) = path
                        .strip_prefix(&self.0)
                        .ok()
                        .and_then(Path::to_str)
                        .and_then(|key| base.migrated_contexts.get_key_value(key))
                    {
                        input.directory = std::ffi::OsString::from_vec(context.clone()).into();
                        if !input.directory.is_dir() {
                            return Err(Error::stage(
                                "The original working directory is unavailable. Restore it or replace the migrated file reference.",
                            ));
                        }
                        next.migrated_contexts
                            .insert(reference.clone(), context.clone());
                    }
                    input.source = Some(InputSource::Json);
                    input
                }
                (Some(url), Some(file)) => {
                    return Err(source_error(url.span().start.max(file.span().start)));
                }
                (None, None) => return Err(source_error(table_start)),
            };
            if let Some(address) = entry.tunnel_dns {
                input.tunnel_dns = address;
            }
            total = total.saturating_add(input.bytes.len());
            if total > LIMIT {
                return Err(Error::stage("Profiles exceed the 16 MiB limit."));
            }
            let mut profile = Profile::manual(name.clone(), input)?;
            let id = if let Some((id, old)) = previous.get(name.as_str()) {
                let changed = old.config != profile.config
                    || old.directory != profile.directory
                    || old.tunnel_dns != profile.tunnel_dns;
                profile.revision = old
                    .revision
                    .checked_add(u64::from(changed))
                    .ok_or(STORAGE)?;
                **id
            } else {
                Uuid::new_v4()
            };
            next.profiles.insert(id, profile);
        }
        let data = toml::to_string(&next).map_err(|_| STORAGE)?;
        let _lock = self.lock()?;
        if self.named()?.publication != base.publication {
            return Err(Error::ConcurrentEdit);
        }
        if let Some(original) = legacy
            && self.legacy_text()? != original
        {
            return Err(Error::ConcurrentEdit);
        }
        self.publish(SNAPSHOT, &data)?;
        if let Some(stage) = migration_stage {
            // Only files created for this migration are eligible. Keep the lock
            // until omissions are pruned so the next editor sees a stable set.
            for key in base.migrated_contexts.keys() {
                let path = self.0.join(key);
                if path.parent() == Some(stage) && !next.migrated_contexts.contains_key(key) {
                    let _ = fs::remove_file(path);
                }
            }
        }
        Ok(next)
    }
}

pub struct EditDraft {
    directory: tempfile::TempDir,
    base: NamedProfiles,
    legacy: Option<String>,
    sidecars: Option<tempfile::TempDir>,
}
impl EditDraft {
    pub fn path(&self) -> PathBuf {
        self.directory.path().join("profiles.toml")
    }
    pub fn apply(&mut self, store: &Store) -> Result<usize> {
        let text = read_private(&self.path(), LIMIT).map_err(|_| {
            Error::stage("Cannot read draft. Save a private UTF-8 file of at most 16 MiB.")
        })?;
        let saved = store.save_checked(
            &self.base,
            &text,
            self.legacy.as_deref(),
            self.sidecars.as_ref().map(|d| d.path()),
        )?;
        if let Some(sidecars) = self.sidecars.take()
            && !saved.migrated_contexts.is_empty()
        {
            // The published document now owns the referenced private JSON files.
            let _ = sidecars.keep();
        }
        Ok(saved.profiles.len())
    }
}
impl Store {
    pub fn edit_draft(&self) -> Result<EditDraft> {
        let lock = self.lock()?;
        let base = self.named()?;
        let directory = tempfile::Builder::new()
            .prefix(".edit-")
            .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700))
            .tempdir_in(&self.0)
            .map_err(|_| STORAGE)?;
        let mut draft = EditDraft {
            directory,
            base,
            sidecars: None,
            legacy: None,
        };
        if draft.base.publication.is_none() {
            draft.legacy = Some(self.legacy_text()?);
            let catalog = self.read()?;
            if !catalog.profiles.is_empty() || !catalog.sources.is_empty() {
                self.prepare_legacy(&mut draft, catalog)?;
            }
        }
        drop(lock);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(draft.path())
            .map_err(|_| STORAGE)?;
        file.write_all(draft.base.document.as_bytes())
            .map_err(|_| STORAGE)?;
        Ok(draft)
    }
}

impl Store {
    fn legacy_text(&self) -> Result<String> {
        match read_private(&self.0.join("catalog.toml"), LIMIT) {
            Ok(text) => Ok(text),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            Err(_) => Err(STORAGE),
        }
    }
    fn prepare_legacy(&self, draft: &mut EditDraft, catalog: Catalog) -> Result<()> {
        let mut document = Document::default();
        let files = tempfile::Builder::new()
            .prefix("imported-")
            .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700))
            .tempdir_in(&self.0)
            .map_err(|_| STORAGE)?;
        let mut managed = 0;
        for (index, (id, mut old)) in catalog.profiles.into_iter().enumerate() {
            let label = if validate_name(&old.name).is_ok() {
                old.name.as_str()
            } else {
                "Profile"
            };
            let mut name = label.to_owned();
            let mut suffix = 2;
            while document.profiles.contains_key(&name) {
                let ending = format!(" ({suffix})");
                let mut prefix = label.to_owned();
                while prefix.len() + ending.len() > 80 {
                    prefix.pop();
                }
                name = format!("{prefix}{ending}");
                suffix += 1;
            }
            let path = files.path().join(format!("profile-{}.json", index + 1));
            let reference = path
                .strip_prefix(&self.0)
                .map_err(|_| STORAGE)?
                .to_str()
                .ok_or(STORAGE)?
                .to_owned();
            let mut file = OpenOptions::new()
                .create_new(true)
                .write(true)
                .mode(0o600)
                .open(path)
                .map_err(|_| STORAGE)?;
            file.write_all(old.config.as_bytes())
                .and_then(|_| file.sync_all())
                .map_err(|_| STORAGE)?;
            draft
                .base
                .migrated_contexts
                .insert(reference.clone(), old.directory.clone());
            managed += usize::from(old.source.is_some());
            old.name = name.clone();
            draft.base.profiles.insert(id, old);
            document.profiles.insert(
                name,
                toml::Spanned::new(
                    0..0,
                    Entry {
                        tunnel_dns: None,
                        url: None,
                        file: Some(toml::Spanned::new(0..0, reference.into())),
                    },
                ),
            );
        }
        draft.base.document = format!(
            "# Review imported profiles before saving. {managed} subscription members become static files. {} provider definitions stay in the original catalog.\n{}",
            catalog.sources.len(),
            toml::to_string(&document).map_err(|_| STORAGE)?
        );
        draft.sidecars = Some(files);
        Ok(())
    }
}
