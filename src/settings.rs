use moth_tui::{Preferences, SessionField};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs::OpenOptions,
    io::{self, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::PathBuf,
};

const LIMIT: usize = 64 * 1024;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct File {
    connection: Connection,
    session: Session,
    keys: BTreeMap<String, String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Connection {
    link: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Session {
    fields: Option<Vec<String>>,
}

#[derive(Default)]
pub struct Settings {
    pub dashboard: Preferences,
    pub link: Option<String>,
}

impl Settings {
    pub fn load(explicit: Option<PathBuf>) -> Result<Self, Box<dyn std::error::Error>> {
        let is_explicit = explicit.is_some();
        let path = match explicit {
            Some(path) => path,
            None => moth_profiles::catalog::Store::directory()?.join("settings.toml"),
        };
        let file = match OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound && !is_explicit => {
                return Ok(Self::default());
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Err("Settings file is missing. Check the --settings path.".into());
            }
            Err(_) => return Err("Cannot open settings. Supply a regular settings file.".into()),
        };
        let metadata = file
            .metadata()
            .map_err(|_| "Cannot inspect settings file.")?;
        if !metadata.is_file() {
            return Err("Settings require a regular file.".into());
        }
        let mut text = String::new();
        file.take(LIMIT as u64 + 1)
            .read_to_string(&mut text)
            .map_err(|_| "Cannot read settings as UTF-8.")?;
        if text.len() > LIMIT {
            return Err("Settings exceed the 64 KiB limit.".into());
        }
        let parsed: File = toml::from_str(&text).map_err(|error| {
            let line = error
                .span()
                .and_then(|span| text.as_bytes().get(..span.start))
                .map(|prefix| 1 + prefix.iter().filter(|&&byte| byte == b'\n').count());
            line.map_or_else(
                || "Invalid settings TOML.".into(),
                |line| format!("Invalid settings TOML at line {line}."),
            )
        })?;
        if parsed.connection.link.is_some() {
            let absolute =
                std::path::absolute(&path).map_err(|_| "Cannot resolve the settings path.")?;
            if metadata.uid() != moth_user_paths::uid()
                || metadata.mode() & 0o077 != 0
                || moth_user_paths::private_path(absolute).is_err()
            {
                return Err("Settings with a connection link require an owner-only regular file in a trusted directory. Use chmod 600.".into());
            }
        }
        let fields = parsed
            .session
            .fields
            .map(|fields| {
                fields
                    .into_iter()
                    .map(|field| field.parse::<SessionField>())
                    .collect::<Result<_, _>>()
            })
            .transpose()
            .map_err(|_| "Invalid settings TOML in session.fields.")?;
        Ok(Self {
            dashboard: Preferences::new(fields, parsed.keys)?,
            link: parsed.connection.link,
        })
    }
}
