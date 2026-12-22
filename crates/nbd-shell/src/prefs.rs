//! Persistent shell preferences in `$XDG_CONFIG_HOME/nbd/config.toml`.
//!
//! The format is a deliberately small TOML subset (`[section]`, `key = value`
//! with strings, integers, and booleans). Unknown keys and malformed lines are
//! ignored so a hand-edited file can never prevent NBD from starting; defaults
//! are used instead.

use std::fs;
use std::path::PathBuf;

use nbd_ui::widgets::DockPosition;

pub const DEFAULT_ICON_SIZE: i32 = 24;
pub const MIN_ICON_SIZE: i32 = 16;
pub const MAX_ICON_SIZE: i32 = 48;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DockPrefs {
    pub position: DockPosition,
    pub icon_size: i32,
    pub auto_hide: bool,
    /// Show only currently running applications in the dock.
    pub only_running: bool,
    /// Pinned application ids. `None` means "use the built-in defaults".
    pub pinned: Option<Vec<String>>,
}

impl Default for DockPrefs {
    fn default() -> Self {
        Self {
            position: DockPosition::Bottom,
            icon_size: DEFAULT_ICON_SIZE,
            auto_hide: false,
            only_running: false,
            pinned: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Prefs {
    pub dock: DockPrefs,
}

impl Prefs {
    /// Reads preferences from disk, falling back to defaults per field.
    pub fn load() -> Self {
        let Some(path) = config_path() else {
            return Self::default();
        };
        match fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text),
            Err(_) => Self::default(),
        }
    }

    pub fn parse(text: &str) -> Self {
        let mut prefs = Self::default();
        let mut section = String::new();

        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                section = name.trim().to_string();
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let value = value.trim().trim_matches('"');

            if section == "dock" {
                match key {
                    "position" => {
                        if let Some(position) = DockPosition::parse(value) {
                            prefs.dock.position = position;
                        }
                    }
                    "icon-size" => {
                        if let Ok(size) = value.parse::<i32>() {
                            prefs.dock.icon_size = size.clamp(MIN_ICON_SIZE, MAX_ICON_SIZE);
                        }
                    }
                    "auto-hide" => {
                        if let Ok(enabled) = value.parse::<bool>() {
                            prefs.dock.auto_hide = enabled;
                        }
                    }
                    "only-running" => {
                        if let Ok(enabled) = value.parse::<bool>() {
                            prefs.dock.only_running = enabled;
                        }
                    }
                    "pinned" => {
                        prefs.dock.pinned = Some(parse_string_array(value));
                    }
                    _ => {}
                }
            }
        }
        prefs
    }

    pub fn to_toml(&self) -> String {
        let mut text = format!(
            "# NBD shell preferences. Edited by the Control Center.\n\
             [dock]\n\
             position = \"{}\"\n\
             icon-size = {}\n\
             auto-hide = {}\n\
             only-running = {}\n",
            self.dock.position.as_str(),
            self.dock.icon_size,
            self.dock.auto_hide,
            self.dock.only_running
        );
        if let Some(pinned) = &self.dock.pinned {
            text.push_str(&format!("pinned = {}\n", format_string_array(pinned)));
        }
        text
    }

    /// Writes preferences to disk. Errors are logged by the caller.
    pub fn save(&self) -> Result<(), std::io::Error> {
        let path = config_path()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no config dir"))?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, self.to_toml())
    }
}

/// Returns `$XDG_CONFIG_HOME/nbd/config.toml` or `~/.config/nbd/config.toml`.
pub fn config_path() -> Option<PathBuf> {
    let base = match std::env::var_os("XDG_CONFIG_HOME") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => PathBuf::from(std::env::var_os("HOME")?).join(".config"),
    };
    Some(base.join("nbd").join("config.toml"))
}

/// Parses `["a", "b"]` into owned strings. Tolerates missing brackets and
/// stray whitespace; entries are never allowed to contain quotes.
fn parse_string_array(value: &str) -> Vec<String> {
    let inner = value
        .strip_prefix('[')
        .and_then(|v| v.strip_suffix(']'))
        .unwrap_or(value);
    inner
        .split(',')
        .map(|entry| entry.trim().trim_matches('"').to_string())
        .filter(|entry| !entry.is_empty())
        .collect()
}

fn format_string_array(values: &[String]) -> String {
    let entries: Vec<String> = values
        .iter()
        .map(|value| format!("\"{}\"", value.replace('"', "")))
        .collect();
    format!("[{}]", entries.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_through_toml() {
        let prefs = Prefs {
            dock: DockPrefs {
                position: DockPosition::Left,
                icon_size: 32,
                auto_hide: true,
                only_running: true,
                pinned: Some(vec![
                    "firefox.desktop".to_string(),
                    "org.gnome.Terminal.desktop".to_string(),
                ]),
            },
        };
        assert_eq!(Prefs::parse(&prefs.to_toml()), prefs);
    }

    #[test]
    fn ignores_unknown_and_malformed_input() {
        let prefs = Prefs::parse(
            "garbage line\n[other]\nposition = \"left\"\n[dock]\nposition = \"nope\"\nicon-size = 999\n",
        );
        assert_eq!(prefs.dock.position, DockPosition::Bottom);
        assert_eq!(prefs.dock.icon_size, MAX_ICON_SIZE);
        assert!(!prefs.dock.auto_hide);
        assert_eq!(prefs.dock.pinned, None);
    }

    #[test]
    fn parses_pinned_array() {
        let prefs = Prefs::parse("[dock]\npinned = [\"a.desktop\", \"b.desktop\"]\n");
        assert_eq!(
            prefs.dock.pinned,
            Some(vec!["a.desktop".to_string(), "b.desktop".to_string()])
        );
        let empty = Prefs::parse("[dock]\npinned = []\n");
        assert_eq!(empty.dock.pinned, Some(Vec::new()));
    }

    #[test]
    fn defaults_without_file() {
        let prefs = Prefs::parse("");
        assert_eq!(prefs.dock, DockPrefs::default());
        assert_eq!(prefs.dock.position, DockPosition::Bottom);
    }
}
