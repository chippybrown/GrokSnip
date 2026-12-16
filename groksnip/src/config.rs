//! User settings. Missing keys keep the defaults, which match GrokSnip.ahk:
//! middle button, Caps Lock + left button, 8px threshold, 40 tabs, 120ms.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::geom::MouseButton;

pub const DEFAULT_THRESHOLD: i32 = 8;
pub const DEFAULT_MIN_SNIP: i32 = 5;
pub const DEFAULT_TAB_MAX: u32 = 40;
pub const DEFAULT_TAB_WAIT_MS: u64 = 120;
pub const DEFAULT_CHAT_MARGIN: i32 = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Modifier {
    Ctrl,
    Alt,
    Shift,
    Super,
    CapsLock,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hotkey {
    /// No extra keyboard trigger.
    None,
    /// Hold `modifier` and drag `button`. Drawing starts on button press.
    ModifierDrag {
        modifier: Modifier,
        button: MouseButton,
    },
    /// A chord such as Ctrl+Shift+S. Pressing it arms one left-button drag.
    Chord {
        modifiers: Vec<Modifier>,
        key: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// `middle`, `right`, `left`, or `none`.
    pub mouse_trigger: String,
    /// `capslock+left` (default) or `none`.
    pub modifier_drag: String,
    /// Optional chord, for example `ctrl+shift+s`. `none` disables it.
    pub hotkey: String,
    pub drag_threshold_px: i32,
    pub min_snip_px: i32,
    pub tab_search_max: u32,
    pub tab_search_wait_ms: u64,
    pub chat_click_margin_px: i32,
    /// Linux: open pointer devices under `/dev/input`. Off unless opted in.
    pub evdev: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            mouse_trigger: "middle".to_string(),
            modifier_drag: "capslock+left".to_string(),
            hotkey: "none".to_string(),
            drag_threshold_px: DEFAULT_THRESHOLD,
            min_snip_px: DEFAULT_MIN_SNIP,
            tab_search_max: DEFAULT_TAB_MAX,
            tab_search_wait_ms: DEFAULT_TAB_WAIT_MS,
            chat_click_margin_px: DEFAULT_CHAT_MARGIN,
            evdev: false,
        }
    }
}

impl Config {
    pub fn load(path: Option<&Path>) -> Result<Self> {
        let path = match path {
            Some(path) => path.to_path_buf(),
            None => match default_config_path() {
                Some(path) => path,
                None => return Ok(Self::default()),
            },
        };
        if !path.exists() {
            return Ok(Self::default());
        }
        let text =
            fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        let cfg: Self =
            toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        Ok(cfg.sanitised())
    }

    /// Write the commented template if the file is not already there.
    pub fn write_template_if_missing() -> Result<Option<PathBuf>> {
        let Some(path) = default_config_path() else {
            return Ok(None);
        };
        if path.exists() {
            return Ok(Some(path));
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, TEMPLATE)?;
        Ok(Some(path))
    }

    fn sanitised(mut self) -> Self {
        if self.drag_threshold_px < 1 {
            self.drag_threshold_px = DEFAULT_THRESHOLD;
        }
        if self.min_snip_px < 1 {
            self.min_snip_px = DEFAULT_MIN_SNIP;
        }
        if self.tab_search_max == 0 {
            self.tab_search_max = DEFAULT_TAB_MAX;
        }
        if self.chat_click_margin_px < 0 {
            self.chat_click_margin_px = DEFAULT_CHAT_MARGIN;
        }
        self
    }

    pub fn mouse_button(&self) -> Option<MouseButton> {
        let name = self.mouse_trigger.trim();
        if name.is_empty() || name.eq_ignore_ascii_case("none") {
            None
        } else {
            MouseButton::parse(name)
        }
    }

    pub fn modifier_drag(&self) -> Option<Hotkey> {
        parse_hotkey(&self.modifier_drag).modifier_drag()
    }

    pub fn chord(&self) -> Option<Hotkey> {
        match parse_hotkey(&self.hotkey) {
            Hotkey::Chord { modifiers, key } => Some(Hotkey::Chord { modifiers, key }),
            _ => None,
        }
    }
}

impl Hotkey {
    fn modifier_drag(self) -> Option<Hotkey> {
        match self {
            Hotkey::ModifierDrag { .. } => Some(self),
            _ => None,
        }
    }
}

pub fn parse_hotkey(text: &str) -> Hotkey {
    let text = text.trim();
    if text.is_empty() || text.eq_ignore_ascii_case("none") {
        return Hotkey::None;
    }
    let parts: Vec<&str> = text
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    if parts.is_empty() {
        return Hotkey::None;
    }
    let (last, mods) = parts.split_last().unwrap();
    let modifiers: Vec<Modifier> = mods
        .iter()
        .filter_map(|part| parse_modifier(part))
        .collect();
    if modifiers.len() != mods.len() {
        return Hotkey::None;
    }
    if let Some(button) = MouseButton::parse(last) {
        if modifiers.len() == 1 {
            return Hotkey::ModifierDrag {
                modifier: modifiers.into_iter().next().unwrap(),
                button,
            };
        }
        return Hotkey::None;
    }
    if modifiers.is_empty() {
        return Hotkey::None;
    }
    let key = last.to_ascii_lowercase();
    if key.chars().count() != 1 && !is_named_key(&key) {
        return Hotkey::None;
    }
    Hotkey::Chord { modifiers, key }
}

fn parse_modifier(text: &str) -> Option<Modifier> {
    match text.to_ascii_lowercase().as_str() {
        "ctrl" | "control" | "cmd" | "command" => Some(Modifier::Ctrl),
        "alt" | "option" | "opt" => Some(Modifier::Alt),
        "shift" => Some(Modifier::Shift),
        "super" | "win" | "meta" | "commandorcontrol" => Some(Modifier::Super),
        "capslock" | "caps" => Some(Modifier::CapsLock),
        _ => None,
    }
}

fn is_named_key(key: &str) -> bool {
    matches!(
        key,
        "tab" | "space" | "enter" | "esc" | "escape" | "f1" | "f2" | "f3" | "f4"
    )
}

pub fn default_config_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("GROKSNIP_CONFIG") {
        return Some(PathBuf::from(path));
    }
    #[cfg(windows)]
    {
        let base = std::env::var_os("APPDATA")?;
        return Some(PathBuf::from(base).join("GrokSnip").join("config.toml"));
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME")?;
        return Some(
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("GrokSnip")
                .join("config.toml"),
        );
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            return Some(PathBuf::from(xdg).join("groksnip").join("config.toml"));
        }
        let home = std::env::var_os("HOME")?;
        Some(
            PathBuf::from(home)
                .join(".config")
                .join("groksnip")
                .join("config.toml"),
        )
    }
}

const TEMPLATE: &str = r#"# GrokSnip configuration. Delete this file to restore the defaults.

# Mouse button that starts a snip when held and dragged.
# middle, right, left, or none.
mouse_trigger = "middle"

# Hold a key and drag a mouse button. The default matches the AutoHotkey script:
# hold Caps Lock and drag with the left button. Set to "none" to turn it off.
modifier_drag = "capslock+left"

# Optional global keyboard shortcut that arms one left-button drag.
# Examples: "ctrl+shift+s", "alt+s". "none" turns it off.
# On Wayland this process cannot register a global shortcut. Bind
# `groksnip --snip` in your desktop's keyboard settings instead.
hotkey = "none"

# Pixels of movement before a held button counts as a drag. A shorter
# middle-button press is passed through as a normal click.
drag_threshold_px = 8

# Drawn boxes smaller than this on either side are ignored.
min_snip_px = 5

# Most tabs to flip through in one browser window. macOS selects the tab
# directly and does not use this.
tab_search_max = 40

# Milliseconds to wait after each Ctrl+Tab for the window title to change.
tab_search_wait_ms = 120

# Click this many pixels above the bottom centre of the chat window,
# or one eighth of the window height when that is smaller.
chat_click_margin_px = 60

# Linux only. Watch the middle button via /dev/input (the evdev interface).
# You must be in the `input` group. GrokSnip only opens devices that look
# like mice, but that group can also read other input devices, including
# keyboards. Leave this false unless you want the middle-button gesture on
# Wayland and accept that access.
evdev = false
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_autohotkey_script() {
        let cfg = Config::default();
        assert_eq!(cfg.mouse_button(), Some(MouseButton::Middle));
        assert_eq!(
            cfg.modifier_drag(),
            Some(Hotkey::ModifierDrag {
                modifier: Modifier::CapsLock,
                button: MouseButton::Left,
            })
        );
        assert_eq!(cfg.chord(), None);
        assert_eq!(cfg.drag_threshold_px, 8);
        assert_eq!(cfg.tab_search_max, 40);
        assert_eq!(cfg.tab_search_wait_ms, 120);
        assert!(!cfg.evdev);
    }

    #[test]
    fn parses_a_partial_file_and_a_chord() {
        let cfg: Config = toml::from_str(
            r#"
            mouse_trigger = "none"
            hotkey = "ctrl+shift+s"
            drag_threshold_px = 12
            "#,
        )
        .unwrap();
        assert_eq!(cfg.mouse_button(), None);
        assert_eq!(cfg.modifier_drag().is_some(), true);
        assert_eq!(
            cfg.chord(),
            Some(Hotkey::Chord {
                modifiers: vec![Modifier::Ctrl, Modifier::Shift],
                key: "s".to_string(),
            })
        );
        assert_eq!(cfg.drag_threshold_px, 12);
        assert_eq!(cfg.tab_search_max, 40);
    }

    #[test]
    fn none_and_garbage_hotkeys() {
        assert_eq!(parse_hotkey("none"), Hotkey::None);
        assert_eq!(parse_hotkey(""), Hotkey::None);
        assert_eq!(parse_hotkey("not a hotkey"), Hotkey::None);
        assert!(matches!(
            parse_hotkey("alt+left"),
            Hotkey::ModifierDrag {
                modifier: Modifier::Alt,
                button: MouseButton::Left,
            }
        ));
    }

    #[test]
    fn sanitises_zero_threshold() {
        let cfg = Config {
            drag_threshold_px: 0,
            min_snip_px: 0,
            tab_search_max: 0,
            chat_click_margin_px: -3,
            ..Config::default()
        }
        .sanitised();
        assert_eq!(cfg.drag_threshold_px, DEFAULT_THRESHOLD);
        assert_eq!(cfg.min_snip_px, DEFAULT_MIN_SNIP);
        assert_eq!(cfg.tab_search_max, DEFAULT_TAB_MAX);
        assert_eq!(cfg.chat_click_margin_px, DEFAULT_CHAT_MARGIN);
    }
}
