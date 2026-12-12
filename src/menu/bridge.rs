use super::Model;
use moth_core::lifecycle::ProfileRef;
use moth_profiles::catalog::{NamedProfiles, Store};
use moth_transport::{
    client,
    ipc::{Error, Request},
};
use serde::Deserialize;
use std::io::Write;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, BufReader},
    task::JoinHandle,
};

const INVALID: &str = "Invalid menu request. Reopen Moth.";
const CHANGED: &str = "Profiles changed. Select again.";
const CHECK: &str = "Action failed. Check moth status before retrying.";

#[derive(Deserialize)]
struct Message {
    version: u8,
    #[serde(flatten)]
    action: Action,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    Refresh,
    Activate { profile: ProfileRef },
    Down,
}

fn catalog() -> Option<NamedProfiles> {
    Store::discover().and_then(|store| store.named()).ok()
}
fn request(action: Action, saved: Option<&NamedProfiles>) -> Result<Option<Request>, &'static str> {
    match action {
        Action::Refresh => Ok(None),
        Action::Down => Ok(Some(Request::Down)),
        Action::Activate { profile } => {
            let saved = saved.ok_or("Cannot read profiles. Check moth edit.")?;
            let (name, _) = saved
                .rows()
                .into_iter()
                .find(|(_, p)| *p == profile)
                .ok_or(CHANGED)?;
            let input = saved.resolve(&name).map_err(|_| CHANGED)?;
            if input.profile != Some(profile) {
                return Err(CHANGED);
            }
            Ok(Some(Request::Activate(input)))
        }
    }
}

pub(crate) async fn run() -> Result<(), String> {
    let mut reader = BufReader::new(tokio::io::stdin());
    let mut model = Model::default();
    let mut pending: Option<JoinHandle<Option<&'static str>>> = None;
    let mut notice = None;
    loop {
        let mut line = Vec::new();
        if (&mut reader)
            .take(1025)
            .read_until(b'\n', &mut line)
            .await
            .map_err(|_| INVALID)?
            == 0
        {
            break;
        }
        if line.len() > 1024 || line.last() != Some(&b'\n') {
            return Err(INVALID.into());
        }
        let message: Message = serde_json::from_slice(&line).map_err(|_| INVALID)?;
        if message.version != 1 {
            return Err(INVALID.into());
        }
        let saved = catalog();
        if pending.as_ref().is_some_and(|job| job.is_finished()) {
            notice = pending.take().unwrap().await.unwrap_or(Some(CHECK));
        }
        if pending.is_none() {
            match request(message.action, saved.as_ref()) {
                Ok(Some(req)) => {
                    notice = None;
                    pending = Some(tokio::spawn(async move {
                        client::execute(req, crate::launcher::bootstrap)
                            .await
                            .err()
                            .map(|error| match error {
                                Error::OutcomeUnknown | Error::StartOutcomeUnknown => {
                                    "Outcome unknown. Check moth status before retrying."
                                }
                                Error::Busy => "Moth is busy. Check moth status.",
                                Error::Lifecycle(fault) => fault.guidance(),
                                _ => CHECK,
                            })
                    }));
                }
                Err(reason) => notice = Some(reason),
                Ok(None) => (),
            }
        }
        let status = client::existing_menu().await;
        let reason = match status {
            Err(Error::InvalidFrame) => {
                Some("Incompatible daemon. Restart it with the current Moth CLI.")
            }
            Err(_) => None,
            _ => notice,
        };
        let mut view = model.render(
            status.as_ref().map(Option::as_ref).map_err(|_| ()),
            saved.map(|s| s.rows()),
            reason,
        );
        view.busy = pending.is_some();
        let mut data = serde_json::to_vec(&view).map_err(|_| INVALID)?;
        if data.len() > 4 * 1024 * 1024 {
            return Err("Menu data exceeds the display limit.".into());
        }
        data.push(b'\n');
        if std::io::stdout().lock().write_all(&data).is_err() {
            break;
        }
    }
    if let Some(job) = pending {
        job.abort();
    }
    Ok(())
}
