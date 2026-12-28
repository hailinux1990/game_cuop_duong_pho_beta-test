//! Rebinding: every gameplay action maps to one or two keyboard codes.
//!
//! The browser shell forwards raw `KeyboardEvent.code` values; this module turns
//! them into actions using the current bindings, which the in-game settings
//! menu can edit.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Action {
    Forward = 0,
    Back = 1,
    Left = 2,
    Right = 3,
    Sprint = 4,
    Jump = 5,
    Roll = 6,
    Crouch = 7,
    Crawl = 8,
    Reload = 9,
    EnterCar = 10,
    PrevWeapon = 11,
    NextWeapon = 12,
    ToggleHud = 13,
    ToggleWeather = 14,
    Pause = 15,
    Cheats = 16,
}

pub const ACTION_COUNT: usize = 17;

pub const ALL_ACTIONS: [Action; ACTION_COUNT] = [
    Action::Forward,
    Action::Back,
    Action::Left,
    Action::Right,
    Action::Sprint,
    Action::Jump,
    Action::Roll,
    Action::Crouch,
    Action::Crawl,
    Action::Reload,
    Action::EnterCar,
    Action::PrevWeapon,
    Action::NextWeapon,
    Action::ToggleHud,
    Action::ToggleWeather,
    Action::Pause,
    Action::Cheats,
];

impl Action {
    #[inline]
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        match self {
            Action::Forward => "MOVE FORWARD",
            Action::Back => "MOVE BACK",
            Action::Left => "MOVE LEFT",
            Action::Right => "MOVE RIGHT",
            Action::Sprint => "SPRINT",
            Action::Jump => "JUMP / HANDBRAKE",
            Action::Roll => "DODGE ROLL",
            Action::Crouch => "CROUCH",
            Action::Crawl => "CRAWL",
            Action::Reload => "RELOAD",
            Action::EnterCar => "ENTER / EXIT CAR",
            Action::PrevWeapon => "PREVIOUS WEAPON",
            Action::NextWeapon => "NEXT WEAPON",
            Action::ToggleHud => "TOGGLE HUD",
            Action::ToggleWeather => "CHANGE WEATHER",
            Action::Pause => "PAUSE / SETTINGS",
            Action::Cheats => "CHEAT CONSOLE",
        }
    }

    pub fn default_primary(self) -> &'static str {
        match self {
            Action::Forward => "KeyW",
            Action::Back => "KeyS",
            Action::Left => "KeyA",
            Action::Right => "KeyD",
            Action::Sprint => "ShiftLeft",
            Action::Jump => "Space",
            Action::Roll => "ControlLeft",
            Action::Crouch => "KeyC",
            Action::Crawl => "KeyZ",
            Action::Reload => "KeyR",
            Action::EnterCar => "KeyF",
            Action::PrevWeapon => "KeyQ",
            Action::NextWeapon => "KeyE",
            Action::ToggleHud => "KeyH",
            Action::ToggleWeather => "KeyT",
            Action::Pause => "Escape",
            Action::Cheats => "Backquote",
        }
    }

    pub fn default_alt(self) -> Option<&'static str> {
        match self {
            Action::Forward => Some("ArrowUp"),
            Action::Back => Some("ArrowDown"),
            Action::Left => Some("ArrowLeft"),
            Action::Right => Some("ArrowRight"),
            Action::Sprint => Some("ShiftRight"),
            Action::Roll => Some("ControlRight"),
            Action::EnterCar => Some("Enter"),
            _ => None,
        }
    }

    /// Actions that fire once per press instead of being held.
    pub fn is_one_shot(self) -> bool {
        matches!(
            self,
            Action::Reload
                | Action::EnterCar
                | Action::PrevWeapon
                | Action::NextWeapon
                | Action::ToggleHud
                | Action::ToggleWeather
                | Action::Pause
                | Action::Cheats
        )
    }
}

/// What a raw key event turned into.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyResult {
    /// The event maps to this gameplay action.
    Action(Action),
    /// Swallowed by the settings menu or the rebinding prompt.
    Consumed,
    /// Not bound to anything.
    None,
}

/// Map a typing key code to the character it produces, for the cheat console.
pub fn code_to_char(code: &str) -> Option<char> {
    if let Some(rest) = code.strip_prefix("Key") {
        let ch = rest.chars().next()?;
        return Some(ch.to_ascii_lowercase());
    }
    if let Some(rest) = code.strip_prefix("Digit") {
        return rest.chars().next();
    }
    match code {
        "Space" => Some(' '),
        "Minus" => Some('-'),
        "Period" => Some('.'),
        "Numpad0" => Some('0'),
        "Numpad1" => Some('1'),
        "Numpad2" => Some('2'),
        "Numpad3" => Some('3'),
        "Numpad4" => Some('4'),
        "Numpad5" => Some('5'),
        "Numpad6" => Some('6'),
        "Numpad7" => Some('7'),
        "Numpad8" => Some('8'),
        "Numpad9" => Some('9'),
        _ => None,
    }
}

/// Turn a raw DOM key code into something readable on the settings screen.
pub fn pretty_code(code: &str) -> String {
    match code {
        "Space" => "SPACE".to_string(),
        "ArrowUp" => "UP".to_string(),
        "ArrowDown" => "DOWN".to_string(),
        "ArrowLeft" => "LEFT".to_string(),
        "ArrowRight" => "RIGHT".to_string(),
        "Escape" => "ESC".to_string(),
        "Enter" => "ENTER".to_string(),
        "Tab" => "TAB".to_string(),
        "Backspace" => "BACKSPACE".to_string(),
        "ShiftLeft" | "ShiftRight" => "SHIFT".to_string(),
        "ControlLeft" | "ControlRight" => "CTRL".to_string(),
        "AltLeft" | "AltRight" => "ALT".to_string(),
        "CapsLock" => "CAPS".to_string(),
        other => {
            if let Some(rest) = other.strip_prefix("Key") {
                rest.to_uppercase()
            } else if let Some(rest) = other.strip_prefix("Digit") {
                rest.to_string()
            } else if let Some(rest) = other.strip_prefix("Numpad") {
                format!("NUM{rest}")
            } else {
                other.to_uppercase()
            }
        }
    }
}

/// Editable keyboard map.
#[derive(Clone, Debug)]
pub struct Bindings {
    primary: [String; ACTION_COUNT],
    alt: [Option<String>; ACTION_COUNT],
}

impl Default for Bindings {
    fn default() -> Bindings {
        Bindings {
            primary: std::array::from_fn(|i| ALL_ACTIONS[i].default_primary().to_string()),
            alt: std::array::from_fn(|i| ALL_ACTIONS[i].default_alt().map(|s| s.to_string())),
        }
    }
}

impl Bindings {
    /// Which action does this raw key code trigger, if any?
    pub fn action_for(&self, code: &str) -> Option<Action> {
        for a in ALL_ACTIONS {
            let i = a.index();
            if self.primary[i] == code {
                return Some(a);
            }
            if self.alt[i].as_deref() == Some(code) {
                return Some(a);
            }
        }
        None
    }

    /// Bind `code` to `action`, releasing it from any other action.
    pub fn set(&mut self, action: Action, code: &str) {
        for a in ALL_ACTIONS {
            if a == action {
                continue;
            }
            let i = a.index();
            if self.alt[i].as_deref() == Some(code) {
                self.alt[i] = None;
            }
            if self.primary[i] == code {
                // Keep the action reachable through its alternate key if it has
                // one, otherwise leave it unbound until the player rebinds it.
                let alt = self.alt[i].take();
                self.primary[i] = alt.unwrap_or_default();
            }
        }
        self.primary[action.index()] = code.to_string();
    }

    pub fn primary_of(&self, action: Action) -> &str {
        &self.primary[action.index()]
    }

    pub fn alt_of(&self, action: Action) -> Option<&str> {
        self.alt[action.index()].as_deref()
    }

    /// Readable keyboard label for the primary key of `action`.
    pub fn label_of(&self, action: Action) -> String {
        let p = self.primary_of(action);
        if p.is_empty() {
            "---".to_string()
        } else {
            pretty_code(p)
        }
    }

    /// Readable label of the alternate key, if any.
    pub fn alt_label_of(&self, action: Action) -> Option<String> {
        self.alt_of(action).map(pretty_code)
    }

    pub fn reset(&mut self) {
        *self = Bindings::default();
    }

    /// Serialise for `localStorage`: `0=KeyW|1=KeyS|...`.
    pub fn encode(&self) -> String {
        let mut out = String::new();
        for a in ALL_ACTIONS {
            if a != Action::Forward {
                out.push('|');
            }
            out.push_str(&format!("{}={}", a.index(), self.primary[a.index()]));
        }
        out
    }

    /// Parse the `encode` form. Unknown or malformed parts are ignored.
    pub fn decode(text: &str) -> Bindings {
        let mut b = Bindings::default();
        for part in text.split('|') {
            let Some((k, v)) = part.split_once('=') else {
                continue;
            };
            let Ok(idx) = k.parse::<usize>() else {
                continue;
            };
            if idx >= ACTION_COUNT {
                continue;
            }
            let code = v.trim();
            if code.is_empty() {
                continue;
            }
            b.primary[idx] = code.to_string();
        }
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_cover_every_action_once() {
        let b = Bindings::default();
        for a in ALL_ACTIONS {
            assert!(!b.primary_of(a).is_empty(), "{:?} unbound", a);
            let p = b.primary_of(a).to_string();
            assert_eq!(b.action_for(&p), Some(a), "{:?} primary not resolvable", a);
            if let Some(alt) = b.alt_of(a) {
                let alt = alt.to_string();
                assert_eq!(b.action_for(&alt), Some(a), "{:?} alt not resolvable", a);
            }
        }
    }

    #[test]
    fn arrow_keys_are_movement_aliases() {
        let b = Bindings::default();
        assert_eq!(b.action_for("ArrowUp"), Some(Action::Forward));
        assert_eq!(b.action_for("ArrowLeft"), Some(Action::Left));
        assert_eq!(b.action_for("KeyW"), Some(Action::Forward));
        assert_eq!(b.action_for("Nope"), None);
    }

    #[test]
    fn rebinding_moves_the_key_over() {
        let mut b = Bindings::default();
        // Give Forward a key that Back currently owns.
        b.set(Action::Forward, "KeyS");
        assert_eq!(b.action_for("KeyS"), Some(Action::Forward));
        // Back must not also claim it.
        assert_ne!(b.action_for("KeyS"), Some(Action::Back));
        assert!(!b.primary_of(Action::Back).is_empty(), "Back should fall back to its alias");
    }

    #[test]
    fn encode_decode_round_trips() {
        let mut b = Bindings::default();
        b.set(Action::Forward, "KeyI");
        b.set(Action::Reload, "KeyR");
        let text = b.encode();
        let back = Bindings::decode(&text);
        assert_eq!(back.primary_of(Action::Forward), "KeyI");
        assert_eq!(back.primary_of(Action::Reload), "KeyR");
        assert_eq!(back.primary_of(Action::Pause), "Escape");
    }

    #[test]
    fn bad_persistence_text_is_ignored() {
        let b = Bindings::decode("garbage||9=KeyR|999=KeyX|=KeyQ|12=");
        assert_eq!(b.primary_of(Action::Reload), "KeyR");
        assert_eq!(b.primary_of(Action::Pause), "Escape");
    }

    #[test]
    fn pretty_labels_are_human_readable() {
        assert_eq!(pretty_code("KeyW"), "W");
        assert_eq!(pretty_code("Digit3"), "3");
        assert_eq!(pretty_code("Space"), "SPACE");
        assert_eq!(pretty_code("ArrowUp"), "UP");
        assert_eq!(pretty_code("ShiftLeft"), "SHIFT");
    }
}
