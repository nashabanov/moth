use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use moth_core::lifecycle::Phase;
use moth_profiles::catalog::Store;
use moth_transport::{
    client,
    ipc::{self, Error, Request, Status},
};
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Layout},
    widgets::{Block, List, ListItem, ListState, Paragraph, Wrap},
};
use std::{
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
type Profiles = Vec<(Uuid, String)>;
#[derive(Default)]
struct View {
    profiles: Profiles,
    selected: Option<Uuid>,
    status: Option<Status>,
    availability: String,
    notice: String,
    can_bootstrap: bool,
    initialized: bool,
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
            self.notice = "Selected profile is unavailable.".into();
        }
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
                    }
                }
                match profiles {
                    Ok(p) => self.catalog(p),
                    Err(e) => {
                        self.profiles.clear();
                        self.selected = None;
                        self.notice = e;
                    }
                }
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
    fn navigate(&mut self, step: isize) {
        if self.profiles.is_empty() {
            return;
        }
        let index = self.index().map_or(0, |i| {
            i.saturating_add_signed(step).min(self.profiles.len() - 1)
        });
        self.selected = Some(self.profiles[index].0);
    }
    fn draw(&self, f: &mut Frame, pending: bool, now_unix_ms: Option<u64>) {
        let [details, list, message, keys] = Layout::vertical([
            Constraint::Length(9),
            Constraint::Min(1),
            Constraint::Length(2),
            Constraint::Length(2),
        ])
        .areas(f.area());
        let body = match &self.status {
            None => self.availability.clone(),
            Some(s) => {
                let details = s
                    .observations
                    .unwrap_or_else(|| moth_core::observations::Observations {
                        check_progress: None,
                        ..Default::default()
                    })
                    .display_at(now_unix_ms);
                let profile = s
                    .profile
                    .map(|p| p.id.to_string())
                    .unwrap_or_else(|| "—".into());
                let ready = s
                    .ready_at_unix_ms
                    .map(|ms| ms.to_string())
                    .unwrap_or_else(|| "Unverified".into());
                let failure = s
                    .failure
                    .map(|v| format!("{v:?}"))
                    .unwrap_or_else(|| "None".into());
                format!(
                    "{:?}   generation {}   profile {profile}\nLocal ready: {ready}\n{details}\nFailure: {failure}   cleanup failed: {}",
                    s.phase, s.generation, s.cleanup_failed
                )
            }
        };
        f.render_widget(
            Paragraph::new(body)
                .block(Block::bordered().title("Session"))
                .wrap(Wrap { trim: true }),
            details,
        );
        let items = self
            .profiles
            .iter()
            .map(|(id, name)| ListItem::new(format!("{name}  {id}")));
        let mut selection = ListState::default().with_selected(self.index());
        f.render_stateful_widget(
            List::new(items)
                .block(Block::bordered().title("Profiles"))
                .highlight_symbol("> "),
            list,
            &mut selection,
        );
        f.render_widget(
            Paragraph::new(if pending {
                "Action pending"
            } else {
                &self.notice
            })
            .wrap(Wrap { trim: true }),
            message,
        );
        f.render_widget(
            Paragraph::new("↑/↓ Select   Enter Start/switch   d Stop   q Quit")
                .wrap(Wrap { trim: true }),
            keys,
        );
    }
}
enum Action {
    Refresh,
    Activate(Uuid, bool),
    Down,
}
enum Update {
    Refresh(Result<Status, Error>, Result<Profiles, String>),
    Action(Result<(), String>),
}
async fn request(action: Action, launch: fn() -> ipc::Result<()>) -> Update {
    if matches!(action, Action::Refresh) {
        let catalog = tokio::task::spawn_blocking(|| {
            let c = Store::discover()?.read()?;
            Ok::<_, moth_profiles::catalog::Error>(
                c.profiles.into_iter().map(|(id, p)| (id, p.name)).collect(),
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
            Action::Refresh => unreachable!(),
        };
        client::execute(command, launch)
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    .await;
    Update::Action(result)
}
pub async fn run(launch: fn() -> ipc::Result<()>) -> io::Result<()> {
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
        availability: "Loading".into(),
        ..Default::default()
    };
    let mut work = None;
    let mut acting = false;
    let mut redraw = true;
    let mut refresh = Instant::now();
    loop {
        if work
            .as_ref()
            .is_some_and(tokio::task::JoinHandle::is_finished)
        {
            redraw = true;
            let job: tokio::task::JoinHandle<Update> = work.take().unwrap();
            let update = job.await.map_err(io::Error::other)?;
            if matches!(update, Update::Action(_)) {
                acting = false;
                refresh = Instant::now();
            }
            view.apply(update);
        }
        if redraw {
            let now = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .ok()
                .and_then(|at| u64::try_from(at.as_millis()).ok());
            terminal.draw(|f| view.draw(f, acting, now))?;
            redraw = false;
        }
        let mut action = None;
        let event = if event::poll(Duration::ZERO)? {
            redraw = true;
            Some(event::read()?)
        } else {
            None
        };
        if let Some(Event::Key(key)) = event
            && key.kind == KeyEventKind::Press
        {
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => break,
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => break,
                KeyCode::Up => view.navigate(-1),
                KeyCode::Down => view.navigate(1),
                KeyCode::Char('d') if !acting && view.status.is_some() => {
                    action = Some(Action::Down)
                }
                KeyCode::Enter if !acting && let Some(id) = view.selected => {
                    match view.status.as_ref().map(|s| s.phase) {
                        Some(Phase::Connected) => action = Some(Action::Activate(id, true)),
                        Some(Phase::Disconnected | Phase::Failed) => {
                            action = Some(Action::Activate(id, false))
                        }
                        None if view.can_bootstrap => action = Some(Action::Activate(id, false)),
                        _ => view.notice = "Session unavailable or busy.".into(),
                    }
                }
                _ => {}
            }
        }
        if let Some(command) = action {
            if let Some(read) = work.take() {
                read.abort();
                let _ = read.await;
            }
            acting = true;
            work = Some(tokio::spawn(request(command, launch)));
        } else if work.is_none() && Instant::now() >= refresh {
            refresh = Instant::now() + Duration::from_secs(1);
            work = Some(tokio::spawn(request(Action::Refresh, launch)));
        }
        tokio::select! {_=term.recv()=>break,_=interrupt.recv()=>break,_=tokio::time::sleep(Duration::from_millis(50))=>{}}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use moth_core::{
        lifecycle::{Fault, Snapshot},
        observations::{Check, CheckOutcome, CheckProgress, Protocol},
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
    fn render_offline_failure_and_removed_selection() {
        let mut view = View {
            availability: "Daemon unavailable".into(),
            ..Default::default()
        };
        assert!(render(&view, 60).contains("Daemon unavailable"));
        let id = Uuid::new_v4();
        view.catalog(vec![(id, "Lab".into())]);
        view.catalog(vec![(Uuid::new_v4(), "Next".into())]);
        assert!(view.selected.is_none());
        assert!(render(&view, 60).contains("Selected profile is unavailable."));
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
        view.status = Some(status);
        assert!(render(&view, 80).contains("Timeout at 10 (90 ms ago)"));
        assert!(render(&view, 80).contains("Check progress: Unknown"));
        assert!(!render(&view, 80).contains("Some("));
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
            let mut view = View::default();
            view.status = Some(Status::observed(snapshot.clone()));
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

    #[test]
    fn uncertain_and_conflicting_actions_require_fresh_state() {
        for error in [Error::Lifecycle(Fault::Conflict), Error::OutcomeUnknown] {
            let mut view = View {
                status: Some(Status::from(Snapshot::default())),
                ..Default::default()
            };
            view.apply(Update::Action(Err(error.to_string())));
            assert!(view.status.is_none());
            assert!(!view.can_bootstrap);
            assert_eq!(view.notice, error.to_string());
            view.apply(Update::Refresh(Err(Error::InvalidFrame), Ok(vec![])));
            assert!(!view.can_bootstrap);
            assert!(view.availability.contains("incompatible"));
        }
    }
}
