//! Integration with existing Linux services (DESIGN.md §7.5).
//!
//! NBD does not implement hardware or system control itself: it talks to
//! NetworkManager, BlueZ, UPower, power-profiles-daemon, logind, KWin or
//! GNOME night light settings, sysfs backlight, and PipeWire/PulseAudio.
//! Every backend is optional; when a service is unavailable its control is
//! hidden instead of failing.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use gio::prelude::*;
use glib::prelude::ToVariant;

const NM: &str = "org.freedesktop.NetworkManager";
const NM_PATH: &str = "/org/freedesktop/NetworkManager";
const NM_IFACE: &str = "org.freedesktop.NetworkManager";

const UPOWER: &str = "org.freedesktop.UPower";
const UPOWER_PATH: &str = "/org/freedesktop/UPower/devices/DisplayDevice";
const UPOWER_IFACE: &str = "org.freedesktop.UPower.Device";

const BLUEZ_ADAPTER: &str = "/org/bluez/hci0";
const BLUEZ_IFACE: &str = "org.bluez.Adapter1";

const POWER_PROFILES: &str = "net.hadess.PowerProfiles";
const POWER_PROFILES_PATH: &str = "/net/hadess/PowerProfiles";

const NIGHT_LIGHT: &str = "org.kde.KWin.NightLight";
const NIGHT_LIGHT_PATH: &str = "/org/kde/KWin/NightLight";

const LOGIN1: &str = "org.freedesktop.login1";
const LOGIN1_PATH: &str = "/org/freedesktop/login1";
const LOGIN1_IFACE: &str = "org.freedesktop.login1.Manager";

const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const CALL_TIMEOUT_MS: i32 = 1_000;

fn bus(kind: gio::BusType) -> Option<gio::DBusConnection> {
    gio::bus_get_sync(kind, gio::Cancellable::NONE).ok()
}

pub fn session_bus() -> Option<gio::DBusConnection> {
    bus(gio::BusType::Session)
}

pub fn system_bus() -> Option<gio::DBusConnection> {
    bus(gio::BusType::System)
}

fn call(
    conn: &gio::DBusConnection,
    bus_name: &str,
    path: &str,
    iface: &str,
    method: &str,
    params: Option<&glib::Variant>,
    reply: Option<&glib::VariantTy>,
) -> Result<glib::Variant, glib::Error> {
    if let Some(params) = params {
        // Catch non-tuple parameters in development; GLib would only emit a
        // critical and return a null variant, which aborts when unwrapped.
        debug_assert!(
            params.is_type(glib::VariantTy::TUPLE),
            "D-Bus parameters must be a tuple variant"
        );
    }
    conn.call_sync(
        Some(bus_name),
        path,
        iface,
        method,
        params,
        reply,
        gio::DBusCallFlags::NONE,
        CALL_TIMEOUT_MS,
        gio::Cancellable::NONE,
    )
}

fn get_prop(
    conn: &gio::DBusConnection,
    bus_name: &str,
    path: &str,
    iface: &str,
    prop: &str,
) -> Option<glib::Variant> {
    let reply = call(
        conn,
        bus_name,
        path,
        PROPERTIES,
        "Get",
        Some(&(iface, prop).to_variant()),
        Some(glib::VariantTy::new("(v)").ok()?),
    )
    .ok()?;
    let (value,): (glib::Variant,) = reply.get()?;
    Some(value)
}

fn set_prop(
    conn: &gio::DBusConnection,
    bus_name: &str,
    path: &str,
    iface: &str,
    prop: &str,
    value: &glib::Variant,
) -> Result<(), glib::Error> {
    call(
        conn,
        bus_name,
        path,
        PROPERTIES,
        "Set",
        Some(&(iface, prop, value).to_variant()),
        None,
    )
    .map(|_| ())
}

fn has_owner(conn: &gio::DBusConnection, name: &str) -> bool {
    call(
        conn,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "NameHasOwner",
        Some(&(name,).to_variant()),
        Some(glib::VariantTy::new("(b)").expect("static signature")),
    )
    .ok()
    .and_then(|reply| reply.get::<(bool,)>())
    .map(|(owned,)| owned)
    .unwrap_or(false)
}

fn proxy(bus_type: gio::BusType, name: &str, path: &str, iface: &str) -> Option<gio::DBusProxy> {
    let conn = bus(bus_type)?;
    if !has_owner(&conn, name) {
        return None;
    }
    gio::DBusProxy::new_sync(
        &conn,
        gio::DBusProxyFlags::NONE,
        None,
        Some(name),
        path,
        iface,
        gio::Cancellable::NONE,
    )
    .ok()
}

/// Forwards D-Bus property changes to a main-thread callback.
///
/// The signal handler must be `Send + Sync`, while GTK widgets are not, so
/// changes are bridged through an async channel into a local future.
pub fn subscribe_changes<F: Fn() + 'static>(proxy: &gio::DBusProxy, callback: F) {
    let (tx, rx) = async_channel::unbounded::<()>();
    proxy.connect_g_properties_changed(move |_, _, _| {
        let _ = tx.try_send(());
    });
    glib::MainContext::default().spawn_local(async move {
        while rx.recv().await.is_ok() {
            callback();
        }
    });
}

// ---------------------------------------------------------------------------
// Network (NetworkManager)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct NetworkState {
    pub available: bool,
    pub wifi_enabled: bool,
    pub connectivity: u32,
    pub kind: String,
}

pub fn network_proxy() -> Option<gio::DBusProxy> {
    proxy(gio::BusType::System, NM, NM_PATH, NM_IFACE)
}

pub fn network_state() -> NetworkState {
    let Some(conn) = system_bus() else {
        return NetworkState::default();
    };
    if !has_owner(&conn, NM) {
        return NetworkState::default();
    }
    let wifi_enabled = get_prop(&conn, NM, NM_PATH, NM_IFACE, "WirelessEnabled")
        .and_then(|v| v.get::<bool>())
        .unwrap_or(false);
    let connectivity = get_prop(&conn, NM, NM_PATH, NM_IFACE, "Connectivity")
        .and_then(|v| v.get::<u32>())
        .unwrap_or(0);
    let kind_raw = get_prop(&conn, NM, NM_PATH, NM_IFACE, "PrimaryConnectionType")
        .and_then(|v| v.get::<String>())
        .unwrap_or_default();
    let kind = match kind_raw.as_str() {
        "802-11-wireless" => "Wi-Fi".to_string(),
        "802-3-ethernet" => "Ethernet".to_string(),
        "" => "Disconnected".to_string(),
        other => other.to_string(),
    };
    NetworkState {
        available: true,
        wifi_enabled,
        connectivity,
        kind,
    }
}

pub fn connectivity_label(connectivity: u32) -> &'static str {
    match connectivity {
        4 => "Online",
        3 => "Limited",
        2 => "Captive portal",
        1 => "Offline",
        _ => "Unknown",
    }
}

pub fn set_wifi(enabled: bool) -> Result<(), glib::Error> {
    let conn = system_bus().ok_or_else(no_bus)?;
    set_prop(
        &conn,
        NM,
        NM_PATH,
        NM_IFACE,
        "WirelessEnabled",
        &enabled.to_variant(),
    )
}

// ---------------------------------------------------------------------------
// Bluetooth (BlueZ)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct BluetoothState {
    pub available: bool,
    pub powered: bool,
}

pub fn bluetooth_state() -> BluetoothState {
    let Some(conn) = system_bus() else {
        return BluetoothState::default();
    };
    if !has_owner(&conn, "org.bluez") {
        return BluetoothState::default();
    }
    let powered = get_prop(&conn, "org.bluez", BLUEZ_ADAPTER, BLUEZ_IFACE, "Powered")
        .and_then(|v| v.get::<bool>())
        .unwrap_or(false);
    BluetoothState {
        available: true,
        powered,
    }
}

pub fn set_bluetooth(powered: bool) -> Result<(), glib::Error> {
    let conn = system_bus().ok_or_else(no_bus)?;
    set_prop(
        &conn,
        "org.bluez",
        BLUEZ_ADAPTER,
        BLUEZ_IFACE,
        "Powered",
        &powered.to_variant(),
    )
}

// ---------------------------------------------------------------------------
// Power profile (power-profiles-daemon)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct PowerProfileState {
    pub available: bool,
    pub active: String,
    pub profiles: Vec<String>,
}

pub fn power_profile_state() -> PowerProfileState {
    let Some(conn) = system_bus() else {
        return PowerProfileState::default();
    };
    if !has_owner(&conn, POWER_PROFILES) {
        return PowerProfileState::default();
    }
    let active = get_prop(
        &conn,
        POWER_PROFILES,
        POWER_PROFILES_PATH,
        POWER_PROFILES,
        "ActiveProfile",
    )
    .and_then(|v| v.get::<String>())
    .unwrap_or_default();
    let profiles = get_prop(
        &conn,
        POWER_PROFILES,
        POWER_PROFILES_PATH,
        POWER_PROFILES,
        "Profiles",
    )
    .and_then(|v| v.get::<Vec<std::collections::HashMap<String, glib::Variant>>>())
    .map(|entries| {
        entries
            .iter()
            .filter_map(|entry| entry.get("Profile").and_then(|v| v.get::<String>()))
            .collect()
    })
    .unwrap_or_default();
    PowerProfileState {
        available: true,
        active,
        profiles,
    }
}

pub fn set_power_profile(profile: &str) -> Result<(), glib::Error> {
    let conn = system_bus().ok_or_else(no_bus)?;
    set_prop(
        &conn,
        POWER_PROFILES,
        POWER_PROFILES_PATH,
        POWER_PROFILES,
        "ActiveProfile",
        &profile.to_variant(),
    )
}

// ---------------------------------------------------------------------------
// Night light (KWin, falling back to GNOME color settings)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct NightLightState {
    pub available: bool,
    pub enabled: bool,
}

fn gnome_night_light() -> Option<gio::Settings> {
    let source = gio::SettingsSchemaSource::default()?;
    let schema = source.lookup("org.gnome.settings-daemon.plugins.color", true)?;
    Some(gio::Settings::new_full(
        &schema,
        None::<&gio::SettingsBackend>,
        None,
    ))
}

fn gnome_night_light_enabled(settings: &gio::Settings) -> Option<bool> {
    let has_key = settings
        .settings_schema()
        .map(|schema| schema.has_key("night-light-enabled"))
        .unwrap_or(false);
    has_key.then(|| settings.boolean("night-light-enabled"))
}

pub fn night_light_state() -> NightLightState {
    if let Some(conn) = session_bus() {
        if has_owner(&conn, NIGHT_LIGHT) {
            let enabled = get_prop(&conn, NIGHT_LIGHT, NIGHT_LIGHT_PATH, NIGHT_LIGHT, "enabled")
                .and_then(|v| v.get::<bool>())
                .unwrap_or(false);
            return NightLightState {
                available: true,
                enabled,
            };
        }
    }
    if let Some(settings) = gnome_night_light() {
        if let Some(enabled) = gnome_night_light_enabled(&settings) {
            return NightLightState {
                available: true,
                enabled,
            };
        }
    }
    NightLightState::default()
}

pub fn set_night_light(enabled: bool) -> Result<(), glib::Error> {
    if let Some(conn) = session_bus() {
        if has_owner(&conn, NIGHT_LIGHT)
            && set_prop(
                &conn,
                NIGHT_LIGHT,
                NIGHT_LIGHT_PATH,
                NIGHT_LIGHT,
                "enabled",
                &enabled.to_variant(),
            )
            .is_ok()
        {
            return Ok(());
        }
    }
    if let Some(settings) = gnome_night_light() {
        let has_key = settings
            .settings_schema()
            .map(|schema| schema.has_key("night-light-enabled"))
            .unwrap_or(false);
        if has_key {
            return settings
                .set_boolean("night-light-enabled", enabled)
                .map_err(|err| glib::Error::new(glib::FileError::Failed, &err.to_string()));
        }
    }
    Err(glib::Error::new(
        glib::FileError::Failed,
        "night light control unavailable",
    ))
}

// ---------------------------------------------------------------------------
// Brightness (sysfs backlight)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Brightness {
    path: PathBuf,
    pub current: u32,
    pub max: u32,
}

pub fn brightness() -> Option<Brightness> {
    let entries = fs::read_dir("/sys/class/backlight").ok()?;
    for entry in entries.flatten() {
        let dir = entry.path();
        let brightness_path = dir.join("brightness");
        if !is_writable(&brightness_path) {
            continue;
        }
        let current = fs::read_to_string(&brightness_path)
            .ok()?
            .trim()
            .parse()
            .ok()?;
        let max = fs::read_to_string(dir.join("max_brightness"))
            .ok()?
            .trim()
            .parse()
            .ok()?;
        if max == 0 {
            continue;
        }
        return Some(Brightness {
            path: brightness_path,
            current,
            max,
        });
    }
    None
}

fn is_writable(path: &std::path::Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let Ok(meta) = fs::metadata(path) else {
            return false;
        };
        // Best-effort: the file exists and is a regular file. Actual writes
        // may still be denied by permissions and are handled by the caller.
        meta.is_file() && meta.mode() & 0o222 != 0
    }
    #[cfg(not(unix))]
    {
        path.exists()
    }
}

pub fn set_brightness(brightness: &Brightness, value: u32) -> Result<(), std::io::Error> {
    fs::write(&brightness.path, value.clamp(1, brightness.max).to_string())
}

// ---------------------------------------------------------------------------
// Battery (UPower)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct BatteryState {
    pub present: bool,
    pub percentage: f64,
    pub state: u32,
    pub time_to_empty: i64,
    pub time_to_full: i64,
}

pub fn battery_proxy() -> Option<gio::DBusProxy> {
    proxy(gio::BusType::System, UPOWER, UPOWER_PATH, UPOWER_IFACE)
}

pub fn battery_state() -> BatteryState {
    let Some(conn) = system_bus() else {
        return BatteryState::default();
    };
    if !has_owner(&conn, UPOWER) {
        return BatteryState::default();
    }
    let present = get_prop(&conn, UPOWER, UPOWER_PATH, UPOWER_IFACE, "IsPresent")
        .and_then(|v| v.get::<bool>())
        .unwrap_or(false);
    let percentage = get_prop(&conn, UPOWER, UPOWER_PATH, UPOWER_IFACE, "Percentage")
        .and_then(|v| v.get::<f64>())
        .unwrap_or(0.0);
    let state = get_prop(&conn, UPOWER, UPOWER_PATH, UPOWER_IFACE, "State")
        .and_then(|v| v.get::<u32>())
        .unwrap_or(0);
    let time_to_empty = get_prop(&conn, UPOWER, UPOWER_PATH, UPOWER_IFACE, "TimeToEmpty")
        .and_then(|v| v.get::<i64>())
        .unwrap_or(0);
    let time_to_full = get_prop(&conn, UPOWER, UPOWER_PATH, UPOWER_IFACE, "TimeToFull")
        .and_then(|v| v.get::<i64>())
        .unwrap_or(0);
    BatteryState {
        present,
        percentage,
        state,
        time_to_empty,
        time_to_full,
    }
}

pub fn battery_state_label(state: u32) -> &'static str {
    match state {
        1 => "Charging",
        2 => "Discharging",
        3 => "Empty",
        4 => "Fully charged",
        5 => "Charging (pending)",
        6 => "Discharging (pending)",
        _ => "Unknown",
    }
}

/// Formats a UPower duration in seconds as `2h 10m` / `45m`.
pub fn format_duration(seconds: i64) -> String {
    if seconds <= 0 {
        return String::new();
    }
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    if hours > 0 {
        format!("{hours}h {minutes:02}m")
    } else {
        format!("{minutes}m")
    }
}

// ---------------------------------------------------------------------------
// Session actions (logind)
// ---------------------------------------------------------------------------

pub fn can_suspend() -> bool {
    can("CanSuspend")
}

pub fn can_reboot() -> bool {
    can("CanReboot")
}

pub fn can_power_off() -> bool {
    can("CanPowerOff")
}

fn can(method: &str) -> bool {
    let Some(conn) = system_bus() else {
        return false;
    };
    call(
        &conn,
        LOGIN1,
        LOGIN1_PATH,
        LOGIN1_IFACE,
        method,
        None,
        Some(glib::VariantTy::new("(s)").expect("static signature")),
    )
    .ok()
    .and_then(|reply| reply.get::<(String,)>())
    .map(|(answer,)| answer == "yes" || answer == "challenge")
    .unwrap_or(false)
}

pub fn lock_session() {
    if let Some(conn) = system_bus() {
        let _ = call(
            &conn,
            LOGIN1,
            LOGIN1_PATH,
            LOGIN1_IFACE,
            "LockSessions",
            None,
            None,
        );
    }
}

pub fn suspend() {
    let _ = logind_action("Suspend");
}

pub fn reboot() {
    let _ = logind_action("Reboot");
}

pub fn power_off() {
    let _ = logind_action("PowerOff");
}

fn logind_action(method: &str) -> Result<glib::Variant, glib::Error> {
    let conn = system_bus().ok_or_else(no_bus)?;
    // D-Bus method parameters must be a tuple even for a single argument.
    call(
        &conn,
        LOGIN1,
        LOGIN1_PATH,
        LOGIN1_IFACE,
        method,
        Some(&(true,).to_variant()),
        None,
    )
}

fn no_bus() -> glib::Error {
    glib::Error::new(glib::FileError::Failed, "no D-Bus connection")
}

// ---------------------------------------------------------------------------
// Audio (PipeWire via wpctl, PulseAudio via pactl)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
pub struct AudioState {
    pub available: bool,
    pub volume: u8,
    pub muted: bool,
}

fn command_output(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if output.status.success() {
        Some(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        None
    }
}

pub fn audio_state() -> AudioState {
    if let Some(text) = command_output("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]) {
        if let Some((volume, muted)) = parse_wpctl_volume(&text) {
            return AudioState {
                available: true,
                volume,
                muted,
            };
        }
    }
    let volume_text = command_output("pactl", &["get-sink-volume", "@DEFAULT_SINK@"]);
    let mute_text = command_output("pactl", &["get-sink-mute", "@DEFAULT_SINK@"]);
    match (volume_text, mute_text) {
        (Some(volume_text), Some(mute_text)) => AudioState {
            available: true,
            volume: parse_pactl_volume(&volume_text).unwrap_or(0),
            muted: mute_text.trim().ends_with("yes"),
        },
        _ => AudioState::default(),
    }
}

fn parse_wpctl_volume(text: &str) -> Option<(u8, bool)> {
    let mut parts = text.split_whitespace();
    if parts.next()? != "Volume:" {
        return None;
    }
    let value: f64 = parts.next()?.parse().ok()?;
    let muted = text.contains("[MUTED]");
    Some(((value * 100.0).round().clamp(0.0, 100.0) as u8, muted))
}

fn parse_pactl_volume(text: &str) -> Option<u8> {
    let percent_index = text.find('%')?;
    let prefix = &text[..percent_index];
    let number = prefix.split_whitespace().last()?;
    number.parse::<u32>().ok().map(|v| v.min(100) as u8)
}

pub fn set_audio_volume(percent: u8) {
    let percent = percent.min(100);
    if command_output(
        "wpctl",
        &["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{percent}%")],
    )
    .is_none()
    {
        let _ = command_output(
            "pactl",
            &["set-sink-volume", "@DEFAULT_SINK@", &format!("{percent}%")],
        );
    }
}

pub fn toggle_audio_mute() {
    if command_output("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]).is_none() {
        let _ = command_output("pactl", &["set-sink-mute", "@DEFAULT_SINK@", "toggle"]);
    }
}

pub fn volume_icon_candidates(volume: u8, muted: bool) -> &'static [&'static str] {
    if muted || volume == 0 {
        &["audio-volume-muted-symbolic", "audio-volume-muted"]
    } else if volume < 34 {
        &["audio-volume-low-symbolic", "audio-volume-low"]
    } else if volume < 67 {
        &["audio-volume-medium-symbolic", "audio-volume-medium"]
    } else {
        &["audio-volume-high-symbolic", "audio-volume-high"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wpctl_output() {
        assert_eq!(parse_wpctl_volume("Volume: 0.42\n"), Some((42, false)));
        assert_eq!(
            parse_wpctl_volume("Volume: 1.00 [MUTED]\n"),
            Some((100, true))
        );
        assert_eq!(parse_wpctl_volume("garbage"), None);
    }

    #[test]
    fn parses_pactl_output() {
        let text = "Volume: front-left: 65536 / 100% / 0.00 dB,   front-right: 32768 / 50% / -18.06 dB\n balance 0.00";
        assert_eq!(parse_pactl_volume(text), Some(100));
    }

    #[test]
    fn connectivity_labels() {
        assert_eq!(connectivity_label(4), "Online");
        assert_eq!(connectivity_label(1), "Offline");
        assert_eq!(connectivity_label(99), "Unknown");
    }

    #[test]
    fn formats_durations() {
        assert_eq!(format_duration(0), "");
        assert_eq!(format_duration(45 * 60), "45m");
        assert_eq!(format_duration(2 * 3600 + 10 * 60), "2h 10m");
    }

    #[test]
    fn volume_icon_follows_level() {
        assert_eq!(
            volume_icon_candidates(0, false)[0],
            "audio-volume-muted-symbolic"
        );
        assert_eq!(
            volume_icon_candidates(20, false)[0],
            "audio-volume-low-symbolic"
        );
        assert_eq!(
            volume_icon_candidates(50, false)[0],
            "audio-volume-medium-symbolic"
        );
        assert_eq!(
            volume_icon_candidates(90, false)[0],
            "audio-volume-high-symbolic"
        );
        assert_eq!(
            volume_icon_candidates(90, true)[0],
            "audio-volume-muted-symbolic"
        );
    }
}
