//! Persistent shell preferences in `$XDG_CONFIG_HOME/nbd/config.toml`.
//!
//! The format is a deliberately small TOML subset (`[section]`, `key = value`
//! with strings, integers, booleans, and string arrays). Unknown keys and
//! malformed lines are ignored on read and preserved on write, so a
//! hand-edited file keeps its comments and settings. Writes are atomic
//! (temporary file + rename) and use defaults for any value that cannot be
//! parsed, so a broken file can never prevent NBD from starting.

use std::fs;
use std::path::PathBuf;

use nbd_tokens::ThemeMode;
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

/// Appearance choices made at runtime. `None` means "not set", so command
/// line flags and desktop settings can still apply.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppearancePrefs {
    pub theme: Option<ThemeMode>,
    pub reduced_motion: Option<bool>,
    pub reduced_decoration: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Prefs {
    pub dock: DockPrefs,
    pub appearance: AppearancePrefs,
}

impl Prefs {
    /// Reads preferences from disk, falling back to defaults per field.
    pub fn load() -> Self {
        let Some(path) = config_path() else {
            return Self::default();
        };
        Self::load_from(&path)
    }

    fn load_from(path: &std::path::Path) -> Self {
        match fs::read_to_string(path) {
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

            match section.as_str() {
                "dock" => match key {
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
                },
                "appearance" => match key {
                    "theme" => {
                        if let Some(mode) = ThemeMode::parse(value) {
                            prefs.appearance.theme = Some(mode);
                        }
                    }
                    "reduced-motion" => {
                        if let Ok(enabled) = value.parse::<bool>() {
                            prefs.appearance.reduced_motion = Some(enabled);
                        }
                    }
                    "reduced-decoration" => {
                        if let Ok(enabled) = value.parse::<bool>() {
                            prefs.appearance.reduced_decoration = Some(enabled);
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        prefs
    }

    /// Renders a fresh document. Used by tests; `save` merges into the
    /// existing file instead so comments and unknown keys survive.
    pub fn to_toml(&self) -> String {
        merge("", self)
    }

    /// Writes preferences to disk atomically, preserving unknown keys and
    /// comments from the existing file. Errors are logged by the caller.
    pub fn save(&self) -> Result<(), std::io::Error> {
        let path = config_path()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no config dir"))?;
        self.save_to(&path)
    }

    fn save_to(&self, path: &std::path::Path) -> Result<(), std::io::Error> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let existing = fs::read_to_string(path).unwrap_or_default();
        let rendered = if existing.trim().is_empty() {
            self.to_toml()
        } else {
            merge(&existing, self)
        };

        // Write next to the target and rename so a crash can never leave a
        // half-written config file.
        let tmp = path.with_extension(format!("toml.{}.tmp", std::process::id()));
        fs::write(&tmp, rendered)?;
        fs::rename(&tmp, path).inspect_err(|_| {
            let _ = fs::remove_file(&tmp);
        })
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

/// Known keys with their rendered values. `None` values are omitted so an
/// unset appearance choice does not overwrite the document.
fn entries(prefs: &Prefs) -> Vec<(&'static str, &'static str, String)> {
    let mut entries = vec![
        (
            "dock",
            "position",
            format!("\"{}\"", prefs.dock.position.as_str()),
        ),
        ("dock", "icon-size", prefs.dock.icon_size.to_string()),
        ("dock", "auto-hide", prefs.dock.auto_hide.to_string()),
        ("dock", "only-running", prefs.dock.only_running.to_string()),
    ];
    if let Some(pinned) = &prefs.dock.pinned {
        entries.push(("dock", "pinned", format_string_array(pinned)));
    }
    if let Some(theme) = prefs.appearance.theme {
        entries.push(("appearance", "theme", format!("\"{}\"", theme.as_str())));
    }
    if let Some(reduced) = prefs.appearance.reduced_motion {
        entries.push(("appearance", "reduced-motion", reduced.to_string()));
    }
    if let Some(reduced) = prefs.appearance.reduced_decoration {
        entries.push(("appearance", "reduced-decoration", reduced.to_string()));
    }
    entries
}

/// Rewrites known keys in place and appends missing ones, keeping every
/// other line (comments, unknown sections and keys) untouched.
pub fn merge(existing: &str, prefs: &Prefs) -> String {
    let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();
    let entries = entries(prefs);
    let mut written = vec![false; entries.len()];
    let mut section = String::new();

    for line in lines.iter_mut() {
        let trimmed = line.trim();
        if let Some(name) = trimmed.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name.trim().to_string();
            continue;
        }
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, _)) = trimmed.split_once('=') else {
            continue;
        };
        let key = key.trim().to_string();
        for (index, (entry_section, entry_key, value)) in entries.iter().enumerate() {
            if *entry_section == section && *entry_key == key {
                *line = format!("{key} = {value}");
                written[index] = true;
            }
        }
    }

    for (index, (entry_section, key, value)) in entries.iter().enumerate() {
        if written[index] {
            continue;
        }
        let header = lines
            .iter()
            .position(|line| line.trim() == format!("[{entry_section}]"));
        match header {
            Some(header) => {
                let mut insert_at = header + 1;
                for (index, line) in lines.iter().enumerate().skip(header + 1) {
                    let trimmed = line.trim();
                    if trimmed.starts_with('[') {
                        break;
                    }
                    if !trimmed.is_empty() {
                        insert_at = index + 1;
                    }
                }
                lines.insert(insert_at, format!("{key} = {value}"));
            }
            None => {
                if !lines.is_empty() && !lines.last().map(|l| l.trim().is_empty()).unwrap_or(true) {
                    lines.push(String::new());
                }
                lines.push(format!("[{entry_section}]"));
                lines.push(format!("{key} = {value}"));
            }
        }
    }

    let mut out = lines.join("\n");
    out.push('\n');
    out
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

    fn full_prefs() -> Prefs {
        Prefs {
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
            appearance: AppearancePrefs {
                theme: Some(ThemeMode::Light),
                reduced_motion: Some(true),
                reduced_decoration: Some(false),
            },
        }
    }

    #[test]
    fn roundtrips_through_toml() {
        let prefs = full_prefs();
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
        assert_eq!(prefs.appearance, AppearancePrefs::default());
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

    #[test]
    fn parses_appearance_section() {
        let prefs = Prefs::parse(
            "[appearance]\ntheme = \"high-contrast\"\nreduced-motion = true\nreduced-decoration = true\n",
        );
        assert_eq!(prefs.appearance.theme, Some(ThemeMode::HighContrast));
        assert_eq!(prefs.appearance.reduced_motion, Some(true));
        assert_eq!(prefs.appearance.reduced_decoration, Some(true));
    }

    #[test]
    fn merge_preserves_comments_and_unknown_keys() {
        let existing = "# my config\n[dock]\n# keep this comment\nposition = \"bottom\"\ncustom-key = 42\n\n[other]\nfoo = \"bar\"\n";
        let merged = merge(existing, &full_prefs());
        assert!(merged.contains("# my config"));
        assert!(merged.contains("# keep this comment"));
        assert!(merged.contains("custom-key = 42"));
        assert!(merged.contains("[other]"));
        assert!(merged.contains("foo = \"bar\""));
        assert!(merged.contains("position = \"left\""));
        assert!(merged.contains("icon-size = 32"));
        assert!(merged.contains("[appearance]"));
        assert!(merged.contains("theme = \"light\""));
        // Values are updated, not duplicated.
        assert_eq!(merged.matches("position =").count(), 1);
        assert_eq!(merged.matches("[dock]").count(), 1);
    }

    #[test]
    fn merge_adds_missing_keys_to_existing_sections() {
        let existing = "[dock]\nposition = \"top\"\n\n[appearance]\ntheme = \"dark\"\n";
        let merged = merge(existing, &full_prefs());
        let dock_section: Vec<&str> = merged
            .lines()
            .skip_while(|l| *l != "[dock]")
            .take_while(|l| !l.starts_with("[appearance]"))
            .collect();
        assert!(dock_section.contains(&"icon-size = 32"));
        let appearance_section: Vec<&str> = merged
            .lines()
            .skip_while(|l| *l != "[appearance]")
            .collect();
        assert!(appearance_section.contains(&"theme = \"light\""));
        assert!(appearance_section.contains(&"reduced-motion = true"));
    }

    #[test]
    fn merge_omits_unset_appearance_values() {
        let prefs = Prefs::default();
        let merged = merge("[appearance]\ntheme = \"light\"\ncustom = true\n", &prefs);
        // Unset values do not clobber what is already there.
        assert!(merged.contains("theme = \"light\""));
        assert!(merged.contains("custom = true"));
        assert!(!merged.contains("reduced-motion"));
    }

    #[test]
    fn save_is_atomic_and_preserves_existing_content() {
        let dir = std::env::temp_dir().join(format!("nbd-prefs-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(
            &path,
            "# hand written\n[dock]\nposition = \"bottom\"\nmy-key = \"kept\"\n",
        )
        .unwrap();

        full_prefs().save_to(&path).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# hand written"));
        assert!(text.contains("my-key = \"kept\""));
        assert!(text.contains("position = \"left\""));
        assert_eq!(Prefs::load_from(&path), full_prefs());
        // The temporary file is renamed away, not left behind.
        assert!(!dir.read_dir().unwrap().any(|entry| entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".tmp")));
        let _ = std::fs::remove_dir_all(dir);
    }
}
