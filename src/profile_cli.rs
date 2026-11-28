use clap::Subcommand;
use moth_profiles::catalog::{Error, Profile, Store};
use moth_xray::config;
use std::path::PathBuf;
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
        id: Uuid,
    },
}
impl Profiles {
    pub fn run(self) -> moth_profiles::catalog::Result<()> {
        let store = Store::discover()?;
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
                        moth_profiles::vless::parse(&secret()?)?
                    )?)?
                );
            }
            Self::List => {
                for (id, p) in store.read()?.profiles {
                    println!(
                        "{id}\t{}\t{}",
                        p.name,
                        p.source
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| "manual".into())
                    );
                }
            }
            Self::Remove { id } => store.update(|c| {
                if c.profiles.get(&id).is_some_and(|p| p.source.is_some()) {
                    return Err(Error::stage(
                        "Remove the subscription to remove its managed profiles.",
                    ));
                }
                c.profiles
                    .remove(&id)
                    .ok_or(Error::stage("Unknown profile ID."))?;
                Ok(())
            })?,
        }
        Ok(())
    }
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
            Self::List => {
                for (id, s) in store.read()?.sources {
                    println!("{id}\t{}", s.name);
                }
            }
            Self::Refresh { id } => {
                let (count, skipped) = subscription::refresh(&store, id)?;
                println!("{count} profiles, {skipped} unsupported entries skipped");
            }
            Self::Remove { id } => subscription::remove(&store, id)?,
        }
        Ok(())
    }
}
