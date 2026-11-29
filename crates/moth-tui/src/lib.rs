mod activity;
pub mod ping;
mod preferences;
pub use preferences::{Preferences, SessionField};
mod session_panel;

use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use moth_core::lifecycle::{Phase, ProfileRef};
use moth_profiles::catalog::{Error as CatalogError, Store};
use moth_transport::{
    client,
    ipc::{self, Error, Request, Status},
};
use ping::{Measurement, Method, Probe};
use preferences::Binding;
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Layout},
    widgets::{Block, List, ListItem, ListState, Paragraph, Wrap},
};
use std::{
    collections::BTreeMap,
    io::{self, IsTerminal},
    time::{Duration, Instant, SystemTime},
};
use uuid::Uuid;

struct Screen;
impl Drop for Screen {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), cursor::Show, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}
type Profiles = Vec<(Uuid, String, u64)>;
type PingResults = BTreeMap<(Uuid, u64, &'static str), Result<Measurement, String>>;

struct OriginPrompt {
    profile: ProfileRef,
    origin: String,
}
struct RemovalPrompt {
    id: Uuid,
    name: String,
}
#[derive(Default)]
struct View {
    preferences: Preferences,
    profiles: Profiles,
    selected: Option<Uuid>,
    status: Option<Status>,
    availability: String,
    notice: String,
    can_bootstrap: bool,
    initialized: bool,
    ping_results: PingResults,
    origin_prompt: Option<OriginPrompt>,
    removal_prompt: Option<RemovalPrompt>,
}
impl View {
    fn catalog(&mut self, profiles: Profiles) {
        if !self.initialized {
            self.selected = profiles.first().map(|p| p.0);
            self.initialized = true;
        }
        if self
            .selected
            .is_some_and(|id| !profiles.iter().any(|p| p.0 == id))
        {
            self.selected = None;
            self.notice = "Selected profile is unavailable. Choose another profile.".into();
        }
        self.ping_results
            .retain(|(id, revision, _), _| profiles.iter().any(|p| p.0 == *id && p.2 == *revision));
        self.profiles = profiles;
    }
    fn apply(&mut self, update: Update) {
        match update {
            Update::Refresh(status, profiles) => {
                self.can_bootstrap = matches!(status, Err(Error::Unavailable));
                match status {
                    Ok(s) => self.status = Some(s),
                    Err(e) => {
                        self.status = None;
                        self.availability = e.to_string();
                        if e == Error::InvalidFrame {
                            self.availability
                                .push_str(" Use matching versions of the client and daemon.");
                        }
                    }
                }
                match profiles {
                    Ok(p) => self.catalog(p),
                    Err(e) => {
                        self.profiles.clear();
                        self.ping_results.clear();
                        self.selected = None;
                        self.notice = e;
                    }
                }
            }
            Update::PingStale(label) => {
                self.notice = format!(
                    "{label}: Profile changed during measurement. Choose a current profile."
                );
            }
            Update::Ping(profile, label, result) => {
                if self
                    .profiles
                    .iter()
                    .any(|p| p.0 == profile.id && p.2 == profile.revision)
                {
                    self.ping_results
                        .insert((profile.id, profile.revision, label), result);
                }
            }
            Update::Removal(id, result) => {
                if matches!(result, Ok(()) | Err(CatalogError::UnknownProfile)) {
                    self.profiles.retain(|profile| profile.0 != id);
                    self.ping_results
                        .retain(|(profile, _, _), _| *profile != id);
                    if self.selected == Some(id) {
                        self.selected = None;
                    }
                }
                self.notice = match result {
                    Ok(()) => "Profile removed.".into(),
                    Err(CatalogError::UnknownProfile) => {
                        "Selected profile is missing. Choose another profile.".into()
                    }
                    Err(error) => error.to_string(),
                };
            }
            Update::Action(result) => {
                self.notice = result.err().unwrap_or_default();
                self.status = None;
                self.can_bootstrap = false;
                self.availability = "Refreshing daemon state".into();
            }
        }
    }
    fn index(&self) -> Option<usize> {
        self.profiles
            .iter()
            .position(|p| Some(p.0) == self.selected)
    }
    fn selected_profile(&self) -> Option<ProfileRef> {
        let (id, _, revision) = self.profiles.get(self.index()?)?;
        Some(ProfileRef {
            id: *id,
            revision: *revision,
        })
    }
    fn navigate(&mut self, step: isize) {
        if self.profiles.is_empty() {
            return;
        }
        let index = self.index().map_or(0, |i| {
            i.saturating_add_signed(step).min(self.profiles.len() - 1)
        });
        self.selected = Some(self.profiles[index].0);
    }
    fn decide(&mut self, key: Option<KeyEvent>, acting: bool, refresh_due: bool) -> Decision {
        if let Some(key) = key.filter(|key| key.kind == KeyEventKind::Press) {
            if let Some(prompt) = self.origin_prompt.as_mut() {
                match key.code {
                    KeyCode::Esc => self.origin_prompt = None,
                    KeyCode::Enter => {
                        let prompt = self.origin_prompt.take().expect("open origin prompt");
                        return Decision::Submit(Action::Ping(
                            prompt.profile,
                            Method::Proxy(prompt.origin),
                        ));
                    }
                    KeyCode::Backspace => {
                        prompt.origin.pop();
                    }
                    KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        return Decision::Quit;
                    }
                    KeyCode::Char(c) if !c.is_control() && prompt.origin.len() < 1024 => {
                        prompt.origin.push(c)
                    }
                    _ => (),
                }
                return Decision::Wait;
            }
            if self.removal_prompt.is_some() {
                return match key.code {
                    KeyCode::Char('y' | 'Y')
                        if !acting
                            && !key
                                .modifiers
                                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                    {
                        let prompt = self.removal_prompt.take().expect("open removal prompt");
                        Decision::Submit(Action::Remove(prompt.id))
                    }
                    KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        Decision::Quit
                    }
                    KeyCode::Enter | KeyCode::Esc | KeyCode::Char('n' | 'N') => {
                        self.removal_prompt = None;
                        Decision::Wait
                    }
                    _ => Decision::Wait,
                };
            }
            match self.preferences.action(key) {
                Some(Binding::Remove) if !acting => {
                    if let Some((id, name, _)) =
                        self.index().and_then(|index| self.profiles.get(index))
                    {
                        self.removal_prompt = Some(RemovalPrompt {
                            id: *id,
                            name: name.clone(),
                        });
                    } else if self.profiles.is_empty() {
                        self.notice =
                            "No saved profiles. Use moth profile add or moth profile import."
                                .into();
                    } else {
                        self.notice = "Choose a profile to remove.".into();
                    }
                }
                Some(binding @ (Binding::PingTcp | Binding::PingIcmp | Binding::PingProxy))
                    if !acting && let Some(profile) = self.selected_profile() =>
                {
                    let method = match binding {
                        Binding::PingTcp => Method::Tcp,
                        Binding::PingIcmp => Method::Icmp,
                        _ => {
                            self.origin_prompt = Some(OriginPrompt {
                                profile,
                                origin: String::new(),
                            });
                            return Decision::Wait;
                        }
                    };
                    return Decision::Submit(Action::Ping(profile, method));
                }
                Some(Binding::Quit) => return Decision::Quit,
                Some(Binding::Up) => self.navigate(-1),
                Some(Binding::Down) => self.navigate(1),
                Some(Binding::Stop) if !acting && self.status.is_some() => {
                    return Decision::Submit(Action::Down);
                }
                Some(Binding::Activate) if !acting && let Some(id) = self.selected => {
                    let switch = match self.status.as_ref().map(|s| s.phase) {
                        Some(Phase::Connected) => Some(true),
                        Some(Phase::Disconnected | Phase::Failed) => Some(false),
                        None if self.can_bootstrap => Some(false),
                        _ => None,
                    };
                    if let Some(switch) = switch {
                        return Decision::Submit(Action::Activate(id, switch));
                    }
                    self.notice = "Session unavailable or busy.".into();
                }
                _ => {}
            }
        }
        if !acting && refresh_due {
            Decision::Submit(Action::Refresh)
        } else {
            Decision::Wait
        }
    }

    fn draw(&self, f: &mut Frame, pending: bool, now_unix_ms: Option<u64>) {
        let panel = session_panel::SessionPanel::new(
            self.status.as_ref(),
            &self.availability,
            now_unix_ms,
            &self.preferences.fields,
        );
        let legend = self.preferences.legend(f.area().width);
        let [details, list, message, keys] = Layout::vertical([
            Constraint::Length(panel.height(f.area().width)),
            Constraint::Min(1),
            Constraint::Length(4),
            Constraint::Length(legend.lines().count() as u16),
        ])
        .areas(f.area());
        f.render_widget(panel.widget(), details);
        let items = self
            .profiles
            .iter()
            .map(|(id, name, _)| ListItem::new(format!("{name}  {id}")));
        let mut selection = ListState::default().with_selected(self.index());
        f.render_stateful_widget(
            List::new(items)
                .block(Block::bordered().title("Profiles"))
                .highlight_symbol("> "),
            list,
            &mut selection,
        );
        let mut notices = if pending {
            "Action pending".to_owned()
        } else if let Some(prompt) = &self.removal_prompt {
            format!(
                "Remove {} ({})?\ny Confirm   Enter/Esc Cancel",
                prompt.name, prompt.id
            )
        } else if let Some(prompt) = &self.origin_prompt {
            format!(
                "HTTPS origin (Enter to submit, Esc to cancel): {}",
                prompt.origin
            )
        } else {
            self.notice.clone()
        };
        if self.removal_prompt.is_none()
            && let Some(profile) = self.selected_profile()
        {
            for ((id, revision, label), result) in &self.ping_results {
                if *id == profile.id && *revision == profile.revision {
                    use std::fmt::Write;
                    let text = match result {
                        Ok(result) => result.to_string(),
                        Err(error) => error.clone(),
                    };
                    if !notices.is_empty() {
                        notices.push('\n');
                    }
                    let _ = write!(notices, "{label} {text}");
                }
            }
        }
        f.render_widget(Paragraph::new(notices).wrap(Wrap { trim: true }), message);
        f.render_widget(Paragraph::new(legend).wrap(Wrap { trim: true }), keys);
    }
}
#[derive(Debug, PartialEq, Eq)]
enum Decision {
    Quit,
    Submit(Action),
    Wait,
}

#[derive(Debug, PartialEq, Eq)]
enum Action {
    Refresh,
    Activate(Uuid, bool),
    Remove(Uuid),
    Ping(ProfileRef, Method),
    Down,
}
enum Update {
    Refresh(Result<Status, Error>, Result<Profiles, String>),
    Action(Result<(), String>),
    Removal(Uuid, Result<(), CatalogError>),
    Ping(ProfileRef, &'static str, Result<Measurement, String>),
    PingStale(&'static str),
}
async fn request(
    action: Action,
    launch: fn() -> ipc::Result<()>,
    probe: Probe,
    cancel: Option<tokio::sync::oneshot::Receiver<()>>,
) -> Update {
    if let Action::Ping(profile, method) = action {
        let label = method.label();
        let input = match tokio::task::spawn_blocking(move || Store::discover()?.lookup(profile.id))
            .await
        {
            Ok(Ok(input)) if input.profile == Some(profile) => input,
            _ => return Update::PingStale(label),
        };
        let result = probe(input, method, cancel.expect("ping cancellation receiver")).await;
        let still_current = tokio::task::spawn_blocking(move || {
            let catalog = Store::discover()?.read()?;
            Ok::<_, moth_profiles::catalog::Error>(
                catalog
                    .profiles
                    .get(&profile.id)
                    .is_some_and(|p| p.revision == profile.revision),
            )
        })
        .await;
        return if matches!(still_current, Ok(Ok(true))) {
            Update::Ping(profile, label, result)
        } else {
            Update::PingStale(label)
        };
    }
    if let Action::Remove(id) = action {
        let result = tokio::task::spawn_blocking(move || Store::discover()?.remove_manual(id))
            .await
            .unwrap_or(Err(CatalogError::stage(
                "Cannot update the profile catalog.",
            )));
        return Update::Removal(id, result);
    }
    if matches!(action, Action::Refresh) {
        let catalog = tokio::task::spawn_blocking(|| {
            let c = Store::discover()?.read()?;
            Ok::<_, moth_profiles::catalog::Error>(
                c.profiles
                    .into_iter()
                    .map(|(id, p)| (id, p.name, p.revision))
                    .collect(),
            )
        });
        let (status, profiles) = tokio::join!(client::execute(Request::Observe, launch), catalog);
        return Update::Refresh(
            status,
            profiles
                .map_err(|_| "Cannot read catalog.".to_owned())
                .and_then(|p| p.map_err(|e| e.to_string())),
        );
    }
    let result = async {
        let command = match action {
            Action::Down => Request::Down,
            Action::Activate(id, switch) => {
                let input = tokio::task::spawn_blocking(move || Store::discover()?.lookup(id))
                    .await
                    .map_err(|_| "Cannot read catalog.".to_owned())?
                    .map_err(|e| e.to_string())?;
                if switch {
                    Request::Switch(input)
                } else {
                    Request::Up(input)
                }
            }
            Action::Refresh | Action::Ping(..) | Action::Remove(_) => unreachable!(),
        };
        client::execute(command, launch)
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    .await;
    Update::Action(result)
}
pub async fn run(
    launch: fn() -> ipc::Result<()>,
    probe: Probe,
    preferences: Preferences,
) -> io::Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(io::Error::other("An interactive terminal is required."));
    }
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let mut interrupt = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?;
    terminal::enable_raw_mode()?;
    let _screen = Screen;
    execute!(io::stdout(), EnterAlternateScreen, cursor::Hide)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    let mut view = View {
        preferences,
        availability: "Loading".into(),
        ..Default::default()
    };
    let mut work = None;
    let mut cancel_ping = None;
    let mut acting = false;
    let mut removing = false;
    let mut redraw = true;
    let mut refresh = Instant::now();
    let mut clock_tick = Instant::now();
    let result = async {
        loop {
            if work
                .as_ref()
                .is_some_and(tokio::task::JoinHandle::is_finished)
            {
                redraw = true;
                let job: tokio::task::JoinHandle<Update> = work.take().unwrap();
                let update = job.await.map_err(io::Error::other)?;
                if matches!(
                    update,
                    Update::Action(_)
                        | Update::Ping(..)
                        | Update::PingStale(_)
                        | Update::Removal(..)
                ) {
                    cancel_ping = None;
                    acting = false;
                    removing = false;
                    refresh = Instant::now();
                }
                view.apply(update);
            }
            // Activity and observation age can change while a request is pending.
            if redraw || Instant::now() >= clock_tick {
                clock_tick = Instant::now() + Duration::from_secs(1);
                let now = SystemTime::now()
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .ok()
                    .and_then(|at| u64::try_from(at.as_millis()).ok());
                terminal.draw(|f| view.draw(f, acting, now))?;
                redraw = false;
            }
            let key = if event::poll(Duration::ZERO)? {
                redraw = true;
                match event::read()? {
                    Event::Key(key) => Some(key),
                    _ => None,
                }
            } else {
                None
            };
            match view.decide(key, acting, work.is_none() && Instant::now() >= refresh) {
                Decision::Quit => break,
                Decision::Submit(Action::Refresh) => {
                    refresh = Instant::now() + Duration::from_secs(1);
                    work = Some(tokio::spawn(request(Action::Refresh, launch, probe, None)));
                }
                Decision::Submit(command) => {
                    if let Some(read) = work.take() {
                        read.abort();
                        let _ = read.await;
                    }
                    acting = true;
                    removing = matches!(command, Action::Remove(_));
                    let cancel = if matches!(command, Action::Ping(..)) {
                        let (stop, cancel) = tokio::sync::oneshot::channel();
                        cancel_ping = Some(stop);
                        Some(cancel)
                    } else {
                        None
                    };
                    work = Some(tokio::spawn(request(command, launch, probe, cancel)));
                }
                Decision::Wait => {}
            }
            tokio::select! {
                _ = term.recv() => break,
                _ = interrupt.recv() => break,
                _ = tokio::time::sleep(Duration::from_millis(50)) => {}
            }
        }
        Ok(())
    }
    .await;
    let wait_on_exit = removing || cancel_ping.is_some();
    if let Some(stop) = cancel_ping {
        let _ = stop.send(());
    }
    if wait_on_exit && let Some(job) = work {
        let _ = job.await;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use moth_core::{
        lifecycle::{Fault, Snapshot},
        observations::{Bytes, Check, CheckOutcome, CheckProgress, Protocol, Traffic},
    };
    use ratatui::backend::TestBackend;
    fn render(view: &View, width: u16) -> String {
        render_at(view, width, 100)
    }

    fn render_at(view: &View, width: u16, now: u64) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, 22)).unwrap();
        terminal.draw(|f| view.draw(f, false, Some(now))).unwrap();
        let buffer = terminal.backend().buffer();
        buffer
            .content
            .chunks(width as usize)
            .map(|row| row.iter().map(|c| c.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }
    #[test]
    fn render_older_observation_without_check_progress() {
        let mut status = Status::from(Snapshot {
            phase: Phase::Failed,
            cleanup_failed: true,
            failure: Some(Fault::Cleanup),
            ..Default::default()
        });
        status.observations = Some(moth_core::observations::Observations {
            check_progress: None,
            check: Some(Check {
                outcome: CheckOutcome::Timeout,
                observed_at_unix_ms: 10,
                elapsed_ms: None,
            }),
            ..Default::default()
        });
        let view = View {
            status: Some(status),
            ..Default::default()
        };
        let rendered = render(&view, 80);
        assert!(rendered.contains("Timeout at 10 (90 ms ago)"));
        assert!(rendered.contains("Check progress: Unknown"));
        assert!(rendered.contains("Cleanup failed. Retry shutdown using Stop."));
        assert!(rendered.contains("Outbound: Unknown"));
        assert!(!rendered.contains("Some("));
        render(&view, 12);
    }
    #[test]
    fn render_check_progress_separately_from_the_last_result_and_local_readiness() {
        for protocol in [Protocol::Socks5, Protocol::Http] {
            let mut snapshot = Snapshot {
                phase: Phase::Connected,
                ready_at: Some(Duration::from_millis(5)),
                ..Default::default()
            };
            snapshot.observations.protocol = Some(protocol);
            let mut view = View {
                status: Some(Status::observed(snapshot.clone())),
                ..Default::default()
            };
            let untested = render(&view, 100);
            assert!(untested.contains("Check: Untested"));
            assert!(untested.contains("Check progress: Idle"));

            let prior = Check {
                observed_at_unix_ms: 25,
                outcome: CheckOutcome::Reachable,
                elapsed_ms: Some(10),
            };
            snapshot.observations.check = Some(prior);
            snapshot.observations.check_progress = Some(CheckProgress::Checking);
            view.status = Some(Status::observed(snapshot.clone()));
            let pending = render(&view, 100);
            assert!(pending.contains("Local ready: 5"));
            assert!(pending.contains("Reachable at 25 (10 ms elapsed) (75 ms ago)"));
            assert!(pending.contains("Check progress: Checking"));
            let skew = render_at(&view, 100, 20);
            assert!(skew.contains("Reachable at 25 (10 ms elapsed)"));
            assert!(!skew.contains("ms ago"));
            assert_eq!(
                view.status.unwrap().observations.unwrap().check,
                Some(prior)
            );
        }
    }

    fn press(view: &mut View, code: KeyCode, acting: bool, refresh_due: bool) -> Decision {
        view.decide(
            Some(KeyEvent::new(code, KeyModifiers::NONE)),
            acting,
            refresh_due,
        )
    }

    #[test]
    fn removal_prompt_requires_confirmation_for_the_original_selection() {
        let first = (Uuid::from_u128(1), "Duplicate".into(), 1);
        let second = (Uuid::from_u128(2), "Duplicate".into(), 1);
        let mut view = View::default();
        view.catalog(vec![first.clone(), second.clone()]);
        let remove = KeyCode::Char('x');

        assert_eq!(press(&mut view, remove, true, false), Decision::Wait);
        assert!(!render(&view, 100).contains("Remove Duplicate"));
        press(&mut view, KeyCode::Char('p'), false, false);
        press(&mut view, remove, false, false);
        assert!(render(&view, 100).contains("Esc to cancel): x"));
        press(&mut view, KeyCode::Esc, false, false);

        assert_eq!(press(&mut view, remove, false, false), Decision::Wait);
        let modal = render(&view, 100);
        assert!(modal.contains("Remove Duplicate"));
        assert!(modal.contains(&first.0.to_string()));
        assert_eq!(
            press(&mut view, KeyCode::Enter, false, false),
            Decision::Wait
        );
        assert!(!render(&view, 100).contains("Remove Duplicate"));

        press(&mut view, remove, false, false);
        view.catalog(vec![second]);
        press(&mut view, KeyCode::Down, false, false);
        let decision = press(&mut view, KeyCode::Char('y'), false, false);
        assert_eq!(decision, Decision::Submit(Action::Remove(first.0)));
        assert_eq!(view.selected, None);
    }

    #[test]
    fn ping_actions_keep_results_with_the_profile_revision() {
        let id = Uuid::from_u128(1);
        let profile = ProfileRef { id, revision: 4 };
        let mut view = View::default();
        view.catalog(vec![
            (id, "Lab".into(), 4),
            (Uuid::from_u128(2), "Office".into(), 1),
        ]);
        for (key, method) in [('t', Method::Tcp), ('i', Method::Icmp)] {
            assert_eq!(
                press(&mut view, KeyCode::Char(key), false, false),
                Decision::Submit(Action::Ping(profile, method))
            );
            assert_eq!(
                press(&mut view, KeyCode::Char(key), true, false),
                Decision::Wait
            );
        }
        assert_eq!(
            press(&mut view, KeyCode::Char('p'), false, false),
            Decision::Wait
        );
        for c in "https://localhost".chars() {
            assert_eq!(
                press(&mut view, KeyCode::Char(c), false, false),
                Decision::Wait
            );
        }
        assert_eq!(
            press(&mut view, KeyCode::Enter, false, false),
            Decision::Submit(Action::Ping(
                profile,
                Method::Proxy("https://localhost".into())
            ))
        );
        press(&mut view, KeyCode::Down, true, false);
        let measurement = Ok(Measurement {
            elapsed_ms: 3,
            observed_at_unix_ms: 10,
        });
        view.apply(Update::Ping(profile, "TCP", measurement.clone()));
        assert!(!render(&view, 100).contains("TCP 3 ms at 10"));
        press(&mut view, KeyCode::Up, false, false);
        assert!(render(&view, 100).contains("TCP 3 ms at 10"));
        view.catalog(vec![(id, "Lab".into(), 5)]);
        view.apply(Update::Ping(profile, "TCP", measurement));
        assert!(!render(&view, 100).contains("TCP 3 ms at 10"));
    }

    #[test]
    fn selected_id_survives_reorder_and_removal_requires_new_selection() {
        let alpha = (Uuid::from_u128(1), "Alpha".into(), 1);
        let beta = (Uuid::from_u128(2), "Beta".into(), 1);
        let snapshot = Snapshot {
            phase: Phase::Connected,
            ..Default::default()
        };
        let mut view = View::default();
        view.apply(Update::Refresh(
            Ok(Status::from(snapshot.clone())),
            Ok(vec![alpha.clone(), beta.clone()]),
        ));
        assert_eq!(
            press(&mut view, KeyCode::Down, false, false),
            Decision::Wait
        );
        view.apply(Update::Refresh(
            Ok(Status::from(snapshot.clone())),
            Ok(vec![beta.clone(), alpha.clone()]),
        ));
        assert_eq!(
            press(&mut view, KeyCode::Enter, false, false),
            Decision::Submit(Action::Activate(beta.0, true))
        );
        view.apply(Update::Refresh(
            Ok(Status::from(snapshot)),
            Ok(vec![alpha.clone()]),
        ));
        assert_eq!(
            press(&mut view, KeyCode::Enter, false, false),
            Decision::Wait
        );
        assert_eq!(press(&mut view, KeyCode::Up, false, false), Decision::Wait);
        assert_eq!(
            press(&mut view, KeyCode::Enter, false, false),
            Decision::Submit(Action::Activate(alpha.0, true))
        );
    }

    #[test]
    fn enter_and_down_follow_the_latest_observed_phase() {
        let id = Uuid::from_u128(1);
        for (observation, enter, down) in [
            (
                Ok(Phase::Disconnected),
                Some(Action::Activate(id, false)),
                Some(Action::Down),
            ),
            (
                Ok(Phase::Failed),
                Some(Action::Activate(id, false)),
                Some(Action::Down),
            ),
            (
                Ok(Phase::Connected),
                Some(Action::Activate(id, true)),
                Some(Action::Down),
            ),
            (Ok(Phase::Connecting), None, Some(Action::Down)),
            (Ok(Phase::Disconnecting), None, Some(Action::Down)),
            (
                Err(Error::Unavailable),
                Some(Action::Activate(id, false)),
                None,
            ),
            (Err(Error::InvalidFrame), None, None),
            (Err(Error::Busy), None, None),
            (Err(Error::EndpointOccupied), None, None),
        ] {
            let mut view = View::default();
            let status = observation.map(|phase| {
                Status::from(Snapshot {
                    phase,
                    ..Default::default()
                })
            });
            view.apply(Update::Refresh(status, Ok(vec![(id, "Lab".into(), 1)])));
            assert_eq!(
                press(&mut view, KeyCode::Enter, false, false),
                enter.map_or(Decision::Wait, Decision::Submit),
                "{observation:?}"
            );
            assert_eq!(
                press(&mut view, KeyCode::Char('d'), false, false),
                down.map_or(Decision::Wait, Decision::Submit),
                "{observation:?}"
            );
        }
    }

    #[test]
    fn uncertain_and_conflicting_actions_require_fresh_state() {
        let id = Uuid::from_u128(1);
        let profiles = vec![(id, "Lab".into(), 1)];
        let down = KeyCode::Char('d');
        let quit = KeyCode::Char('q');
        let refresh = Decision::Submit(Action::Refresh);
        for error in [Error::Lifecycle(Fault::Conflict), Error::OutcomeUnknown] {
            let mut view = View::default();
            assert_eq!(view.decide(None, false, true), refresh);
            view.apply(Update::Refresh(
                Ok(Status::from(Snapshot::default())),
                Ok(profiles.clone()),
            ));
            assert_eq!(press(&mut view, KeyCode::Down, false, true), refresh);
            assert_eq!(
                press(&mut view, KeyCode::Enter, false, true),
                Decision::Submit(Action::Activate(id, false))
            );
            for key in [KeyCode::Enter, down, KeyCode::Enter, down] {
                assert_eq!(press(&mut view, key, true, false), Decision::Wait);
            }
            assert_eq!(press(&mut view, quit, true, false), Decision::Quit);

            view.apply(Update::Action(Err(error.to_string())));
            assert_eq!(view.notice, error.to_string());
            assert_eq!(press(&mut view, down, false, true), refresh);
            assert_eq!(
                press(&mut view, KeyCode::Enter, false, false),
                Decision::Wait
            );
            view.apply(Update::Refresh(
                Ok(Status::from(Snapshot {
                    phase: Phase::Connected,
                    ..Default::default()
                })),
                Ok(profiles.clone()),
            ));
            assert_eq!(view.decide(None, false, true), refresh);
            assert_eq!(
                press(&mut view, down, false, false),
                Decision::Submit(Action::Down)
            );
            assert_eq!(press(&mut view, down, true, false), Decision::Wait);
            assert_eq!(press(&mut view, quit, true, false), Decision::Quit);
        }
    }

    #[test]
    fn render_timestamped_traffic_distinguishes_missing_counts_from_zero() {
        let mut snapshot = Snapshot {
            phase: Phase::Connected,
            ready_at: Some(Duration::from_millis(5)),
            ..Default::default()
        };
        snapshot.observations.check = Some(Check {
            observed_at_unix_ms: 25,
            outcome: CheckOutcome::Connection,
            elapsed_ms: None,
        });
        for (bytes, discontinuity, expected) in [
            (
                Some(Bytes {
                    received: 0,
                    sent: 0,
                }),
                false,
                "RX 0 B   TX 0 B at 40",
            ),
            (None, true, "Unavailable at 40 (discontinuity)"),
        ] {
            snapshot.observations.traffic = Some(Traffic {
                observed_at_unix_ms: 40,
                bytes,
                discontinuity,
            });
            let view = View {
                status: Some(Status::observed(snapshot.clone())),
                ..Default::default()
            };
            let rendered = render_at(&view, 100, 100);
            assert!(rendered.contains("Local ready: 5"));
            assert!(rendered.contains("Check: Connection at 25 (75 ms ago)"));
            assert!(rendered.contains(&format!("Traffic: {expected}")));
        }
    }

    #[test]
    fn render_guidance_for_unavailable_incompatible_and_stale_selection() {
        let mut view = View::default();
        let alpha = (Uuid::from_u128(1), "Alpha".into(), 1);
        let beta = (Uuid::from_u128(2), "Beta".into(), 1);
        view.apply(Update::Refresh(
            Err(Error::Unavailable),
            Ok(vec![alpha.clone(), beta.clone()]),
        ));
        assert!(render(&view, 100).contains("Daemon unavailable. Start a session with moth up."));
        view.apply(Update::Refresh(Err(Error::InvalidFrame), Ok(vec![beta])));
        assert!(render(&view, 100).contains("Invalid or incompatible daemon protocol."));
        assert!(render(&view, 100).contains("Use matching versions of the client and daemon."));
        assert!(
            render(&view, 100).contains("Selected profile is unavailable. Choose another profile.")
        );
    }
}
