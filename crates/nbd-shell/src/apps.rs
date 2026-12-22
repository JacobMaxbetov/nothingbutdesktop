//! XDG application discovery and launching via GIO.

use std::collections::HashSet;

use gtk::prelude::*;

#[derive(Clone, Debug)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub icon: Option<gio::Icon>,
    /// `StartupWMClass` from the desktop file, when present. gio does not
    /// expose it, so it is read from the file during discovery.
    pub startup_wm_class: Option<String>,
    pub info: gio::AppInfo,
}

/// Returns visible installed applications, sorted by name.
pub fn discover_apps() -> Vec<AppEntry> {
    let mut apps = Vec::new();
    let mut seen = HashSet::new();

    for info in gio::AppInfo::all() {
        if !info.should_show() {
            continue;
        }
        let id = info.id().map(|s| s.to_string()).unwrap_or_default();
        let name = info.name().to_string();
        let command = info
            .commandline()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let key = format!("{id}|{name}|{command}");
        if !seen.insert(key) {
            continue;
        }
        apps.push(AppEntry {
            id: if id.is_empty() { name.clone() } else { id },
            subtitle: command,
            icon: info.icon(),
            name,
            startup_wm_class: None,
            info,
        });
    }

    // StartupWMClass is not exposed by gio; read it from the desktop file.
    for app in &mut apps {
        app.startup_wm_class = startup_wm_class(&app.id);
    }

    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

/// Looks up `StartupWMClass=` in the desktop file for an application id.
pub fn startup_wm_class(app_id: &str) -> Option<String> {
    let mut roots: Vec<std::path::PathBuf> = Vec::new();
    if let Some(data_home) = std::env::var_os("XDG_DATA_HOME") {
        roots.push(std::path::PathBuf::from(data_home).join("applications"));
    } else if let Some(home) = std::env::var_os("HOME") {
        roots.push(std::path::PathBuf::from(home).join(".local/share/applications"));
    }
    if let Some(data_dirs) = std::env::var_os("XDG_DATA_DIRS") {
        for dir in std::env::split_paths(&data_dirs) {
            roots.push(dir.join("applications"));
        }
    } else {
        roots.push(std::path::PathBuf::from("/usr/local/share/applications"));
        roots.push(std::path::PathBuf::from("/usr/share/applications"));
    }

    for root in roots {
        let path = root.join(app_id);
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        for line in text.lines() {
            if let Some(value) = line.strip_prefix("StartupWMClass=") {
                let value = value.trim();
                if !value.is_empty() {
                    return Some(value.to_string());
                }
            }
        }
    }
    None
}

/// Launches an application using the desktop's existing GIO launch context.
pub fn launch(info: &gio::AppInfo) -> Result<(), glib::Error> {
    info.launch(&[], None::<&gio::AppLaunchContext>)
}

/// A snapshot of running processes used to detect running applications.
/// Until compositor window tracking is available (foreign-toplevel), process
/// inspection is the portable source of truth.
#[derive(Clone, Debug, Default)]
pub struct ProcessSnapshot {
    /// Basenames of `argv[0]` for every process.
    pub argv0: Vec<String>,
    /// Flatpak application ids from `flatpak run <id>`.
    pub flatpak_apps: Vec<String>,
}

impl ProcessSnapshot {
    pub fn capture() -> Self {
        let mut snapshot = Self::default();
        let own_pid = std::process::id();
        let Ok(entries) = std::fs::read_dir("/proc") else {
            return snapshot;
        };
        for entry in entries.flatten() {
            let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse::<u32>().ok())
            else {
                continue;
            };
            if pid == own_pid {
                continue;
            }
            let Ok(raw) = std::fs::read(entry.path().join("cmdline")) else {
                continue;
            };
            let argv: Vec<String> = String::from_utf8_lossy(&raw)
                .split('\0')
                .filter(|part| !part.is_empty())
                .map(str::to_string)
                .collect();
            let Some(first) = argv.first() else {
                continue;
            };
            let argv0 = basename(first);
            if !argv0.is_empty() {
                snapshot.argv0.push(argv0);
            }
            if basename(first) == "flatpak" && argv.get(1).map(String::as_str) == Some("run") {
                if let Some(app_id) = argv.get(2) {
                    snapshot.flatpak_apps.push(app_id.clone());
                }
            }
        }
        snapshot
    }

    /// True when the application has at least one matching process.
    ///
    /// Matching is exact: `argv[0]` equals the executable basename (or the
    /// startup WM class), or the Flatpak application id equals the desktop
    /// id stem. Substring matches are deliberately not used; a process such
    /// as `python3 -X unicode x.py` must not make `code.desktop` look running.
    pub fn is_running(
        &self,
        executable: &str,
        app_id: &str,
        startup_wm_class: Option<&str>,
    ) -> bool {
        let exe_name = basename(executable);
        let stem = app_id.trim_end_matches(".desktop");

        // The flatpak launcher itself is a wrapper, not the application: only
        // its `run <app-id>` argument identifies the app.
        let argv0_match = !exe_name.is_empty()
            && exe_name != "flatpak"
            && self.argv0.iter().any(|arg| arg == &exe_name);

        // Flatpak ids may themselves end in `.desktop` (for example
        // `org.telegram.desktop`), so compare both the full id and the stem.
        let flatpak_match = !app_id.is_empty()
            && self
                .flatpak_apps
                .iter()
                .any(|app| app == app_id || app == stem);

        let wmclass_match = startup_wm_class
            .map(|wmclass| {
                !wmclass.is_empty()
                    && (self
                        .argv0
                        .iter()
                        .any(|arg| arg.eq_ignore_ascii_case(wmclass))
                        || self
                            .flatpak_apps
                            .iter()
                            .any(|app| app.eq_ignore_ascii_case(wmclass)))
            })
            .unwrap_or(false);

        argv0_match || flatpak_match || wmclass_match
    }
}

fn basename(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string())
}

/// Plain-data view of an application, safe to move to a worker thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppProbe {
    pub id: String,
    pub executable: String,
    pub startup_wm_class: Option<String>,
}

impl AppEntry {
    pub fn probe(&self) -> AppProbe {
        AppProbe {
            id: self.id.clone(),
            executable: self.info.executable().to_string_lossy().into_owned(),
            startup_wm_class: self.startup_wm_class.clone(),
        }
    }

    /// Identity used to de-duplicate dock entries: the WM class when known,
    /// otherwise the executable, otherwise the desktop id.
    pub fn identity(&self) -> String {
        identity_key(
            self.startup_wm_class.as_deref(),
            &self.info.executable(),
            &self.id,
        )
    }
}

fn identity_key(startup_wm_class: Option<&str>, executable: &std::path::Path, id: &str) -> String {
    if let Some(wm_class) = startup_wm_class {
        if !wm_class.is_empty() {
            return format!("wm:{}", wm_class.to_ascii_lowercase());
        }
    }
    if let Some(name) = executable.file_name() {
        let name = name.to_string_lossy().to_ascii_lowercase();
        if !name.is_empty() {
            return format!("exe:{name}");
        }
    }
    format!("id:{id}")
}

/// Returns the ids of applications that currently have running processes.
pub fn running_ids(probes: &[AppProbe], snapshot: &ProcessSnapshot) -> Vec<String> {
    probes
        .iter()
        .filter(|app| {
            snapshot.is_running(&app.executable, &app.id, app.startup_wm_class.as_deref())
        })
        .map(|app| app.id.clone())
        .collect()
}

/// Preferred pinned Dock IDs, in order. Only installed apps are included.
pub const FAVORITES: &[&str] = &[
    "org.gnome.Terminal.desktop",
    "org.kde.konsole.desktop",
    "org.freedesktop.Nautilus.desktop",
    "org.gnome.Nautilus.desktop",
    "org.mozilla.firefox.desktop",
    "firefox.desktop",
    "org.gnome.TextEditor.desktop",
    "code.desktop",
];

/// Selects favorites plus a small fallback set of installed applications.
pub fn dock_apps(apps: &[AppEntry], max: usize) -> Vec<&AppEntry> {
    let mut chosen: Vec<&AppEntry> = Vec::new();
    let mut used = HashSet::new();

    for favorite in FAVORITES {
        if chosen.len() >= max {
            break;
        }
        if let Some(app) = apps
            .iter()
            .find(|a| a.id == *favorite || a.id.starts_with(favorite.trim_end_matches(".desktop")))
        {
            if used.insert(app.id.clone()) {
                chosen.push(app);
            }
        }
    }

    for app in apps {
        if chosen.len() >= max {
            break;
        }
        if used.insert(app.id.clone()) {
            chosen.push(app);
        }
    }

    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(argv0: &[&str], flatpak_apps: &[&str]) -> ProcessSnapshot {
        ProcessSnapshot {
            argv0: argv0.iter().map(|s| s.to_string()).collect(),
            flatpak_apps: flatpak_apps.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn detects_by_exact_argv0_basename() {
        let snap = snapshot(&["firefox", "bash"], &[]);
        assert!(snap.is_running("/usr/lib/firefox/firefox", "firefox.desktop", None));
        assert!(!snap.is_running("/usr/bin/code", "code.desktop", None));
        // No substring matching: "code-insiders" is not "code".
        let snap = snapshot(&["code-insiders"], &[]);
        assert!(!snap.is_running("/usr/bin/code", "code.desktop", None));
    }

    #[test]
    fn does_not_match_app_id_as_a_substring_of_another_command() {
        // Reproduced bug: `python3 -X unicode x.py` made code.desktop match
        // because "code" is a substring of "unicode".
        let snap = snapshot(&["python3"], &[]);
        assert!(!snap.is_running("/usr/bin/code", "code.desktop", None));
    }

    #[test]
    fn detects_flatpak_by_exact_app_id() {
        let snap = snapshot(&["flatpak"], &["org.telegram.desktop"]);
        assert!(snap.is_running("/usr/bin/flatpak", "org.telegram.desktop", None));
        assert!(!snap.is_running("/usr/bin/flatpak", "org.telegram.desktop.extra", None));
        assert!(!snap.is_running("/usr/bin/flatpak", "org.telegram", None));
    }

    #[test]
    fn matches_startup_wm_class_exactly() {
        let snap = snapshot(&["electron", "SomeClass"], &[]);
        assert!(snap.is_running("/usr/bin/wrapper", "x.desktop", Some("electron")));
        assert!(snap.is_running("/usr/bin/wrapper", "x.desktop", Some("someclass")));
        assert!(!snap.is_running("/usr/bin/wrapper", "x.desktop", Some("elect")));
        assert!(!snap.is_running("/usr/bin/wrapper", "x.desktop", Some("")));
    }

    #[test]
    fn empty_snapshot_matches_nothing() {
        let snap = ProcessSnapshot::default();
        assert!(!snap.is_running("/usr/bin/firefox", "firefox.desktop", None));
        assert!(!snap.is_running("", "", None));
    }

    #[test]
    fn identity_prefers_wm_class_then_executable() {
        let path = std::path::Path::new("/usr/lib/firefox-esr/firefox-esr");
        assert_eq!(
            identity_key(Some("Firefox"), path, "firefox.desktop"),
            "wm:firefox"
        );
        assert_eq!(
            identity_key(None, path, "firefox.desktop"),
            "exe:firefox-esr"
        );
        assert_eq!(
            identity_key(Some(""), std::path::Path::new(""), "x.desktop"),
            "id:x.desktop"
        );
    }
}
