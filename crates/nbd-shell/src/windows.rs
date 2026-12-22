//! Open-window tracking for the dock.
//!
//! The portable source is the compositor's toplevel list
//! (`wlr-foreign-toplevel-management`), which not every compositor exposes.
//! On KWin the window manager can be queried over D-Bus, so the dock shows
//! applications that actually have a window instead of every background
//! process. Where no window source exists the shell falls back to process
//! inspection (`crate::apps`).

use std::collections::{HashMap, HashSet};

use glib::prelude::ToVariant;

use crate::apps::AppProbe;

const KWIN: &str = "org.kde.KWin";
const WINDOWS_RUNNER: &str = "/WindowsRunner";
const RUNNER_IFACE: &str = "org.kde.krunner1";
const CALL_TIMEOUT_MS: i32 = 1_000;

/// One application window as reported by the compositor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowInfo {
    /// Compositor window id (KWin UUID), used to focus the window.
    pub uuid: String,
    /// Desktop file name, usually without the `.desktop` suffix
    /// (for example `org.kde.konsole`).
    pub desktop_file: String,
    /// `WM_CLASS` / Wayland app id (for example `org.kde.konsole`).
    pub resource_class: String,
    /// Panels, docks, tooltips and other non-application windows.
    pub skip_taskbar: bool,
}

/// Lists application windows through KWin's D-Bus interfaces. Returns
/// `None` when KWin is not available, so callers can fall back.
pub fn list_windows() -> Option<Vec<WindowInfo>> {
    let connection = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
    let reply = connection
        .call_sync(
            Some(KWIN),
            WINDOWS_RUNNER,
            RUNNER_IFACE,
            "Match",
            Some(&("",).to_variant()),
            Some(glib::VariantTy::new("(a(sssida{sv}))").ok()?),
            gio::DBusCallFlags::NONE,
            CALL_TIMEOUT_MS,
            gio::Cancellable::NONE,
        )
        .ok()?;

    let uuids = parse_match_uuids(&reply);
    let mut windows = Vec::with_capacity(uuids.len());
    for uuid in uuids {
        if let Some(info) = window_info(&connection, &uuid) {
            windows.push(info);
        }
    }
    Some(windows)
}

fn window_info(connection: &gio::DBusConnection, uuid: &str) -> Option<WindowInfo> {
    let reply = connection
        .call_sync(
            Some(KWIN),
            "/KWin",
            KWIN,
            "getWindowInfo",
            Some(&(uuid,).to_variant()),
            Some(glib::VariantTy::new("(a{sv})").ok()?),
            gio::DBusCallFlags::NONE,
            CALL_TIMEOUT_MS,
            gio::Cancellable::NONE,
        )
        .ok()?;
    let (properties,) = reply.get::<(HashMap<String, glib::Variant>,)>()?;
    let mut info = parse_window_info(&properties);
    info.uuid = uuid.to_string();
    Some(info)
}

/// Asks the compositor to focus an existing window. Returns an error when
/// KWin rejects the request (for example because the window just closed).
pub fn activate(uuid: &str) -> Result<(), glib::Error> {
    let connection = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)?;
    connection
        .call_sync(
            Some(KWIN),
            WINDOWS_RUNNER,
            RUNNER_IFACE,
            "Run",
            Some(&(format!("0_{{{uuid}}}"), "").to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            CALL_TIMEOUT_MS,
            gio::Cancellable::NONE,
        )
        .map(|_| ())
}

/// Extracts unique window UUIDs from the Windows runner's `Match` reply.
/// The runner returns the same window several times with different
/// relevance scores.
pub fn parse_match_uuids(reply: &glib::Variant) -> Vec<String> {
    type Entry = (
        String,
        String,
        String,
        i32,
        f64,
        HashMap<String, glib::Variant>,
    );
    let Some((entries,)) = reply.get::<(Vec<Entry>,)>() else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut uuids = Vec::new();
    for (id, ..) in entries {
        let uuid = id
            .strip_prefix("0_{")
            .and_then(|rest| rest.strip_suffix('}'))
            .unwrap_or(&id)
            .to_string();
        if seen.insert(uuid.clone()) {
            uuids.push(uuid);
        }
    }
    uuids
}

/// Reads the fields NBD cares about from KWin's window properties.
pub fn parse_window_info(properties: &HashMap<String, glib::Variant>) -> WindowInfo {
    let string = |key: &str| {
        properties
            .get(key)
            .and_then(|value| value.get::<String>())
            .unwrap_or_default()
    };
    WindowInfo {
        uuid: String::new(),
        desktop_file: string("desktopFile"),
        resource_class: string("resourceClass"),
        skip_taskbar: properties
            .get("skipTaskbar")
            .and_then(|value| value.get::<bool>())
            .unwrap_or(false),
    }
}

/// True when a window belongs to an application.
///
/// Matching is exact: the desktop file or the WM class equals the app's
/// desktop id (with or without one `.desktop` suffix) or its declared
/// `StartupWMClass`.
pub fn app_has_window(app: &AppProbe, window: &WindowInfo) -> bool {
    if window.skip_taskbar {
        return false;
    }
    let id = app.id.as_str();
    let stem = id.strip_suffix(".desktop").unwrap_or(id);
    let with_suffix = format!("{id}.desktop");

    let candidates = [id, stem, with_suffix.as_str()];
    let desktop = window.desktop_file.as_str();
    let class = window.resource_class.as_str();

    let id_match = candidates.iter().any(|candidate| {
        !candidate.is_empty()
            && (candidate.eq_ignore_ascii_case(desktop) || candidate.eq_ignore_ascii_case(class))
    });
    let wm_class_match = app
        .startup_wm_class
        .as_deref()
        .map(|wm_class| {
            !wm_class.is_empty()
                && (wm_class.eq_ignore_ascii_case(desktop) || wm_class.eq_ignore_ascii_case(class))
        })
        .unwrap_or(false);

    id_match || wm_class_match
}

/// Applications with at least one open window, paired with a window id
/// that can be focused. Each application is reported once, so the dock
/// cannot show duplicate entries.
pub fn running_apps(apps: &[AppProbe], windows: &[WindowInfo]) -> Vec<(String, String)> {
    apps.iter()
        .filter_map(|app| {
            windows
                .iter()
                .find(|window| app_has_window(app, window))
                .map(|window| (app.id.clone(), window.uuid.clone()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probe(id: &str, wm_class: Option<&str>) -> AppProbe {
        AppProbe {
            id: id.to_string(),
            executable: String::new(),
            startup_wm_class: wm_class.map(str::to_string),
        }
    }

    fn window(desktop: &str, class: &str, skip_taskbar: bool) -> WindowInfo {
        WindowInfo {
            uuid: format!("uuid-{desktop}"),
            desktop_file: desktop.to_string(),
            resource_class: class.to_string(),
            skip_taskbar,
        }
    }

    #[test]
    fn matches_desktop_file_with_and_without_suffix() {
        let app = probe("org.kde.konsole.desktop", None);
        assert!(app_has_window(
            &app,
            &window("org.kde.konsole", "konsole", false)
        ));
        assert!(app_has_window(
            &app,
            &window("org.kde.konsole.desktop", "", false)
        ));
        assert!(!app_has_window(
            &app,
            &window("org.kde.dolphin", "dolphin", false)
        ));
    }

    #[test]
    fn matches_ids_whose_suffix_is_part_of_the_name() {
        let app = probe("org.telegram.desktop.desktop", None);
        assert!(app_has_window(
            &app,
            &window("org.telegram.desktop", "", false)
        ));
        let app = probe("org.telegram.desktop", None);
        assert!(app_has_window(
            &app,
            &window("org.telegram.desktop", "", false)
        ));
    }

    #[test]
    fn matches_startup_wm_class_exactly() {
        let app = probe("code.desktop", Some("Code"));
        assert!(app_has_window(&app, &window("", "Code", false)));
        assert!(!app_has_window(&app, &window("", "Code - Insiders", false)));
        let app = probe("x.desktop", Some(""));
        assert!(!app_has_window(&app, &window("", "", false)));
    }

    #[test]
    fn ignores_non_application_windows() {
        let app = probe("org.kde.konsole.desktop", None);
        assert!(!app_has_window(
            &app,
            &window("org.kde.konsole", "konsole", true)
        ));
    }

    #[test]
    fn parses_unique_uuids_from_match_reply() {
        let entry = |id: &str| {
            (
                id.to_string(),
                "title".to_string(),
                "icon".to_string(),
                100,
                0.8,
                HashMap::<String, glib::Variant>::new(),
            )
        };
        let entries = vec![entry("0_{a}"), entry("0_{b}"), entry("0_{a}")];
        let reply = (entries,).to_variant();
        assert_eq!(parse_match_uuids(&reply), vec!["a", "b"]);
        assert!(parse_match_uuids(&42u32.to_variant()).is_empty());
    }

    #[test]
    fn parses_window_properties() {
        let mut properties = HashMap::new();
        properties.insert("desktopFile".to_string(), "org.kde.konsole".to_variant());
        properties.insert("resourceClass".to_string(), "konsole".to_variant());
        properties.insert("skipTaskbar".to_string(), true.to_variant());
        let info = parse_window_info(&properties);
        assert_eq!(info.desktop_file, "org.kde.konsole");
        assert_eq!(info.resource_class, "konsole");
        assert!(info.skip_taskbar);
    }

    #[test]
    fn running_apps_lists_each_app_once_with_a_window_id() {
        let apps = vec![
            probe("konsole.desktop", None),
            probe("dolphin.desktop", None),
            probe("ghost.desktop", None),
        ];
        let windows = vec![
            window("konsole", "konsole", false),
            window("konsole", "konsole", false),
            window("dolphin", "dolphin", false),
        ];
        assert_eq!(
            running_apps(&apps, &windows),
            vec![
                ("konsole.desktop".to_string(), "uuid-konsole".to_string()),
                ("dolphin.desktop".to_string(), "uuid-dolphin".to_string()),
            ]
        );
    }
}
