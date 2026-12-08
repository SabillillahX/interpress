//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-core/src/shortcuts.rs
//! Shortcut model and parsing

use crate::traits::HotkeyAction;
use crate::CoreResult;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Shortcut {
    pub modifiers: Vec<Modifier>,
    pub key: Key,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Modifier {
    Control,
    Shift,
    Alt,
    Super, // Meta/Windows key
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Key {
    Character(char),
    Function(u8), // F1-F12
    Escape,
    Tab,
    Space,
    Enter,
    Backspace,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    Insert,
    PrintScreen,
    ScrollLock,
    Pause,
    // Numpad
    NumLock,
    Numpad0,
    Numpad1,
    Numpad2,
    Numpad3,
    Numpad4,
    Numpad5,
    Numpad6,
    Numpad7,
    Numpad8,
    Numpad9,
    NumpadAdd,
    NumpadSubtract,
    NumpadMultiply,
    NumpadDivide,
    NumpadEnter,
    NumpadDecimal,
}

impl Shortcut {
    pub fn parse(binding: &str) -> CoreResult<Self> {
        // Parse format like "<Primary><Shift>T" or "Ctrl+Shift+T"
        let parts: Vec<&str> = binding
            .split(['+', '>'])
            .filter(|s| !s.is_empty())
            .collect();

        let mut modifiers = Vec::new();
        let mut key = None;

        for part in parts {
            let part = part.trim_matches('<').trim_matches('>');
            match part.to_lowercase().as_str() {
                "primary" | "control" | "ctrl" => modifiers.push(Modifier::Control),
                "shift" => modifiers.push(Modifier::Shift),
                "alt" => modifiers.push(Modifier::Alt),
                "super" | "meta" | "win" | "mod4" => modifiers.push(Modifier::Super),
                k if k.len() == 1 => {
                    key = Some(Key::Character(
                        k.chars().next().unwrap().to_uppercase().next().unwrap(),
                    ));
                }
                k if k.starts_with('f') && k.len() <= 3 => {
                    if let Ok(num) = k[1..].parse::<u8>() {
                        if (1..=12).contains(&num) {
                            key = Some(Key::Function(num));
                        }
                    }
                }
                "escape" | "esc" => key = Some(Key::Escape),
                "tab" => key = Some(Key::Tab),
                "space" => key = Some(Key::Space),
                "enter" | "return" => key = Some(Key::Enter),
                "backspace" => key = Some(Key::Backspace),
                "delete" | "del" => key = Some(Key::Delete),
                "home" => key = Some(Key::Home),
                "end" => key = Some(Key::End),
                "pageup" | "pgup" => key = Some(Key::PageUp),
                "pagedown" | "pgdn" => key = Some(Key::PageDown),
                "up" => key = Some(Key::Up),
                "down" => key = Some(Key::Down),
                "left" => key = Some(Key::Left),
                "right" => key = Some(Key::Right),
                _ => {}
            }
        }

        let key = key.ok_or_else(|| {
            crate::CoreError::Shortcut(format!("Invalid key in binding: {}", binding))
        })?;

        Ok(Self { modifiers, key })
    }

    pub fn to_gtk_accelerator(&self) -> String {
        let mut parts = Vec::new();
        for m in &self.modifiers {
            parts.push(match m {
                Modifier::Control => "<Primary>",
                Modifier::Shift => "<Shift>",
                Modifier::Alt => "<Alt>",
                Modifier::Super => "<Super>",
            });
        }
        let key_str = self.key_to_string();
        parts.push(&key_str);
        parts.join("")
    }

    pub fn to_display_string(&self) -> String {
        let mut parts: Vec<String> = self
            .modifiers
            .iter()
            .map(|m| m.display_name().to_string())
            .collect();
        parts.push(self.key.display_name());
        parts.join(" + ")
    }

    fn key_to_string(&self) -> String {
        match self.key {
            Key::Character(c) => c.to_string(),
            Key::Function(n) => format!("F{}", n),
            Key::Escape => "Escape".to_string(),
            Key::Tab => "Tab".to_string(),
            Key::Space => "space".to_string(),
            Key::Enter => "Return".to_string(),
            Key::Backspace => "BackSpace".to_string(),
            Key::Delete => "Delete".to_string(),
            Key::Home => "Home".to_string(),
            Key::End => "End".to_string(),
            Key::PageUp => "Page_Up".to_string(),
            Key::PageDown => "Page_Down".to_string(),
            Key::Up => "Up".to_string(),
            Key::Down => "Down".to_string(),
            Key::Left => "Left".to_string(),
            Key::Right => "Right".to_string(),
            Key::Insert => "Insert".to_string(),
            Key::PrintScreen => "Print".to_string(),
            Key::ScrollLock => "Scroll_Lock".to_string(),
            Key::Pause => "Pause".to_string(),
            Key::NumLock => "Num_Lock".to_string(),
            Key::Numpad0 => "KP_0".to_string(),
            Key::Numpad1 => "KP_1".to_string(),
            Key::Numpad2 => "KP_2".to_string(),
            Key::Numpad3 => "KP_3".to_string(),
            Key::Numpad4 => "KP_4".to_string(),
            Key::Numpad5 => "KP_5".to_string(),
            Key::Numpad6 => "KP_6".to_string(),
            Key::Numpad7 => "KP_7".to_string(),
            Key::Numpad8 => "KP_8".to_string(),
            Key::Numpad9 => "KP_9".to_string(),
            Key::NumpadAdd => "KP_Add".to_string(),
            Key::NumpadSubtract => "KP_Subtract".to_string(),
            Key::NumpadMultiply => "KP_Multiply".to_string(),
            Key::NumpadDivide => "KP_Divide".to_string(),
            Key::NumpadEnter => "KP_Enter".to_string(),
            Key::NumpadDecimal => "KP_Decimal".to_string(),
        }
    }
}

impl Modifier {
    pub fn display_name(&self) -> &'static str {
        match self {
            Modifier::Control => "Ctrl",
            Modifier::Shift => "Shift",
            Modifier::Alt => "Alt",
            Modifier::Super => "Super",
        }
    }
}

impl Key {
    pub fn display_name(&self) -> String {
        match self {
            Key::Character(c) => c.to_string(),
            Key::Function(n) => format!("F{}", n),
            Key::Escape => "Esc".to_string(),
            Key::Tab => "Tab".to_string(),
            Key::Space => "Space".to_string(),
            Key::Enter => "Enter".to_string(),
            Key::Backspace => "Backspace".to_string(),
            Key::Delete => "Del".to_string(),
            Key::Home => "Home".to_string(),
            Key::End => "End".to_string(),
            Key::PageUp => "PgUp".to_string(),
            Key::PageDown => "PgDn".to_string(),
            Key::Up => "↑".to_string(),
            Key::Down => "↓".to_string(),
            Key::Left => "←".to_string(),
            Key::Right => "→".to_string(),
            Key::Insert => "Ins".to_string(),
            Key::PrintScreen => "PrtSc".to_string(),
            Key::ScrollLock => "ScrLk".to_string(),
            Key::Pause => "Pause".to_string(),
            Key::NumLock => "NumLk".to_string(),
            Key::Numpad0 => "Num0".to_string(),
            Key::Numpad1 => "Num1".to_string(),
            Key::Numpad2 => "Num2".to_string(),
            Key::Numpad3 => "Num3".to_string(),
            Key::Numpad4 => "Num4".to_string(),
            Key::Numpad5 => "Num5".to_string(),
            Key::Numpad6 => "Num6".to_string(),
            Key::Numpad7 => "Num7".to_string(),
            Key::Numpad8 => "Num8".to_string(),
            Key::Numpad9 => "Num9".to_string(),
            Key::NumpadAdd => "+".to_string(),
            Key::NumpadSubtract => "-".to_string(),
            Key::NumpadMultiply => "*".to_string(),
            Key::NumpadDivide => "/".to_string(),
            Key::NumpadEnter => "Enter".to_string(),
            Key::NumpadDecimal => ".".to_string(),
        }
    }
}

/// Default shortcuts for actions
pub fn default_shortcuts() -> HashMap<HotkeyAction, String> {
    let mut map = HashMap::new();
    map.insert(HotkeyAction::Translate, "<Primary><Shift>T".to_string());
    map.insert(HotkeyAction::ToggleLive, "<Primary><Shift>L".to_string());
    map.insert(HotkeyAction::ToggleButton, "<Primary><Shift>B".to_string());
    map.insert(HotkeyAction::OpenSettings, "<Primary><Shift>S".to_string());
    map.insert(HotkeyAction::Quit, "<Primary><Shift>Q".to_string());
    map
}

/// Validate shortcut doesn't conflict with system reserved
pub fn validate_shortcut(binding: &str) -> CoreResult<()> {
    let reserved = [
        "<Primary><Alt>Delete", // Log out
        "<Primary><Alt>L",      // Lock screen
        "<Super>L",             // Lock screen
        "<Primary><Alt>T",      // Terminal
        "<Super>Space",         // Input source switch
        "<Alt>Tab",             // Window switch
        "<Alt><Shift>Tab",      // Reverse window switch
        "<Super>Tab",           // App switch
        "<Super><Shift>Tab",    // Reverse app switch
    ];

    if reserved.contains(&binding) {
        return Err(crate::CoreError::Shortcut(format!(
            "Binding '{}' is reserved by system",
            binding
        )));
    }

    // Check it parses
    Shortcut::parse(binding)?;
    Ok(())
}
