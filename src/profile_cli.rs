use crate::presentation::{ListRow, Output};
use clap::Subcommand;
use moth_profiles::catalog::{Error, Profile, Result, Store};
use moth_xray::config;
use std::{
    io::{self, IsTerminal, Write},
    path::PathBuf,
};
use uuid::Uuid;
#[derive(Subcommand)]
pub enum Profiles {
    Add {
        #[arg(long)]
        config: PathBuf,
        #[arg(long)]
        name: String,
    },
    Import {
        #[arg(long, required = true)]
        stdin: bool,
        #[arg(long)]
        name: String,
    },
    List,
    Remove {
        #[arg(required_unless_present = "pick")]
        id: Option<Uuid>,
        /// Select a saved profile in the terminal and confirm its removal.
        #[arg(long, conflicts_with = "id")]
        pick: bool,
    },
}
impl Profiles {
    pub fn run(self) -> Result<()> {
        let store = if matches!(self, Self::Remove { pick: true, .. }) {
            terminal_catalog()?
        } else {
            Store::discover()?
        };
        match self {
            Self::Add { config: path, name } => {
                let input =
                    config::read_input(&path).map_err(|_| moth_profiles::catalog::INVALID)?;
                println!("{}", store.add(Profile::manual(name, input)?)?);
            }
            Self::Import { name, .. } => {
                println!(
                    "{}",
                    store.add(Profile::manual(
                        name,
                        moth_profiles::share_link::parse(&secret()?)?
                    )?)?
                );
            }
            Self::List => list(store.read()?.profiles.into_iter().map(|(id, profile)| {
                ListRow {
                    label: profile.name,
                    id,
                    source: Some(
                        profile
                            .source
                            .map_or_else(|| "manual".into(), |id| id.to_string()),
                    ),
                }
            }))?,
            Self::Remove { id, .. } => {
                if let Some(id) = id {
                    store.remove_manual(id)?;
                } else if let Some(id) = pick_profile(&store, true)? {
                    store.remove_manual(id).map_err(picker_error)?;
                }
            }
        }
        Ok(())
    }
}
const PICK_IO: Error = Error::stage("Cannot read or write the profile picker terminal.");

fn terminal_catalog() -> Result<Store> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(Error::stage(
            "--pick requires an interactive terminal on stdin and stdout. Use a profile ID instead.",
        ));
    }
    Store::discover()
}

pub fn pick_input() -> Result<Option<moth_core::lifecycle::Input>> {
    let store = terminal_catalog()?;
    pick_profile(&store, false)?
        .map(|id| store.lookup(id).map_err(picker_error))
        .transpose()
}

fn picker_error(error: Error) -> Error {
    match error {
        Error::UnknownProfile => Error::stage("Selected profile is missing. Run --pick again."),
        _ => error,
    }
}

fn pick_profile(store: &Store, remove: bool) -> Result<Option<Uuid>> {
    let catalog = store.read()?;
    let rows: Vec<_> = catalog
        .profiles
        .into_iter()
        .map(|(id, profile)| {
            let source = match profile.source {
                Some(owner) => format!("subscription {} ({owner})", catalog.sources[&owner].name),
                None => "manual".into(),
            };
            (id, profile.name, source)
        })
        .collect();
    let mut out = io::stdout().lock();
    if rows.is_empty() {
        writeln!(
            out,
            "No saved profiles. Use moth profile add or moth profile import."
        )
        .map_err(|_| PICK_IO)?;
        return Ok(None);
    }
    for (index, (id, name, source)) in rows.iter().enumerate() {
        writeln!(out, "{}. {name}  {source}  {id}", index + 1).map_err(|_| PICK_IO)?;
    }
    let choice = prompt(&mut out, "Select a profile by number (Enter to cancel): ")?;
    if choice.is_empty() {
        return Ok(None);
    }
    let (id, name, _) = choice
        .parse::<usize>()
        .ok()
        .and_then(|index| index.checked_sub(1))
        .and_then(|index| rows.get(index))
        .ok_or(Error::stage("Choose a displayed profile number."))?;
    if remove {
        let confirmation = prompt(&mut out, &format!("Remove {name} ({id})? [y/N]: "))?;
        if !confirmation.eq_ignore_ascii_case("y") && !confirmation.eq_ignore_ascii_case("yes") {
            return Ok(None);
        }
    }
    Ok(Some(*id))
}

fn prompt(out: &mut impl Write, message: &str) -> Result<String> {
    write!(out, "{message}")
        .and_then(|_| out.flush())
        .map_err(|_| PICK_IO)?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer).map_err(|_| PICK_IO)?;
    Ok(answer.trim().to_owned())
}

fn secret() -> moth_profiles::catalog::Result<String> {
    use std::io::Read;
    let mut data = String::new();
    std::io::stdin()
        .take(8193)
        .read_to_string(&mut data)
        .map_err(|_| moth_profiles::catalog::INVALID)?;
    if data.len() > 8192 {
        return Err(moth_profiles::catalog::INVALID);
    }
    Ok(data.trim_end_matches(['\r', '\n']).to_owned())
}
#[derive(Subcommand)]
pub enum Subscriptions {
    Add {
        #[arg(long, required = true)]
        stdin: bool,
        #[arg(long)]
        name: String,
    },
    List,
    Refresh {
        id: Uuid,
    },
    Remove {
        id: Uuid,
    },
}
impl Subscriptions {
    pub fn run(self) -> moth_profiles::catalog::Result<()> {
        use moth_profiles::subscription;
        let store = Store::discover()?;
        match self {
            Self::Add { name, .. } => println!("{}", subscription::add(&store, name, &secret()?)?),
            Self::List => list(
                store
                    .read()?
                    .sources
                    .into_iter()
                    .map(|(id, source)| ListRow {
                        label: source.name,
                        id,
                        source: None,
                    }),
            )?,
            Self::Refresh { id } => {
                let (count, skipped) = subscription::refresh(&store, id)?;
                println!("{count} profiles, {skipped} unsupported entries skipped");
            }
            Self::Remove { id } => subscription::remove(&store, id)?,
        }
        Ok(())
    }
}

fn list(rows: impl Iterator<Item = ListRow>) -> moth_profiles::catalog::Result<()> {
    Output::stdout()
        .list(io::stdout().lock(), rows)
        .map_err(|_| Error::stage("Could not write the catalog list."))
}
