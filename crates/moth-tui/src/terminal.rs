mod inline;
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use moth_core::{
    lifecycle::{Input, Phase, ProfileRef},
    observations::{CheckOutcome, VERIFY_URL},
};
use moth_profiles::catalog::Store;
use moth_transport::{
    client,
    ipc::{self, Request, Status, Verification},
};
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{List, ListState, Paragraph, Wrap},
};
use std::{
    io,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::task::JoinSet;
use uuid::Uuid;

type Row = (String, ProfileRef);
type Launcher = fn() -> ipc::Result<()>;
pub type ClientResult<T> = Result<T, String>;
pub type SavedChecks = Vec<(ProfileRef, CheckOutcome, u64)>;
pub struct Services {
    pub launch: Launcher,
    pub edit: fn() -> ClientResult<()>,
    pub logs: fn(Option<&str>) -> ClientResult<String>,
    pub checks: fn() -> ClientResult<SavedChecks>,
}
#[derive(Default)]
pub struct Selection {
    all: Vec<Row>,
    visible: Vec<Row>,
    cursor: Option<ProfileRef>,
    query: String,
    initialized: bool,
}
impl Selection {
    pub fn selected(&self) -> Option<&Row> {
        self.visible.iter().find(|(_, p)| Some(*p) == self.cursor)
    }
    fn rebuild(&mut self) {
        let needle = self.query.to_lowercase();
        self.visible = self
            .all
            .iter()
            .filter(|(n, _)| n.to_lowercase().contains(&needle))
            .cloned()
            .collect();
    }
    pub fn refresh(&mut self, rows: Vec<Row>) {
        self.all = rows;
        self.rebuild();
        if !self.initialized && !self.visible.is_empty() {
            self.cursor = self.visible.first().map(|r| r.1);
            self.initialized = true;
        }
        if self.selected().is_none() {
            self.cursor = None;
        }
    }
    pub fn filter(&mut self, query: String) {
        self.query = query;
        self.rebuild();
        if self.selected().is_none() {
            self.cursor = self.visible.first().map(|r| r.1);
        }
    }
    pub fn navigate(&mut self, delta: isize) {
        if self.visible.is_empty() {
            return;
        }
        let pos = self
            .visible
            .iter()
            .position(|r| Some(r.1) == self.cursor)
            .map_or(0, |i| {
                i.saturating_add_signed(delta).min(self.visible.len() - 1)
            });
        self.cursor = Some(self.visible[pos].1);
    }
}
pub fn summary(status: &Status) -> String {
    let name = status.name.as_deref().unwrap_or("session");
    match status.phase {
        Phase::Connected => match &status.endpoint {
            Some(endpoint) => format!("Connected to {name} at {endpoint}"),
            None => format!("Connected to {name}"),
        },
        Phase::Connecting => format!("Connecting to {name}"),
        Phase::Disconnecting => format!("Disconnecting {name}"),
        Phase::Disconnected => "Disconnected".into(),
        Phase::Failed => format!(
            "{name} failed. {}",
            status
                .failure
                .map_or("Inspect moth logs.", |f| f.guidance())
        ),
    }
}
pub fn verification_summary(info: &Verification) -> String {
    let outcome = info
        .failure
        .map(|f| f.guidance())
        .or_else(|| info.outcome.map(|o| o.description()))
        .unwrap_or("Checking");
    let age = info
        .completed_at_ms
        .map(age)
        .unwrap_or_else(|| "in progress".into());
    format!(
        "{} · {outcome} · {VERIFY_URL} · {} ms total · {age}",
        info.name, info.elapsed_ms
    )
}
fn age(time: u64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis() as u64);
    match now
        .and_then(|now| now.checked_sub(time))
        .map(|ms| ms / 1000)
    {
        Some(0) => "just now".into(),
        Some(s @ 1..60) => format!("{s}s ago"),
        Some(s @ 60..3600) => format!("{}m ago", s / 60),
        Some(s @ 3600..86400) => format!("{}h ago", s / 3600),
        Some(s) => format!("{}d ago", s / 86400),
        None => "time unknown".into(),
    }
}

pub enum Mode {
    Dashboard,
    Connect,
    Verify,
}
pub enum Exit {
    Closed,
    Cancelled,
    Chosen(Input),
}
struct Screen {
    terminal: Terminal<CrosstermBackend<io::Stdout>>,
}
impl Screen {
    fn open() -> io::Result<Self> {
        let terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
        let screen = Self { terminal };
        terminal::enable_raw_mode()?;
        execute!(io::stdout(), EnterAlternateScreen, cursor::Hide)?;
        Ok(screen)
    }
}
impl Drop for Screen {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), cursor::Show, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}

#[derive(Default)]
struct View {
    list: Selection,
    status: Option<Status>,
    offline: String,
    monochrome: bool,
    profiles_loaded: bool,
    notice: String,
    searching: bool,
    logs: Option<String>,
    scroll: u16,
    busy: bool,
    stopping: bool,
    ping: Option<Uuid>,
    checks: SavedChecks,
}
fn clipped(text: &str, width: usize) -> String {
    let span = Span::raw(text);
    if span.width() <= width {
        return text.to_owned();
    }
    let mut result = String::new();
    let mut used = 0;
    for cluster in span.styled_graphemes(Style::default()) {
        used += Span::raw(cluster.symbol).width();
        if used >= width {
            break;
        }
        result.push_str(cluster.symbol);
    }
    result.push('…');
    result
}

fn shortcuts(hints: &str, width: usize) -> Text<'_> {
    let mut lines = vec![];
    let mut line = Line::default();
    for group in hints.split("   ") {
        if line.width() > 0 {
            if line.width() + 3 + Span::raw(group).width() > width {
                lines.push(std::mem::take(&mut line));
            } else {
                line.push_span("   ");
            }
        }
        let key = if group.starts_with("↑/↓ j/k") {
            "↑/↓ j/k"
        } else if group == "moth tunnel down" {
            group
        } else {
            group.split_once(' ').map_or(group, |(key, _)| key)
        };
        line.push_span(Span::styled(key, Modifier::BOLD));
        line.push_span(&group[key.len()..]);
    }
    lines.push(line);
    Text::from(lines)
}

impl View {
    fn tone(&self, color: Color) -> Style {
        if self.monochrome {
            Style::default()
        } else {
            Style::default().fg(color)
        }
    }

    fn profile_line(
        &self,
        name: &str,
        pin: ProfileRef,
        active: Option<ProfileRef>,
        width: usize,
    ) -> Line<'static> {
        let marker = match active {
            Some(a) if a == pin => "[active]",
            Some(a) if a.id == pin.id => "[active · edited]",
            _ => "",
        };
        let check = self.checks.iter().find(|(r, ..)| *r == pin);
        let (label, style) = match check {
            Some((_, CheckOutcome::Reachable, ..)) => ("Passed", self.tone(Color::Green)),
            Some(_) => ("Failed", self.tone(Color::Red)),
            None if self.list.cursor == Some(pin) => ("Unchecked", Style::default()),
            None => ("Unchecked", Modifier::DIM.into()),
        };
        // Reserve two cells for the cursor. Keep the revision marker before secondary data.
        let details = match width {
            60.. => 33,
            48.. => 21,
            36.. => 11,
            _ => 0,
        };
        let name_width = width
            .saturating_sub(2 + details + (Span::raw(marker).width() + 2).max(10))
            .clamp(4, 32);
        let name = clipped(name, name_width);
        let padding = name_width - Span::raw(&name).width();
        let mut line = Line::from(name);
        line.push_span(" ".repeat(padding + 2));
        if !marker.is_empty() {
            line.push_span(Span::styled(
                marker,
                self.tone(if active == Some(pin) {
                    Color::Green
                } else {
                    Color::Yellow
                }),
            ));
        }
        if details == 0 {
            return line;
        }
        line.push_span(" ".repeat(10usize.saturating_sub(Span::raw(marker).width()).max(2)));
        line.push_span(Span::styled(label, style));
        if let Some((_, outcome, ts)) = check {
            if width >= 60 {
                // History records seconds. Never attach a previous success to a
                // failure, a different revision or a later history entry.
                let ms = self
                    .status
                    .as_ref()
                    .and_then(|s| s.menu.as_ref())
                    .filter(|_| *outcome == CheckOutcome::Reachable)
                    .and_then(|data| {
                        data.measurements
                            .iter()
                            .find(|m| m.profile == pin && m.completed_at_ms / 1000 == ts / 1000)
                    })
                    .map(|m| format!("{} ms", m.elapsed_ms))
                    .unwrap_or_default();
                line.push_span(format!("  {ms:>10}"));
            }
            if width >= 48 {
                line.push_span(Span::styled(format!("  {}", age(*ts)), Modifier::DIM));
            }
        }
        line
    }

    fn tunnel(&self) -> bool {
        self.status.as_ref().is_some_and(|s| s.tunnel)
    }

    fn draw(&self, frame: &mut Frame, mode: &Mode) {
        let area = frame.area();
        let mut header = self
            .status
            .as_ref()
            .map(summary)
            .unwrap_or_else(|| self.offline.clone());
        if let Some(status) = self.status.as_ref().filter(|s| s.phase == Phase::Connected)
            && let Some(endpoint) = status.endpoint.as_deref()
        {
            let title = clipped(
                &format!(
                    "Connected to {}",
                    status.name.as_deref().unwrap_or("session")
                ),
                usize::from(area.width),
            );
            header = format!("{title}\n{endpoint}");
        }
        if self.profiles_loaded
            && let Some(pin) = self
                .status
                .as_ref()
                .filter(|s| s.phase == Phase::Connected)
                .and_then(|s| s.profile)
            && !self.list.all.iter().any(|(_, p)| p.id == pin.id)
        {
            header.push_str("\nremoved from profiles");
        }
        if !self.tunnel() && self.status.as_ref().is_some_and(|s| s.cleanup_failed) {
            header.push_str(" · Retry disconnect");
        }
        if self.status.as_ref().is_some_and(|s| s.history_unavailable) {
            header.push_str(" · History incomplete");
        }
        if area.height < 6 || area.width < 18 {
            let parts = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).split(area);
            frame.render_widget(Paragraph::new(header), parts[0]);
            frame.render_widget(
                Paragraph::new(if self.tunnel() && matches!(mode, Mode::Dashboard) {
                    "q Quit"
                } else if matches!(mode, Mode::Dashboard) {
                    "d Stop q Quit"
                } else {
                    "Esc Cancel"
                }),
                parts[1],
            );
            return;
        }
        let hints = if self.tunnel() && matches!(mode, Mode::Dashboard) {
            if self.logs.is_some() || self.searching {
                "moth tunnel down   Esc Back"
            } else {
                "moth tunnel down   l Logs   q Quit"
            }
        } else if self.logs.is_some() {
            "↑/↓ Scroll   Esc Back   Ctrl-D Disconnect"
        } else if self.searching && !matches!(mode, Mode::Dashboard) {
            "Enter Apply   Esc Back"
        } else if self.searching {
            "Enter Apply   Esc Back   Ctrl-D Disconnect"
        } else if !matches!(mode, Mode::Dashboard) {
            "↑/↓ j/k Move   / Search   Enter Confirm   Esc Cancel"
        } else if self.all_empty() {
            "e Edit profiles   l Logs   d Disconnect   q Quit"
        } else if self.ping.is_some() {
            "Esc Cancel check   d Disconnect   l Logs   q Quit"
        } else if area.width < 36 && !self.busy {
            "Enter Connect   p Verify   d Stop   q Quit"
        } else if self.busy {
            "d Disconnect   l Logs   q Quit"
        } else {
            "↑/↓ j/k Move   / Search   Enter Connect   e Edit   p Verify   l Logs   d Disconnect   q Quit"
        };
        let context = if self.searching {
            format!("Search: {}", self.list.query)
        } else if let Some(name) = self.status.as_ref().and_then(|s| s.switching_to.as_ref()) {
            format!("Switching to {name}…")
        } else if let Some(v) = self
            .status
            .as_ref()
            .and_then(|s| s.verification.as_ref())
            .filter(|v| v.completed_at_ms.is_none())
        {
            format!("Checking {} through {VERIFY_URL}", v.name)
        } else {
            match mode {
                Mode::Verify if self.notice.is_empty() => "Choose a profile to verify".into(),
                _ => self.notice.clone(),
            }
        };
        let tone = match self.status.as_ref().map(|s| s.phase) {
            Some(Phase::Connected) => self.tone(Color::Green),
            Some(Phase::Failed) => self.tone(Color::Red),
            Some(Phase::Disconnected) => Style::default(),
            _ => self.tone(Color::Yellow),
        };
        let header = Text::from(
            header
                .lines()
                .enumerate()
                .map(|(i, line)| {
                    if i == 0 {
                        Line::styled(line, tone.add_modifier(Modifier::BOLD))
                    } else if let Some((endpoint, warning)) = self
                        .status
                        .as_ref()
                        .and_then(|s| s.endpoint.as_deref())
                        .and_then(|e| line.strip_prefix(e).map(|rest| (e, rest)))
                    {
                        Line::from(vec![
                            Span::styled(endpoint, Modifier::DIM),
                            Span::styled(warning, self.tone(Color::Yellow)),
                        ])
                    } else {
                        Line::styled(line, self.tone(Color::Yellow))
                    }
                })
                .collect::<Vec<_>>(),
        );
        let header = Paragraph::new(header).wrap(Wrap { trim: true });
        let pending = self.status.as_ref().is_some_and(|s| {
            s.switching_to.is_some()
                || s.verification
                    .as_ref()
                    .is_some_and(|v| v.completed_at_ms.is_none())
        });
        let mut context = Paragraph::new(context).wrap(Wrap { trim: true });
        if pending && !self.searching {
            context = context.style(self.tone(Color::Yellow));
        }
        let hints = Paragraph::new(shortcuts(hints, area.width.into()));
        let rows =
            |p: &Paragraph<'_>| p.line_count(area.width).clamp(1, usize::from(area.height)) as u16;
        let gap = u16::from(area.height >= 9 && self.logs.is_none());
        let layout = Layout::vertical([
            Constraint::Length(rows(&header) + gap),
            Constraint::Min(1),
            Constraint::Length(rows(&context)),
            Constraint::Length(rows(&hints).min(3)),
        ])
        .split(area);
        frame.render_widget(header, layout[0]);
        if let Some(logs) = &self.logs {
            frame.render_widget(
                Paragraph::new(logs.as_str())
                    .scroll((self.scroll, 0))
                    .wrap(Wrap { trim: false }),
                layout[1],
            );
        } else if self.list.visible.is_empty() {
            let message = if self.all_empty() {
                "No saved profiles. Use moth edit to add your first profile."
            } else {
                "No matching profiles."
            };
            frame.render_widget(Paragraph::new(message).wrap(Wrap { trim: true }), layout[1]);
        } else {
            let active = self
                .status
                .as_ref()
                .filter(|s| s.phase == Phase::Connected)
                .and_then(|s| s.profile);
            let lines = self
                .list
                .visible
                .iter()
                .map(|(name, p)| self.profile_line(name, *p, active, area.width.into()))
                .collect::<Vec<_>>();
            let mut state = ListState::default().with_selected(
                self.list
                    .visible
                    .iter()
                    .position(|r| Some(r.1) == self.list.cursor),
            );
            frame.render_stateful_widget(
                List::new(lines)
                    .highlight_symbol("> ")
                    .highlight_style(Modifier::REVERSED),
                layout[1],
                &mut state,
            );
        }
        frame.render_widget(context, layout[2]);
        frame.render_widget(hints, layout[3]);
    }
    fn all_empty(&self) -> bool {
        self.list.all.is_empty()
    }
    fn input(&self) -> ClientResult<Input> {
        let (name, pin) = self.list.selected().ok_or("Choose a saved profile.")?;
        let input = Store::discover()
            .and_then(|s| s.named()?.resolve(name))
            .map_err(|e| e.to_string())?;
        if input.profile != Some(*pin) {
            return Err("Profile changed. Choose the current revision.".into());
        }
        Ok(input)
    }
}
enum Update {
    State(ipc::Result<Status>),
    Profiles(ClientResult<Vec<Row>>, SavedChecks),
    Activation(ipc::Result<Status>),
    Down(ipc::Result<Status>),
    Began(ipc::Result<Status>),
    Verified(ipc::Result<Status>),
    Cancel(ipc::Result<Status>),
}

pub fn has_window() -> bool {
    terminal::size().is_ok_and(|(cols, rows)| cols > 0 && rows > 0)
}

pub async fn run(mode: Mode, services: Services) -> ClientResult<Exit> {
    if matches!(mode, Mode::Connect) {
        return inline::choose(services.launch).await;
    }
    let result = run_inner(mode, services).await;
    result.map_err(|e| e.to_string())
}
async fn run_inner(mode: Mode, services: Services) -> io::Result<Exit> {
    let mut screen = Screen::open()?;
    let mut view = View {
        monochrome: std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty())
            || std::env::var("TERM").as_deref() == Ok("dumb"),
        offline: "Reading session…".into(),
        ..Default::default()
    };
    let mut jobs = JoinSet::new();
    let mut poll = tokio::time::interval(Duration::from_millis(300));
    poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut paint = tokio::time::interval(Duration::from_millis(35));
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let mut dirty = true;
    let mut admitting_ping = false;
    let mut cancel_on_admission = false;
    let mut interrupt = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?;
    // Use the existing passive status variant with retained timings. A legacy
    // daemon may only support ordinary status. Fall back on the next poll.
    let mut timed_status = true;
    let mut querying = false;
    let mut loading = false;
    let launch = services.launch;
    loop {
        enum Wake {
            Refresh,
            Update(Box<Update>),
            Input,
        }
        let wake = tokio::select! {
            _ = term.recv() => return Ok(Exit::Closed),
            _ = interrupt.recv() => return Ok(if matches!(mode,Mode::Dashboard) {Exit::Closed} else {Exit::Cancelled}),
            _ = poll.tick() => Wake::Refresh,
            Some(update) = jobs.join_next(), if !jobs.is_empty() => Wake::Update(Box::new(update.map_err(io::Error::other)?)),
            _ = paint.tick() => Wake::Input,
        };
        match wake {
            Wake::Refresh => {
                if !querying {
                    querying = true;
                    jobs.spawn(async move {
                        let request = if timed_status {
                            Request::Menu
                        } else {
                            Request::Status
                        };
                        Update::State(client::execute(request, launch).await)
                    });
                }
                if !loading {
                    loading = true;
                    let checks = services.checks;
                    jobs.spawn_blocking(move || {
                        Update::Profiles(
                            Store::discover()
                                .and_then(|s| s.named())
                                .map(|n| n.rows())
                                .map_err(|e| e.to_string()),
                            checks().unwrap_or_default(),
                        )
                    });
                }
            }
            Wake::Update(update) => {
                dirty = true;
                match *update {
                    Update::State(result) => {
                        querying = false;
                        match result {
                            Ok(s) => view.status = Some(s),
                            Err(e) => {
                                if matches!(e, ipc::Error::InvalidFrame) {
                                    timed_status = false;
                                }
                                view.status = None;
                                view.offline = e.to_string();
                            }
                        }
                    }
                    Update::Profiles(rows, checks) => {
                        loading = false;
                        view.checks = checks;
                        match rows {
                            Ok(rows) => {
                                view.profiles_loaded = true;
                                view.list.refresh(rows);
                            }
                            Err(e) => {
                                view.profiles_loaded = false;
                                view.list.refresh(vec![]);
                                view.notice = e;
                            }
                        }
                    }
                    Update::Activation(result) => {
                        view.busy = false;
                        view.notice = result.err().map(|e| e.to_string()).unwrap_or_default();
                    }
                    Update::Down(result) => {
                        view.stopping = false;
                        view.notice = result.err().map(|e| e.to_string()).unwrap_or_default();
                    }
                    Update::Began(result) => {
                        admitting_ping = false;
                        match result.and_then(|s| s.verification.ok_or(ipc::Error::InvalidFrame)) {
                            Ok(v) => {
                                let attempt = v.attempt;
                                view.ping = Some(attempt);
                                if cancel_on_admission {
                                    jobs.spawn(async move {
                                        Update::Cancel(
                                            client::execute(
                                                Request::VerificationResult {
                                                    attempt,
                                                    cancel: true,
                                                },
                                                launch,
                                            )
                                            .await,
                                        )
                                    });
                                    cancel_on_admission = false;
                                }
                                jobs.spawn(async move {
                                    Update::Verified(
                                        client::execute(
                                            Request::VerificationResult {
                                                attempt,
                                                cancel: false,
                                            },
                                            launch,
                                        )
                                        .await,
                                    )
                                });
                            }
                            Err(e) => {
                                cancel_on_admission = false;
                                view.busy = false;
                                view.notice = e.to_string();
                            }
                        }
                    }
                    Update::Verified(result) => {
                        view.busy = false;
                        view.ping = None;
                        view.notice = result
                            .and_then(|s| s.verification.ok_or(ipc::Error::InvalidFrame))
                            .map(|v| verification_summary(&v))
                            .unwrap_or_else(|e| e.to_string());
                    }
                    Update::Cancel(result) => {
                        if let Err(e) = result {
                            view.notice = e.to_string();
                        }
                    }
                }
            }
            Wake::Input => {
                if dirty {
                    screen.terminal.draw(|f| view.draw(f, &mode))?;
                    dirty = false;
                }
                if !event::poll(Duration::ZERO)? {
                    continue;
                }
                dirty = true;
                let Event::Key(KeyEvent {
                    code,
                    modifiers,
                    kind: KeyEventKind::Press,
                    ..
                }) = event::read()?
                else {
                    continue;
                };
                let dashboard = matches!(mode, Mode::Dashboard);
                if modifiers.contains(KeyModifiers::CONTROL) && code == KeyCode::Char('c') {
                    return Ok(if dashboard {
                        Exit::Closed
                    } else {
                        Exit::Cancelled
                    });
                }
                let control_down =
                    code == KeyCode::Char('d') && modifiers.contains(KeyModifiers::CONTROL);
                if dashboard && (control_down || (!view.searching && code == KeyCode::Char('d'))) {
                    if view.tunnel() {
                        view.notice = "Use moth tunnel down in a terminal.".into();
                    } else if !view.stopping {
                        view.stopping = true;
                        view.notice = "Disconnecting…".into();
                        jobs.spawn(async move {
                            Update::Down(client::execute(Request::Down, launch).await)
                        });
                    }
                    continue;
                }
                if view.logs.is_some() {
                    match code {
                        KeyCode::Esc | KeyCode::Char('q') => view.logs = None,
                        KeyCode::Down | KeyCode::Char('j') => {
                            view.scroll = view.scroll.saturating_add(1)
                        }
                        KeyCode::Up | KeyCode::Char('k') => {
                            view.scroll = view.scroll.saturating_sub(1)
                        }
                        _ => {}
                    }
                    continue;
                }
                if view.searching {
                    let mut query = view.list.query.clone();
                    match code {
                        KeyCode::Esc => {
                            view.searching = false;
                            query.clear();
                        }
                        KeyCode::Enter => view.searching = false,
                        KeyCode::Backspace => {
                            query.pop();
                        }
                        KeyCode::Char(c) if query.len() < 80 => query.push(c),
                        _ => {}
                    }
                    view.list.filter(query);
                    continue;
                }
                match code {
                    KeyCode::Char('q') => {
                        return Ok(if dashboard {
                            Exit::Closed
                        } else {
                            Exit::Cancelled
                        });
                    }
                    KeyCode::Esc if !dashboard => return Ok(Exit::Cancelled),
                    KeyCode::Esc if let Some(attempt) = view.ping => {
                        jobs.spawn(async move {
                            Update::Cancel(
                                client::execute(
                                    Request::VerificationResult {
                                        attempt,
                                        cancel: true,
                                    },
                                    launch,
                                )
                                .await,
                            )
                        });
                    }
                    KeyCode::Esc if admitting_ping => cancel_on_admission = true,
                    KeyCode::Char('/') => view.searching = true,
                    KeyCode::Up | KeyCode::Char('k') => view.list.navigate(-1),
                    KeyCode::Down | KeyCode::Char('j') => view.list.navigate(1),
                    KeyCode::Char('e') if dashboard => {
                        drop(screen);
                        let result = (services.edit)();
                        screen = Screen::open()?;
                        view.notice = result.err().unwrap_or_default();
                        poll.reset_immediately();
                    }
                    KeyCode::Char('l') if dashboard => {
                        view.scroll = 0;
                        view.logs = Some(
                            (services.logs)(view.list.selected().map(|r| r.0.as_str()))
                                .unwrap_or_else(|e| e),
                        );
                    }
                    KeyCode::Enter | KeyCode::Char('p')
                        if !view.busy && (dashboard || code == KeyCode::Enter) =>
                    {
                        if dashboard && view.tunnel() {
                            view.notice =
                                "Stop the system tunnel first with moth tunnel down.".into();
                            continue;
                        }
                        let input = match view.input() {
                            Ok(input) => input,
                            Err(e) => {
                                view.notice = e;
                                continue;
                            }
                        };
                        if !dashboard {
                            return Ok(Exit::Chosen(input));
                        }
                        view.busy = true;
                        if code == KeyCode::Enter {
                            view.notice = "Connecting…".into();
                            jobs.spawn(async move {
                                Update::Activation(
                                    client::execute(Request::Activate(input), launch).await,
                                )
                            });
                        } else {
                            admitting_ping = true;
                            view.notice = format!("Checking {VERIFY_URL}…");
                            jobs.spawn(async move {
                                Update::Began(client::execute(Request::Verify(input), launch).await)
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    #[test]
    fn pending_check_keeps_last_evidence_in_monochrome() {
        let pin = ProfileRef {
            id: Uuid::nil(),
            revision: 1,
        };
        let mut status: Status = moth_core::lifecycle::Snapshot::default().into();
        status.menu = Some(ipc::MenuData {
            instance: Uuid::nil(),
            measurements: vec![ipc::Measurement {
                profile: pin,
                elapsed_ms: 91,
                completed_at_ms: 25,
            }],
        });
        status.verification = Some(Verification {
            attempt: Uuid::nil(),
            profile: pin,
            name: "office".into(),
            elapsed_ms: 0,
            completed_at_ms: None,
            outcome: None,
            failure: None,
        });
        let mut view = View {
            monochrome: true,
            status: Some(status),
            ..Default::default()
        };
        view.list.refresh(vec![("office".into(), pin)]);
        view.checks = vec![
            (pin, CheckOutcome::Setup, 1000),
            (pin, CheckOutcome::Reachable, 0),
        ];
        let mut terminal = Terminal::new(TestBackend::new(80, 12)).unwrap();
        terminal.draw(|f| view.draw(f, &Mode::Dashboard)).unwrap();
        let buf = terminal.backend().buffer();
        let text = buf.content.iter().map(|c| c.symbol()).collect::<String>();
        for word in [
            "Disconnected",
            "Checking office",
            "Failed",
            "ago",
            "> office",
        ] {
            assert!(text.contains(word), "{text}");
        }
        assert!(!text.contains("91 ms"));
        assert!(buf.content.iter().all(|c| c.fg == Color::Reset));
        assert!(
            buf.content
                .iter()
                .any(|c| c.modifier.contains(Modifier::REVERSED))
        );
        view.checks = vec![(pin, CheckOutcome::Reachable, 1000)];
        let line = view.profile_line("office", pin, None, 80).to_string();
        assert!(line.contains("Passed") && !line.contains(" ms"));
    }

    #[test]
    fn large_catalog_keeps_cursor_and_compact_actions() {
        let mut view = View::default();
        view.list.refresh(
            (0..500)
                .map(|id| {
                    (
                        format!("p{id}"),
                        ProfileRef {
                            id: Uuid::from_u128(id),
                            revision: 1,
                        },
                    )
                })
                .collect(),
        );
        view.list.navigate(499);
        for width in [24, 80] {
            let mut terminal = Terminal::new(TestBackend::new(width, 10)).unwrap();
            terminal.draw(|f| view.draw(f, &Mode::Dashboard)).unwrap();
            let text = terminal
                .backend()
                .buffer()
                .content
                .iter()
                .map(|c| c.symbol())
                .collect::<String>();
            assert!(text.contains("> p499") && text.contains("q Quit"), "{text}");
        }
    }

    #[test]
    fn profile_columns_respect_revisions_and_terminal_cells() {
        let pin = ProfileRef {
            id: Uuid::nil(),
            revision: 1,
        };
        let other = ProfileRef { revision: 2, ..pin };
        let mut view = View::default();
        view.list
            .refresh(vec![("東京".repeat(40), other), ("office".into(), pin)]);
        let mut status: Status = moth_core::lifecycle::Snapshot::default().into();
        status.menu = Some(ipc::MenuData {
            instance: Uuid::nil(),
            measurements: vec![ipc::Measurement {
                profile: pin,
                elapsed_ms: 17,
                completed_at_ms: 1250,
            }],
        });
        view.status = Some(status);
        view.checks = vec![(pin, CheckOutcome::Reachable, 1000)];
        let mut terminal = Terminal::new(TestBackend::new(72, 12)).unwrap();
        terminal.draw(|f| view.draw(f, &Mode::Dashboard)).unwrap();
        let buf = terminal.backend().buffer();
        let text = buf.content.iter().map(|c| c.symbol()).collect::<String>();
        assert!(
            text.contains("17 ms") && text.contains("Unchecked") && text.contains('…'),
            "{text}"
        );
        assert_eq!(text.matches("17 ms").count(), 1);
        view.checks[0].2 = 2000;
        assert!(
            !view
                .profile_line("office", pin, None, 72)
                .to_string()
                .contains("17 ms")
        );
    }

    #[test]
    fn dashboard_emphasizes_state_and_keys_without_coloring_secondary_text() {
        let view = View {
            status: Some(
                moth_core::lifecycle::Snapshot {
                    phase: Phase::Connected,
                    ..Default::default()
                }
                .into(),
            ),
            ..Default::default()
        };
        let mut terminal = Terminal::new(TestBackend::new(80, 12)).unwrap();
        terminal.draw(|f| view.draw(f, &Mode::Dashboard)).unwrap();
        let buf = terminal.backend().buffer();
        let text = buf.content.iter().map(|c| c.symbol()).collect::<String>();
        assert!(text.contains("No saved profiles") && text.contains("e Edit profiles"));
        assert_eq!(buf[(0, 0)].fg, Color::Green);
        assert!(buf[(0, 11)].modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn tunnel_dashboard_directs_disconnect_to_cli() {
        let mut status: Status = moth_core::lifecycle::Snapshot::default().into();
        status.phase = Phase::Connected;
        status.tunnel = true;
        let mut view = View {
            status: Some(status),
            ..View::default()
        };
        for (searching, logs) in [(false, None), (true, None), (false, Some(String::new()))] {
            view.searching = searching;
            view.logs = logs;
            let mut terminal = Terminal::new(TestBackend::new(40, 12)).unwrap();
            terminal.draw(|f| view.draw(f, &Mode::Dashboard)).unwrap();
            let text = terminal
                .backend()
                .buffer()
                .content
                .iter()
                .map(|cell| cell.symbol())
                .collect::<String>();
            assert!(text.contains("moth tunnel down"), "{text}");
            assert!(!text.contains("Disconnect") && !text.contains("Enter Connect"));
        }
    }

    #[test]
    fn compact_dashboard_preserves_the_complete_failure_guidance() {
        for fault in [
            moth_core::lifecycle::Fault::MissingBinary,
            moth_core::lifecycle::Fault::ProxyPortOccupied,
        ] {
            let status = moth_core::lifecycle::Snapshot {
                phase: Phase::Failed,
                failure: Some(fault),
                ..Default::default()
            };
            let view = View {
                status: Some(status.into()),
                ..Default::default()
            };
            let mut terminal = Terminal::new(TestBackend::new(40, 12)).unwrap();
            terminal.draw(|f| view.draw(f, &Mode::Dashboard)).unwrap();
            let rows = terminal
                .backend()
                .buffer()
                .content
                .chunks(40)
                .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
                .collect::<Vec<_>>()
                .join(" ");
            let words = rows.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(words.contains(fault.guidance()), "{words}");
        }
    }
    #[test]
    fn compact_session_keeps_a_long_edited_name_and_endpoint_distinct() {
        let pin = ProfileRef {
            id: Uuid::from_u128(1),
            revision: 1,
        };
        let name = "a".repeat(80);
        let mut status: Status = moth_core::lifecycle::Snapshot::default().into();
        status.phase = Phase::Connected;
        status.profile = Some(pin);
        status.name = Some(name.clone());
        status.endpoint = Some("socks5://127.0.0.1:21080".into());
        let mut view = View {
            status: Some(status),
            profiles_loaded: true,
            ..Default::default()
        };
        view.list
            .refresh(vec![(name, ProfileRef { revision: 2, ..pin })]);
        for marker in ["[active · edited]", "removed from profiles"] {
            let mut terminal = Terminal::new(TestBackend::new(40, 12)).unwrap();
            terminal.draw(|f| view.draw(f, &Mode::Dashboard)).unwrap();
            let rows = terminal
                .backend()
                .buffer()
                .content
                .chunks(40)
                .map(|r| r.iter().map(|c| c.symbol()).collect::<String>())
                .collect::<Vec<_>>()
                .join("\n");
            assert!(
                rows.contains("socks5://127.0.0.1:21080") && rows.contains(marker),
                "{rows}"
            );
            view.list.refresh(vec![]);
        }
    }
    #[test]
    fn compact_resize_keeps_endpoint_selection_and_active_badge() {
        let home = ProfileRef {
            id: Uuid::from_u128(1),
            revision: 1,
        };
        let office = ProfileRef {
            id: Uuid::from_u128(2),
            revision: 1,
        };
        let mut status: Status = moth_core::lifecycle::Snapshot::default().into();
        status.phase = Phase::Connected;
        status.name = Some("office".into());
        status.profile = Some(office);
        status.endpoint = Some("socks5://127.0.0.1:21080".into());
        let mut view = View {
            status: Some(status),
            ..View::default()
        };
        view.list
            .refresh(vec![("home".into(), home), ("office".into(), office)]);
        for (width, height) in [(80, 24), (40, 12), (12, 3), (80, 24)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal.draw(|f| view.draw(f, &Mode::Dashboard)).unwrap();
            let buffer = terminal.backend().buffer();
            let rows = (0..height)
                .map(|y| {
                    (0..width)
                        .map(|x| buffer[(x, y)].symbol())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n");
            if width >= 40 {
                assert!(
                    rows.lines()
                        .any(|row| row.trim_start().starts_with("office ")
                            && row.contains("[active]")),
                    "{rows}"
                );
                for text in ["127.0.0.1:21080", "> home", "q Quit"] {
                    assert!(rows.contains(text), "{rows}");
                }
            } else {
                assert!(rows.contains("q"), "{rows}");
            }
            assert_eq!(view.list.selected().unwrap().1, home);
        }
    }
}
