//! Inline profile selection for an interactive unnamed activation.
use super::*;
use crossterm::{queue, terminal::ClearType};
use std::io::Write;
use tokio::signal::unix::{SignalKind, signal};

const EMPTY: &str = "No saved profiles. Run moth edit to add a profile.";

struct Prompt<W: Write> {
    output: W,
    lines: u16,
}

impl<W: Write> Prompt<W> {
    fn clear(&mut self) -> io::Result<()> {
        while self.lines > 0 {
            queue!(
                self.output,
                cursor::MoveToColumn(0),
                terminal::Clear(ClearType::CurrentLine)
            )?;
            self.lines -= 1;
            if self.lines > 0 {
                queue!(self.output, cursor::MoveUp(1))?;
            }
        }
        Ok(())
    }

    fn draw(&mut self, lines: &[String], width: u16) -> io::Result<()> {
        self.clear()?;
        for line in lines {
            if self.lines > 0 {
                self.output.write_all(b"\r\n")?;
            }
            self.lines += 1;
            // Leave the last cell free so autowrap cannot consume another shell line.
            let mut end = line.len();
            while ratatui::text::Line::from(&line[..end]).width() >= usize::from(width.max(1)) {
                end = line[..end].char_indices().next_back().unwrap().0;
            }
            self.output.write_all(&line.as_bytes()[..end])?;
        }
        self.output.flush()
    }
}

struct InlineTerminal {
    prompt: Prompt<io::Stderr>,
}

impl InlineTerminal {
    fn open() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        Ok(Self {
            prompt: Prompt {
                output: io::stderr(),
                lines: 0,
            },
        })
    }

    fn clear(&mut self) -> io::Result<()> {
        self.prompt.clear()?;
        self.prompt.output.flush()
    }
}

impl Drop for InlineTerminal {
    fn drop(&mut self) {
        let _ = self.clear();
        let _ = terminal::disable_raw_mode();
    }
}

struct Picker {
    list: Selection,
    searching: bool,
    changed: bool,
}

impl Picker {
    fn lines(&self, active: Option<ProfileRef>, height: u16) -> Vec<String> {
        let mut lines = vec![if self.searching {
            format!("Search: {} (Enter applies)", self.list.query)
        } else if self.changed {
            "Profile changed. Choose the current revision.".into()
        } else {
            "↑/↓ Move   / Search   Enter Confirm   Esc Cancel".into()
        }];
        let count = usize::from(height.saturating_sub(1).clamp(1, 6));
        let index = self
            .list
            .visible
            .iter()
            .position(|r| Some(r.1) == self.list.cursor)
            .unwrap_or(0);
        let start = index.saturating_sub(count - 1);
        if self.list.visible.is_empty() {
            lines.push("No matching profiles".into());
        }
        for (name, pin) in self.list.visible.iter().skip(start).take(count) {
            let highlight = if Some(*pin) == self.list.cursor {
                ">"
            } else {
                " "
            };
            let marker = if Some(*pin) == active {
                "[active] "
            } else {
                ""
            };
            lines.push(format!("{highlight} {marker}{name}"));
        }
        if height <= 1 {
            lines.remove(0);
        }
        lines
    }

    fn key(&mut self, key: KeyEvent) -> Option<&Row> {
        if self.searching {
            let mut query = self.list.query.clone();
            match key.code {
                KeyCode::Enter => self.searching = false,
                KeyCode::Backspace => {
                    query.pop();
                }
                KeyCode::Char(c) if !c.is_control() && query.len() < 80 => query.push(c),
                _ => return None,
            }
            self.list.filter(query);
        } else {
            match key.code {
                KeyCode::Char('/') => self.searching = true,
                KeyCode::Up | KeyCode::Char('k') => self.list.navigate(-1),
                KeyCode::Down | KeyCode::Char('j') => self.list.navigate(1),
                KeyCode::Enter => return self.list.selected(),
                _ => {}
            }
        }
        None
    }
}

pub(super) async fn choose(launch: fn() -> ipc::Result<()>) -> ClientResult<Exit> {
    let store = Store::discover().map_err(|e| e.to_string())?;
    let rows = store.named().map_err(|e| e.to_string())?.rows();
    if rows.is_empty() {
        return Err(EMPTY.into());
    }
    let mut picker = Picker {
        list: Selection::default(),
        searching: false,
        changed: false,
    };
    picker.list.refresh(rows);
    let result = interact(&mut picker, &store, launch).await;
    result.map_err(|e| e.to_string())
}

async fn interact(
    picker: &mut Picker,
    store: &Store,
    launch: fn() -> ipc::Result<()>,
) -> io::Result<Exit> {
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    let mut screen = InlineTerminal::open()?;
    let mut ticks = tokio::time::interval(Duration::from_millis(25));
    let status = client::execute(Request::Status, launch);
    tokio::pin!(status);
    let mut awaiting_status = true;
    let mut active = None;
    let mut dirty = true;
    let result = loop {
        if dirty {
            let (width, height) = terminal::size()?;
            screen.prompt.draw(&picker.lines(active, height), width)?;
            dirty = false;
        }
        tokio::select! {
            biased;
            _ = interrupt.recv() => break Exit::Cancelled,
            _ = terminate.recv() => break Exit::Cancelled,
            state = &mut status, if awaiting_status => {
                awaiting_status = false;
                active = state.ok().filter(|s| s.phase == Phase::Connected).and_then(|s| s.profile);
                dirty = active.is_some();
                continue;
            }
            _ = ticks.tick() => {}
        }
        if !event::poll(Duration::ZERO)? {
            continue;
        }
        dirty = true;
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        if key.code == KeyCode::Esc
            || (key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL))
        {
            break Exit::Cancelled;
        }
        if let Some((name, pin)) = picker.key(key) {
            let snapshot = store.named().map_err(io::Error::other)?;
            if let Ok(input) = snapshot.resolve(name)
                && input.profile == Some(*pin)
            {
                break Exit::Chosen(input);
            }
            let rows = snapshot.rows();
            if rows.is_empty() {
                return Err(io::Error::other(format!("Profile changed. {EMPTY}")));
            }
            picker.list.refresh(rows);
            picker.changed = true;
        }
    };
    screen.clear()?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filtering_requires_separate_confirmation_and_preserves_the_active_marker() {
        let home = ProfileRef {
            id: Uuid::from_u128(1),
            revision: 2,
        };
        let office = ProfileRef {
            id: Uuid::from_u128(2),
            revision: 1,
        };
        let mut picker = Picker {
            list: Selection::default(),
            searching: false,
            changed: false,
        };
        picker
            .list
            .refresh(vec![("home".into(), home), ("office".into(), office)]);
        assert_eq!(
            &picker.lines(Some(office), 8)[1..],
            ["> home", "  [active] office"]
        );
        for code in [
            KeyCode::Char('/'),
            KeyCode::Char('O'),
            KeyCode::Char('F'),
            KeyCode::Enter,
        ] {
            assert!(picker.key(code.into()).is_none());
        }
        assert_eq!(picker.lines(Some(office), 1), ["> [active] office"]);
        assert_eq!(picker.key(KeyCode::Enter.into()).unwrap().1, office);
    }

    #[test]
    fn narrow_redraw_clips_wide_characters_before_the_wrap_column() {
        let mut prompt = Prompt {
            output: Vec::new(),
            lines: 0,
        };
        prompt.draw(&["界界界".into()], 5).unwrap();
        assert_eq!(prompt.output, "界界".as_bytes());
        prompt.draw(&["界界界".into()], 3).unwrap();
        assert_eq!(prompt.lines, 1);
        assert!(prompt.output.ends_with("K界".as_bytes()));
    }
}
