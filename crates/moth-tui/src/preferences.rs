use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::{collections::BTreeMap, fmt, str::FromStr};

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum SessionField {
    Protocol,
    Source,
    Transport,
    Security,
    Inbound,
    Traffic,
    LastCheck,
}

impl SessionField {
    const ALL: [Self; 7] = [
        Self::Protocol,
        Self::Source,
        Self::Transport,
        Self::Security,
        Self::Inbound,
        Self::Traffic,
        Self::LastCheck,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Protocol => "protocol",
            Self::Source => "source",
            Self::Transport => "transport",
            Self::Security => "security",
            Self::Inbound => "inbound",
            Self::Traffic => "traffic",
            Self::LastCheck => "last-check",
        }
    }
}

impl FromStr for SessionField {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|field| field.name() == value)
            .ok_or(())
    }
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Binding {
    Up,
    Down,
    Activate,
    Stop,
    Quit,
    PingTcp,
    PingIcmp,
    PingProxy,
    Remove,
}

struct Entry {
    binding: Binding,
    name: &'static str,
    default: &'static str,
    label: &'static str,
}

const ENTRIES: [Entry; 9] = [
    Entry {
        binding: Binding::Up,
        name: "up",
        default: "Up",
        label: "Select up",
    },
    Entry {
        binding: Binding::Down,
        name: "down",
        default: "Down",
        label: "Select down",
    },
    Entry {
        binding: Binding::Activate,
        name: "activate",
        default: "Enter",
        label: "Start/switch",
    },
    Entry {
        binding: Binding::Stop,
        name: "stop",
        default: "d",
        label: "Stop",
    },
    Entry {
        binding: Binding::Quit,
        name: "quit",
        default: "q",
        label: "Quit",
    },
    Entry {
        binding: Binding::PingTcp,
        name: "ping-tcp",
        default: "t",
        label: "TCP ping",
    },
    Entry {
        binding: Binding::PingIcmp,
        name: "ping-icmp",
        default: "i",
        label: "ICMP ping",
    },
    Entry {
        binding: Binding::PingProxy,
        name: "ping-proxy",
        default: "p",
        label: "Via-proxy ping",
    },
    Entry {
        binding: Binding::Remove,
        name: "remove",
        default: "x",
        label: "Remove",
    },
];

#[derive(Clone, Copy, Eq, PartialEq)]
struct Chord {
    code: KeyCode,
    modifiers: KeyModifiers,
}

impl Chord {
    const INTERRUPT: Self = Self {
        code: KeyCode::Char('c'),
        modifiers: KeyModifiers::CONTROL,
    };

    fn parse(value: &str) -> Option<Self> {
        let (modifiers, key) = value
            .split_once("Ctrl-")
            .filter(|(prefix, _)| prefix.is_empty())
            .map_or((KeyModifiers::NONE, value), |(_, key)| {
                (KeyModifiers::CONTROL, key)
            });
        let code = match key {
            "Up" => KeyCode::Up,
            "Down" => KeyCode::Down,
            "Left" => KeyCode::Left,
            "Right" => KeyCode::Right,
            "Enter" => KeyCode::Enter,
            "Escape" => KeyCode::Esc,
            "Tab" => KeyCode::Tab,
            "Space" => KeyCode::Char(' '),
            key => {
                let mut chars = key.chars();
                let ch = chars.next()?;
                if !ch.is_ascii_graphic() || chars.next().is_some() {
                    return None;
                }
                if modifiers == KeyModifiers::CONTROL && !ch.is_ascii_alphabetic() {
                    return None;
                }
                KeyCode::Char(if modifiers == KeyModifiers::CONTROL {
                    ch.to_ascii_lowercase()
                } else {
                    ch
                })
            }
        };
        if modifiers == KeyModifiers::CONTROL && !matches!(code, KeyCode::Char('a'..='z')) {
            return None;
        }
        // Terminals encode these control chords as Escape, Tab, Enter or Backspace.
        if modifiers == KeyModifiers::CONTROL
            && matches!(code, KeyCode::Char('i' | 'j' | 'm' | 'h'))
        {
            return None;
        }
        let modifiers = match code {
            KeyCode::Char(c) if c.is_ascii_uppercase() => KeyModifiers::SHIFT,
            _ => modifiers,
        };
        Some(Self { code, modifiers })
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.modifiers == KeyModifiers::CONTROL {
            f.write_str("Ctrl-")?;
        }
        match self.code {
            KeyCode::Char(' ') => f.write_str("Space"),
            KeyCode::Char(c) if self.modifiers == KeyModifiers::CONTROL => {
                write!(f, "{}", c.to_ascii_uppercase())
            }
            KeyCode::Char(c) => write!(f, "{c}"),
            KeyCode::Esc => f.write_str("Escape"),
            code => write!(f, "{code:?}"),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum PreferenceError {
    UnknownAction,
    InvalidChord,
    Collision,
    DuplicateField,
}

impl fmt::Display for PreferenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnknownAction => "Unknown settings key action.",
            Self::InvalidChord => "Invalid settings key binding. Ctrl-C is reserved.",
            Self::Collision => "Settings key bindings collide.",
            Self::DuplicateField => "Settings session fields contain duplicates.",
        })
    }
}
impl std::error::Error for PreferenceError {}

pub struct Preferences {
    pub(crate) fields: Vec<SessionField>,
    keys: BTreeMap<Binding, Chord>,
    escape_alias: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self::new(None, BTreeMap::new()).expect("built-in dashboard preferences")
    }
}

impl Preferences {
    pub fn new(
        fields: Option<Vec<SessionField>>,
        mut overrides: BTreeMap<String, String>,
    ) -> Result<Self, PreferenceError> {
        let fields = fields.unwrap_or_else(|| SessionField::ALL.to_vec());
        if fields
            .iter()
            .enumerate()
            .any(|(i, field)| fields[..i].contains(field))
        {
            return Err(PreferenceError::DuplicateField);
        }
        let mut keys = BTreeMap::new();
        let escape_alias = !overrides.contains_key("quit");
        for entry in ENTRIES {
            let value = overrides.remove(entry.name);
            let chord = Chord::parse(value.as_deref().unwrap_or(entry.default))
                .filter(|chord| *chord != Chord::INTERRUPT)
                .ok_or(PreferenceError::InvalidChord)?;
            if (escape_alias && chord.code == KeyCode::Esc)
                || keys.values().any(|existing| *existing == chord)
            {
                return Err(PreferenceError::Collision);
            }
            keys.insert(entry.binding, chord);
        }
        if !overrides.is_empty() {
            return Err(PreferenceError::UnknownAction);
        }
        Ok(Self {
            fields,
            keys,
            escape_alias,
        })
    }

    pub(crate) fn action(&self, key: KeyEvent) -> Option<Binding> {
        let chord = Chord {
            code: key.code,
            modifiers: key.modifiers,
        };
        if chord == Chord::INTERRUPT
            || (self.escape_alias && chord.code == KeyCode::Esc && chord.modifiers.is_empty())
        {
            return Some(Binding::Quit);
        }
        self.keys
            .iter()
            .find_map(|(action, binding)| (*binding == chord).then_some(*action))
    }

    pub(crate) fn legend(&self, width: u16) -> String {
        let mut legend = String::new();
        let mut column = 0;
        for entry in &ENTRIES {
            let chord = self.keys[&entry.binding];
            let hint = if entry.binding == Binding::Quit {
                let escape = if self.escape_alias { "/Escape" } else { "" };
                format!("{chord}{escape}/Ctrl-C {}", entry.label)
            } else {
                format!("{chord} {}", entry.label)
            };
            if column > 0 {
                if column + 3 + hint.len() > usize::from(width) {
                    legend.push('\n');
                    column = 0;
                } else {
                    legend.push_str("   ");
                    column += 3;
                }
            }
            legend.push_str(&hint);
            column += hint.len();
        }
        legend
    }
}
