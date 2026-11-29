use moth_profiles::catalog::Store;
use std::{
    env,
    io::{self, IsTerminal, Write},
    process::Command,
};

pub fn interactive() -> bool {
    io::stdin().is_terminal()
        && io::stdout().is_terminal()
        && env::var("TERM").is_ok_and(|term| !term.is_empty() && term != "dumb")
}

pub fn edit() -> Result<(), Box<dyn std::error::Error>> {
    let store = Store::discover()?;
    let mut draft = store.edit_draft()?;
    let editor = ["VISUAL", "EDITOR"]
        .into_iter()
        .filter_map(|key| env::var(key).ok())
        .find(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "vi".into());
    let argv =
        shlex::split(&editor).ok_or("Invalid editor command. Check VISUAL or EDITOR quoting.")?;
    let (program, args) = argv
        .split_first()
        .ok_or("Set VISUAL or EDITOR to an editor.")?;
    loop {
        let status = Command::new(program)
            .args(args)
            .arg(draft.path())
            .status()
            .map_err(|_| "Cannot start editor. Check VISUAL or EDITOR.")?;
        if !status.success() {
            return Err(
                "Editor exited unsuccessfully. Previous profiles are still available.".into(),
            );
        }
        match draft.apply(&store) {
            Ok(count) => {
                println!("Saved {count} profiles.");
                return Ok(());
            }
            Err(error) => {
                eprintln!("{error}");
                if error == moth_profiles::catalog::Error::ConcurrentEdit {
                    return Err(error.into());
                }
                eprint!("Reopen draft to correct it? [y/N] ");
                io::stderr().flush()?;
                let mut answer = String::new();
                io::stdin().read_line(&mut answer)?;
                if !answer.trim().eq_ignore_ascii_case("y") {
                    return Err("Draft discarded. Previous profiles are still available.".into());
                }
            }
        }
    }
}
