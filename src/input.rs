//! Configurable key bindings, persisted to a small text config file.
//!
//! The defaults follow joystick conventions: pushing the stick forward
//! (`W` / `↑`) lowers the nose and pulling back (`S` / `↓`) raises it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use macroquad::prelude::*;

/// A rebindable flight action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Action {
    PitchUp,
    PitchDown,
    RollLeft,
    RollRight,
    YawLeft,
    YawRight,
    ThrottleUp,
    ThrottleDown,
    Brake,
    TrimUp,
    TrimDown,
    Flaps,
}

impl Action {
    pub const COUNT: usize = 12;

    pub const ALL: [Action; Self::COUNT] = [
        Action::PitchUp,
        Action::PitchDown,
        Action::RollLeft,
        Action::RollRight,
        Action::YawLeft,
        Action::YawRight,
        Action::ThrottleUp,
        Action::ThrottleDown,
        Action::Brake,
        Action::TrimUp,
        Action::TrimDown,
        Action::Flaps,
    ];

    /// Human-readable name shown in the HUD.
    pub fn label(self) -> &'static str {
        match self {
            Action::PitchUp => "Pitch up",
            Action::PitchDown => "Pitch down",
            Action::RollLeft => "Roll left",
            Action::RollRight => "Roll right",
            Action::YawLeft => "Rudder left",
            Action::YawRight => "Rudder right",
            Action::ThrottleUp => "Throttle up",
            Action::ThrottleDown => "Throttle down",
            Action::Brake => "Wheel brakes",
            Action::TrimUp => "Pitch trim up",
            Action::TrimDown => "Pitch trim down",
            Action::Flaps => "Flaps cycle",
        }
    }

    /// Stable identifier used in the config file.
    pub fn id(self) -> &'static str {
        match self {
            Action::PitchUp => "pitch_up",
            Action::PitchDown => "pitch_down",
            Action::RollLeft => "roll_left",
            Action::RollRight => "roll_right",
            Action::YawLeft => "yaw_left",
            Action::YawRight => "yaw_right",
            Action::ThrottleUp => "throttle_up",
            Action::ThrottleDown => "throttle_down",
            Action::Brake => "brake",
            Action::TrimUp => "trim_up",
            Action::TrimDown => "trim_down",
            Action::Flaps => "flaps",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }
}

/// Keys handled by the game itself that cannot be bound to a flight action.
pub fn is_reserved(key: KeyCode) -> bool {
    matches!(
        key,
        KeyCode::Escape
            | KeyCode::Enter
            | KeyCode::K
            | KeyCode::P
            | KeyCode::H
            | KeyCode::C
            | KeyCode::R
            | KeyCode::M
            | KeyCode::Key1
            | KeyCode::Key2
            | KeyCode::Key3
    )
}

const NAMED_KEYS: &[(KeyCode, &str)] = &[
    (KeyCode::Space, "Space"),
    (KeyCode::Apostrophe, "'"),
    (KeyCode::Comma, ","),
    (KeyCode::Minus, "-"),
    (KeyCode::Period, "."),
    (KeyCode::Slash, "/"),
    (KeyCode::Key0, "0"),
    (KeyCode::Key1, "1"),
    (KeyCode::Key2, "2"),
    (KeyCode::Key3, "3"),
    (KeyCode::Key4, "4"),
    (KeyCode::Key5, "5"),
    (KeyCode::Key6, "6"),
    (KeyCode::Key7, "7"),
    (KeyCode::Key8, "8"),
    (KeyCode::Key9, "9"),
    (KeyCode::Semicolon, ";"),
    (KeyCode::Equal, "="),
    (KeyCode::A, "A"),
    (KeyCode::B, "B"),
    (KeyCode::C, "C"),
    (KeyCode::D, "D"),
    (KeyCode::E, "E"),
    (KeyCode::F, "F"),
    (KeyCode::G, "G"),
    (KeyCode::H, "H"),
    (KeyCode::I, "I"),
    (KeyCode::J, "J"),
    (KeyCode::K, "K"),
    (KeyCode::L, "L"),
    (KeyCode::M, "M"),
    (KeyCode::N, "N"),
    (KeyCode::O, "O"),
    (KeyCode::P, "P"),
    (KeyCode::Q, "Q"),
    (KeyCode::R, "R"),
    (KeyCode::S, "S"),
    (KeyCode::T, "T"),
    (KeyCode::U, "U"),
    (KeyCode::V, "V"),
    (KeyCode::W, "W"),
    (KeyCode::X, "X"),
    (KeyCode::Y, "Y"),
    (KeyCode::Z, "Z"),
    (KeyCode::LeftBracket, "["),
    (KeyCode::Backslash, "\\"),
    (KeyCode::RightBracket, "]"),
    (KeyCode::GraveAccent, "`"),
    (KeyCode::Escape, "Esc"),
    (KeyCode::Enter, "Enter"),
    (KeyCode::Tab, "Tab"),
    (KeyCode::Backspace, "Backspace"),
    (KeyCode::Insert, "Insert"),
    (KeyCode::Delete, "Delete"),
    (KeyCode::Right, "→"),
    (KeyCode::Left, "←"),
    (KeyCode::Down, "↓"),
    (KeyCode::Up, "↑"),
    (KeyCode::PageUp, "PageUp"),
    (KeyCode::PageDown, "PageDown"),
    (KeyCode::Home, "Home"),
    (KeyCode::End, "End"),
    (KeyCode::LeftShift, "LShift"),
    (KeyCode::LeftControl, "LCtrl"),
    (KeyCode::LeftAlt, "LAlt"),
    (KeyCode::LeftSuper, "LSuper"),
    (KeyCode::RightShift, "RShift"),
    (KeyCode::RightControl, "RCtrl"),
    (KeyCode::RightAlt, "RAlt"),
    (KeyCode::RightSuper, "RSuper"),
    (KeyCode::F1, "F1"),
    (KeyCode::F2, "F2"),
    (KeyCode::F3, "F3"),
    (KeyCode::F4, "F4"),
    (KeyCode::F5, "F5"),
    (KeyCode::F6, "F6"),
    (KeyCode::F7, "F7"),
    (KeyCode::F8, "F8"),
    (KeyCode::F9, "F9"),
    (KeyCode::F10, "F10"),
    (KeyCode::F11, "F11"),
    (KeyCode::F12, "F12"),
];

/// Display name for a key, e.g. `W`, `↑` or `LShift`.
pub fn key_name(key: KeyCode) -> String {
    NAMED_KEYS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, name)| (*name).to_string())
        .unwrap_or_else(|| format!("{key:?}"))
}

/// ASCII identifier used in the config file (`Up` instead of `↑`).
pub fn key_id(key: KeyCode) -> String {
    match key {
        KeyCode::Up => "Up".to_string(),
        KeyCode::Down => "Down".to_string(),
        KeyCode::Left => "Left".to_string(),
        KeyCode::Right => "Right".to_string(),
        _ => key_name(key),
    }
}

fn key_from_name(name: &str) -> Option<KeyCode> {
    let alias = match name.to_ascii_lowercase().as_str() {
        "up" => Some(KeyCode::Up),
        "down" => Some(KeyCode::Down),
        "left" => Some(KeyCode::Left),
        "right" => Some(KeyCode::Right),
        _ => None,
    };
    alias.or_else(|| {
        NAMED_KEYS
            .iter()
            .find(|(_, n)| n.eq_ignore_ascii_case(name))
            .map(|(k, _)| *k)
    })
}

/// All flight key bindings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keybinds {
    keys: [Vec<KeyCode>; Action::COUNT],
}

impl Default for Keybinds {
    fn default() -> Self {
        let mut out = Self {
            keys: std::array::from_fn(|_| Vec::new()),
        };
        out.reset_to_defaults();
        out
    }
}

impl Keybinds {
    pub fn reset_to_defaults(&mut self) {
        for slot in &mut self.keys {
            slot.clear();
        }
        let defaults: [(Action, &[KeyCode]); Action::COUNT] = [
            (Action::PitchUp, &[KeyCode::S, KeyCode::Down]),
            (Action::PitchDown, &[KeyCode::W, KeyCode::Up]),
            (Action::RollLeft, &[KeyCode::A, KeyCode::Left]),
            (Action::RollRight, &[KeyCode::D, KeyCode::Right]),
            (Action::YawLeft, &[KeyCode::Q]),
            (Action::YawRight, &[KeyCode::E]),
            (
                Action::ThrottleUp,
                &[KeyCode::LeftShift, KeyCode::RightShift],
            ),
            (
                Action::ThrottleDown,
                &[KeyCode::LeftControl, KeyCode::RightControl],
            ),
            (Action::Brake, &[KeyCode::Space]),
            (Action::TrimUp, &[KeyCode::Period]),
            (Action::TrimDown, &[KeyCode::Comma]),
            (Action::Flaps, &[KeyCode::F]),
        ];
        for (action, keys) in defaults {
            self.keys[action as usize] = keys.to_vec();
        }
    }

    pub fn keys(&self, action: Action) -> &[KeyCode] {
        &self.keys[action as usize]
    }

    /// `S / ↓` style label for the HUD.
    pub fn label(&self, action: Action) -> String {
        self.keys(action)
            .iter()
            .map(|k| key_name(*k))
            .collect::<Vec<_>>()
            .join(" / ")
    }

    pub fn down(&self, action: Action) -> bool {
        self.keys(action).iter().any(|k| is_key_down(*k))
    }

    /// True on the frame an action's key was pressed.
    pub fn pressed(&self, action: Action) -> bool {
        self.keys(action).iter().any(|k| is_key_pressed(*k))
    }

    /// Bind `key` to `action`, removing it from every other action.
    pub fn bind(&mut self, action: Action, key: KeyCode) {
        self.keys[action as usize].clear();
        self.add(action, key);
    }

    /// Append `key` to `action`, removing it from every other action.
    fn add(&mut self, action: Action, key: KeyCode) {
        for slot in &mut self.keys {
            slot.retain(|k| *k != key);
        }
        let slot = &mut self.keys[action as usize];
        if !slot.contains(&key) {
            slot.push(key);
        }
    }

    /// Load bindings from `path`; missing or unreadable files fall back to defaults.
    pub fn load(path: &Path) -> Self {
        let mut out = Self {
            keys: std::array::from_fn(|_| Vec::new()),
        };
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(_) => return Self::default(),
        };
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((id, keys)) = line.split_once('=') else {
                continue;
            };
            let Some(action) = Action::from_id(id.trim()) else {
                continue;
            };
            let parsed: Vec<KeyCode> = keys
                .split(',')
                .filter_map(|k| key_from_name(k.trim()))
                .collect();
            if parsed.is_empty() {
                continue;
            }
            out.keys[action as usize].clear();
            for key in parsed {
                out.add(action, key);
            }
        }
        // A config that binds nothing would leave the aircraft unflyable.
        for action in Action::ALL {
            if out.keys(action).is_empty() {
                let defaults = Self::default();
                for key in defaults.keys(action) {
                    out.add(action, *key);
                }
            }
        }
        out
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let mut out = String::from("# SubQ Flight key bindings\n");
        for action in Action::ALL {
            out.push_str(&format!(
                "{} = {}\n",
                action.id(),
                self.keys(action)
                    .iter()
                    .map(|k| key_id(*k))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        fs::write(path, out)
    }
}

/// Where key bindings are stored. `SUBQ_FLIGHT_CONFIG` overrides the location.
pub fn config_path() -> PathBuf {
    if let Some(path) = std::env::var_os("SUBQ_FLIGHT_CONFIG") {
        return PathBuf::from(path);
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join(".config").join("subq-flight").join("keybinds.conf")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_flip_pitch() {
        let binds = Keybinds::default();
        assert_eq!(binds.keys(Action::PitchUp), &[KeyCode::S, KeyCode::Down]);
        assert_eq!(binds.keys(Action::PitchDown), &[KeyCode::W, KeyCode::Up]);
    }

    #[test]
    fn bind_removes_conflicts() {
        let mut binds = Keybinds::default();
        binds.bind(Action::PitchUp, KeyCode::W);
        assert_eq!(binds.keys(Action::PitchUp), &[KeyCode::W]);
        assert!(!binds.keys(Action::PitchDown).contains(&KeyCode::W));
        assert!(binds.keys(Action::PitchDown).contains(&KeyCode::Up));
    }

    #[test]
    fn config_roundtrip() {
        let path = std::env::temp_dir().join(format!(
            "subq-flight-keybinds-{}-{}.conf",
            std::process::id(),
            "roundtrip"
        ));
        let mut binds = Keybinds::default();
        binds.bind(Action::Brake, KeyCode::B);
        binds.save(&path).expect("save");
        let text = fs::read_to_string(&path).expect("read");
        assert!(
            text.contains("pitch_up = S, Down"),
            "arrows should persist as ASCII names:\n{text}"
        );
        let loaded = Keybinds::load(&path);
        let _ = fs::remove_file(&path);
        assert_eq!(binds, loaded);
        assert_eq!(loaded.keys(Action::Brake), &[KeyCode::B]);
    }

    #[test]
    fn load_ignores_unknown_entries() {
        let path = std::env::temp_dir().join(format!(
            "subq-flight-keybinds-{}-{}.conf",
            std::process::id(),
            "unknown"
        ));
        fs::write(&path, "not_an_action = X\npitch_up = J\n").expect("write");
        let loaded = Keybinds::load(&path);
        let _ = fs::remove_file(&path);
        assert_eq!(loaded.keys(Action::PitchUp), &[KeyCode::J]);
        // Missing actions are filled in from the defaults.
        assert!(!loaded.keys(Action::PitchDown).is_empty());
    }
}
