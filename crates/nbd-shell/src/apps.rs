//! XDG application discovery and launching via GIO.

use std::collections::HashSet;

use gtk::prelude::*;

#[derive(Clone, Debug)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub icon: Option<gio::Icon>,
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
            info,
        });
    }

    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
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
    /// Basenames of `/proc/<pid>/exe` links.
    pub executables: Vec<String>,
    /// Full command lines joined by spaces.
    pub command_lines: Vec<String>,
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
            let dir = entry.path();
            if let Ok(exe) = std::fs::read_link(dir.join("exe")) {
                if let Some(name) = exe.file_name() {
                    snapshot
                        .executables
                        .push(name.to_string_lossy().into_owned());
                }
            }
            if let Ok(raw) = std::fs::read(dir.join("cmdline")) {
                let line = String::from_utf8_lossy(&raw)
                    .split('\0')
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                if !line.is_empty() {
                    snapshot.command_lines.push(line);
                }
            }
        }
        snapshot
    }

    /// True when the application appears to have at least one process.
    /// Matches the executable basename, or the desktop id for wrappers such
    /// as Flatpak and Electron launchers.
    pub fn is_running(&self, executable: &str, app_id: &str) -> bool {
        let exe_name = std::path::Path::new(executable)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| executable.to_string());
        let stem = app_id.trim_end_matches(".desktop");
        let id_match =
            !stem.is_empty() && self.command_lines.iter().any(|line| line.contains(stem));

        let exe_match = !exe_name.is_empty()
            && exe_name != "flatpak"
            && self.executables.iter().any(|exe| exe == &exe_name);

        exe_match || id_match
    }
}

/// Returns the ids of applications that currently have running processes.
pub fn running_ids(apps: &[AppEntry]) -> Vec<String> {
    let snapshot = ProcessSnapshot::capture();
    apps.iter()
        .filter(|app| {
            let executable = app.info.executable().to_string_lossy().into_owned();
            snapshot.is_running(&executable, &app.id)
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

    fn snapshot(executables: &[&str], command_lines: &[&str]) -> ProcessSnapshot {
        ProcessSnapshot {
            executables: executables.iter().map(|s| s.to_string()).collect(),
            command_lines: command_lines.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn detects_by_executable_basename() {
        let snap = snapshot(&["firefox", "bash"], &["/usr/lib/firefox/firefox"]);
        assert!(snap.is_running("/usr/lib/firefox/firefox", "firefox.desktop"));
        assert!(!snap.is_running("/usr/bin/code", "code.desktop"));
    }

    #[test]
    fn detects_flatpak_and_electron_wrappers_by_id() {
        let snap = snapshot(
            &["flatpak"],
            &["flatpak run org.telegram.desktop", "code --unity-launch"],
        );
        assert!(snap.is_running("/usr/bin/flatpak", "org.telegram.desktop"));
        assert!(snap.is_running("/usr/bin/flatpak", "code.desktop"));
    }

    #[test]
    fn empty_snapshot_matches_nothing() {
        let snap = ProcessSnapshot::default();
        assert!(!snap.is_running("/usr/bin/firefox", "firefox.desktop"));
        assert!(!snap.is_running("", ""));
    }
}
