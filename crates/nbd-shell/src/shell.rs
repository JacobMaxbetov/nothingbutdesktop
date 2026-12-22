//! NBD 0.1 Wayland shell composition.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::{Rc, Weak};
use std::time::Duration;

use gtk::prelude::*;
use nbd_tokens::{MotionStep, NbdTheme, ThemeMode};
use nbd_ui::theme::ThemeContext;
use nbd_ui::widgets::{
    caption, divider, icon_button, icon_button_with_image, icon_image, label_with_class, meter,
    resolve_icon, slider, status_dot, ClockWidget, Dock, DockItem, DockPosition, Launcher,
    LauncherItem, NotificationCard, QuickTile, ResponsiveBox, Wallpaper,
};

use crate::apps::{self, AppEntry};
use crate::config::Config;
use crate::file_search;
use crate::layer_shell;
use crate::notifications::{self, NotificationServer};
use crate::prefs::{Prefs, MAX_ICON_SIZE, MIN_ICON_SIZE};
use crate::system::{self, Brightness};
use crate::windows;
use crate::worker;

const LAUNCHER_DOCK_ID: &str = "nbd:launcher";

struct MenuChecks {
    dark: gtk::CheckButton,
    light: gtk::CheckButton,
    contrast: gtk::CheckButton,
    reduced_decoration: gtk::CheckButton,
    reduced_motion: gtk::CheckButton,
}

/// Widgets owning the Control Center popover (DESIGN.md §7.5).
struct ControlCenter {
    date: gtk::Label,
    wifi: QuickTile,
    bluetooth: QuickTile,
    night_light: QuickTile,
    power: QuickTile,
    volume: gtk::Scale,
    mute_button: gtk::Button,
    mute_image: gtk::Image,
    brightness: Option<gtk::Scale>,
    battery_row: gtk::Box,
    battery_bar: gtk::ProgressBar,
    battery_label: gtk::Label,
    /// Guards programmatic widget updates from firing backend writes.
    updating: Cell<bool>,
}

/// Dock customization widgets shown in the Control Center.
struct DockControls {
    buttons: Vec<(DockPosition, gtk::ToggleButton)>,
    icon_scale: gtk::Scale,
    icon_value: gtk::Label,
    auto_hide: gtk::CheckButton,
    only_running: gtk::CheckButton,
    /// Guards programmatic updates from triggering handlers.
    updating: Cell<bool>,
}

/// A visible toast and its pending expiry timer.
struct Toast {
    widget: gtk::Box,
    timer: Option<glib::SourceId>,
}

/// Maximum number of toasts stacked at once. Older ones expire first.
const MAX_TOASTS: usize = 4;

pub struct Shell {
    window: gtk::ApplicationWindow,
    /// True when the shell runs as separate Wayland layer surfaces.
    layered: bool,
    panel_window: Option<gtk::ApplicationWindow>,
    dock_window: Option<gtk::ApplicationWindow>,
    launcher_window: Option<gtk::ApplicationWindow>,
    toast_window: Option<gtk::ApplicationWindow>,
    theme: Rc<ThemeContext>,
    dock: Dock,
    dock_revealer: gtk::Revealer,
    prefs: RefCell<Prefs>,
    save_debounce: RefCell<Option<glib::SourceId>>,
    dock_controls: DockControls,
    dock_pointer_near: Cell<bool>,
    launcher: Rc<Launcher>,
    launcher_backdrop: gtk::Box,
    launcher_open: Cell<bool>,
    close_timer: RefCell<Option<glib::SourceId>>,
    previous_focus: RefCell<Option<gtk::Widget>>,
    apps: RefCell<Vec<AppEntry>>,
    context_label: gtk::Label,
    clock: Rc<ClockWidget>,
    dot_scale: f64,
    last_clock_scale: Cell<f64>,
    checks: MenuChecks,
    updating_checks: Cell<bool>,
    cc: ControlCenter,
    network_label: gtk::Label,
    battery_label: gtk::Label,
    brightness_backend: RefCell<Option<Brightness>>,
    pinned: RefCell<Vec<String>>,
    running: RefCell<HashSet<String>>,
    /// App id -> compositor window id, used to focus instead of relaunching.
    window_ids: RefCell<HashMap<String, String>>,
    running_scan_in_flight: Cell<bool>,
    apps_reload_timer: RefCell<Option<glib::SourceId>>,
    file_generation: Cell<u64>,
    file_cancel: file_search::CancelToken,
    cc_generation: Cell<u64>,
    volume_debounce: RefCell<Option<glib::SourceId>>,
    brightness_debounce: RefCell<Option<glib::SourceId>>,
    notifications: Option<Rc<NotificationServer>>,
    notification_badge: gtk::Label,
    notification_list: gtk::Box,
    notification_empty: gtk::Label,
    toasts: gtk::Box,
    toast_cards: RefCell<HashMap<u32, Toast>>,
    toast_order: RefCell<VecDeque<u32>>,
    dnd: gtk::CheckButton,
    /// D-Bus proxies whose signals feed the panel; kept alive here.
    watchers: RefCell<Vec<gio::DBusProxy>>,
}

impl Shell {
    pub fn new(app: &gtk::Application, config: Config) -> Rc<Self> {
        let theme = ThemeContext::new(config.theme);
        let tokens = theme.get();
        let prefs = Prefs::load();

        let app_handle = app.clone();
        let new_window = move || {
            gtk::ApplicationWindow::builder()
                .application(&app_handle)
                .decorated(false)
                .build()
        };

        // Layer surfaces are used on Wayland compositors that support them;
        // --windowed (start_fullscreen == false) always keeps one window.
        let layered = config.start_fullscreen && layer_shell::is_supported();

        let window = new_window();
        window.add_css_class("nbd-window");
        if !layered {
            window.set_default_size(1280, 800);
            if config.start_fullscreen {
                window.fullscreen();
            }
        }

        // Top panel
        let panel = gtk::Box::new(gtk::Orientation::Horizontal, tokens.spacing.s4);
        panel.add_css_class("nbd-panel");
        panel.set_hexpand(true);
        panel.set_height_request(tokens.spacing.s10);
        panel.update_property(&[gtk::accessible::Property::Label("Top panel")]);

        let left = gtk::Box::new(gtk::Orientation::Horizontal, tokens.spacing.s3);
        left.append(&status_dot(&tokens, true));
        left.append(&caption("01", "nbd-panel-text"));
        left.append(&divider(&tokens, gtk::Orientation::Vertical));
        left.append(&caption("NBD", "nbd-panel-text"));
        let super_icon = resolve_icon(&[
            "view-app-grid-symbolic",
            "start-here-symbolic",
            "start-here",
            "applications-system-symbolic",
        ]);
        let super_button = icon_button(&super_icon, "Super menu", || {});
        left.append(&super_button);
        panel.append(&left);

        let context_label = label_with_class("Desktop", "nbd-panel-context");
        context_label.set_hexpand(true);
        context_label.set_halign(gtk::Align::Center);
        panel.append(&context_label);

        let right = gtk::Box::new(gtk::Orientation::Horizontal, tokens.spacing.s4);
        let network_label = caption("", "nbd-panel-text");
        right.append(&network_label);
        let battery_label = caption("", "nbd-panel-text");
        battery_label.set_visible(false);
        right.append(&battery_label);
        let panel_clock = caption("--:--", "nbd-panel-text");
        right.append(&panel_clock);
        let cc_icon = resolve_icon(&[
            "preferences-system-symbolic",
            "preferences-system",
            "emblem-system-symbolic",
        ]);
        let cc_button = icon_button(&cc_icon, "Control Center", || {});
        right.append(&cc_button);

        let notif_button = gtk::Button::new();
        notif_button.add_css_class("nbd-icon-button");
        notif_button.set_tooltip_text(Some("Notifications"));
        notif_button.update_property(&[gtk::accessible::Property::Label("Notifications")]);
        let notif_button_content = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        notif_button_content.append(&icon_image(&["notifications-symbolic", "alarm-symbolic"]));
        let notification_badge = label_with_class("0", "nbd-badge");
        notification_badge.set_visible(false);
        notif_button_content.append(&notification_badge);
        notif_button.set_child(Some(&notif_button_content));
        right.append(&notif_button);

        let notifications = NotificationServer::start();
        panel.append(&right);

        // Control Center popover
        let popover = gtk::Popover::new();
        popover.set_parent(&cc_button);
        popover.add_css_class("nbd-popover");
        let content = gtk::Box::new(gtk::Orientation::Vertical, tokens.spacing.s3);
        content.add_css_class("nbd-cc");
        popover.set_child(Some(&content));

        let header = gtk::Box::new(gtk::Orientation::Horizontal, tokens.spacing.s2);
        let cc_title = caption("CONTROL CENTER", "nbd-cc-title");
        cc_title.set_hexpand(true);
        header.append(&cc_title);
        let cc_date = label_with_class("", "nbd-cc-meta");
        cc_date.set_halign(gtk::Align::End);
        header.append(&cc_date);
        content.append(&header);

        let tiles = gtk::Grid::builder()
            .column_spacing(tokens.spacing.s2)
            .row_spacing(tokens.spacing.s2)
            .column_homogeneous(true)
            .row_homogeneous(true)
            .build();
        let wifi_tile = QuickTile::new("Wi-Fi", "…", || {});
        let bluetooth_tile = QuickTile::new("Bluetooth", "…", || {});
        let night_light_tile = QuickTile::new("Night light", "…", || {});
        let power_tile = QuickTile::new("Power", "…", || {});
        tiles.attach(wifi_tile.widget(), 0, 0, 1, 1);
        tiles.attach(bluetooth_tile.widget(), 1, 0, 1, 1);
        tiles.attach(night_light_tile.widget(), 0, 1, 1, 1);
        tiles.attach(power_tile.widget(), 1, 1, 1, 1);
        content.append(&tiles);

        content.append(&divider(&tokens, gtk::Orientation::Horizontal));

        // Audio
        let volume_row = gtk::Box::new(gtk::Orientation::Horizontal, tokens.spacing.s2);
        let (mute_button, mute_image) = icon_button_with_image(
            &resolve_icon(&["audio-volume-high-symbolic", "audio-volume-high"]),
            "Mute",
            || {},
        );
        let volume_scale = slider(0.0, 100.0, 1.0);
        volume_scale.update_property(&[gtk::accessible::Property::Label("Volume")]);
        volume_row.append(&mute_button);
        volume_row.append(&volume_scale);
        content.append(&volume_row);

        // Brightness (only when a writable backlight exists)
        let brightness_scale = if system::brightness().is_some() {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, tokens.spacing.s2);
            row.append(&nbd_ui::widgets::icon_image(&[
                "display-brightness-symbolic",
                "display-brightness",
                "brightness-high-symbolic",
            ]));
            let scale = slider(1.0, 100.0, 1.0);
            scale.update_property(&[gtk::accessible::Property::Label("Brightness")]);
            row.append(&scale);
            content.append(&row);
            Some(scale)
        } else {
            None
        };

        // Battery
        let battery_row = gtk::Box::new(gtk::Orientation::Horizontal, tokens.spacing.s2);
        battery_row.append(&caption("BAT", "nbd-cc-title"));
        let battery_bar = meter();
        battery_bar.set_hexpand(true);
        battery_row.append(&battery_bar);
        let cc_battery_label = label_with_class("", "nbd-cc-meta");
        battery_row.append(&cc_battery_label);
        battery_row.set_visible(false);
        content.append(&battery_row);

        content.append(&divider(&tokens, gtk::Orientation::Horizontal));

        // Dock customization
        content.append(&caption("DOCK", "nbd-cc-title"));
        let dock_position_row = gtk::Box::new(gtk::Orientation::Horizontal, tokens.spacing.s2);
        dock_position_row.set_homogeneous(true);
        content.append(&dock_position_row);
        let mut dock_buttons = Vec::new();
        for position in DockPosition::all() {
            let label = match position {
                DockPosition::Bottom => "B",
                DockPosition::Top => "T",
                DockPosition::Left => "L",
                DockPosition::Right => "R",
            };
            let button = gtk::ToggleButton::with_label(label);
            button.add_css_class("nbd-menu-item");
            button.set_tooltip_text(Some(&format!("Dock at {}", position.as_str())));
            button.update_property(&[gtk::accessible::Property::Label(&format!(
                "Place dock at {}",
                position.as_str()
            ))]);
            button.set_active(position == prefs.dock.position);
            dock_position_row.append(&button);
            dock_buttons.push((position, button));
        }

        let dock_icon_row = gtk::Box::new(gtk::Orientation::Horizontal, tokens.spacing.s2);
        dock_icon_row.append(&caption("ICON", "nbd-cc-title"));
        let dock_icon_scale = slider(f64::from(MIN_ICON_SIZE), f64::from(MAX_ICON_SIZE), 2.0);
        dock_icon_scale.set_value(f64::from(prefs.dock.icon_size));
        dock_icon_scale.update_property(&[gtk::accessible::Property::Label("Dock icon size")]);
        dock_icon_row.append(&dock_icon_scale);
        let dock_icon_value =
            label_with_class(&format!("{}px", prefs.dock.icon_size), "nbd-cc-meta");
        dock_icon_row.append(&dock_icon_value);
        content.append(&dock_icon_row);

        let dock_auto_hide = gtk::CheckButton::with_label("Auto-hide dock");
        dock_auto_hide.add_css_class("nbd-menu-item");
        dock_auto_hide.set_active(prefs.dock.auto_hide);
        dock_auto_hide.update_property(&[gtk::accessible::Property::Label("Auto-hide dock")]);
        content.append(&dock_auto_hide);

        let dock_only_running = gtk::CheckButton::with_label("Only running apps");
        dock_only_running.add_css_class("nbd-menu-item");
        dock_only_running.set_active(prefs.dock.only_running);
        dock_only_running.update_property(&[gtk::accessible::Property::Label("Only running apps")]);
        content.append(&dock_only_running);

        content.append(&divider(&tokens, gtk::Orientation::Horizontal));

        // Session actions
        let session_row = gtk::Box::new(gtk::Orientation::Horizontal, tokens.spacing.s2);
        session_row.set_homogeneous(true);
        let dismiss = |action: fn()| {
            let popover = popover.clone();
            move || {
                action();
                popover.set_visible(false);
            }
        };
        let lock = icon_button(
            &resolve_icon(&["system-lock-screen-symbolic", "system-lock-screen"]),
            "Lock screen",
            dismiss(system::lock_session),
        );
        session_row.append(&lock);
        if system::can_suspend() {
            session_row.append(&icon_button(
                &resolve_icon(&[
                    "system-suspend-symbolic",
                    "system-suspend",
                    "system-suspend-uninhibited",
                ]),
                "Suspend",
                dismiss(system::suspend),
            ));
        }
        if system::can_reboot() {
            let window_confirm = window.clone();
            let popover_confirm = popover.clone();
            session_row.append(&icon_button(
                &resolve_icon(&["system-reboot-symbolic", "system-reboot"]),
                "Restart",
                move || {
                    confirm_session_action(
                        &window_confirm,
                        &popover_confirm,
                        "Restart the computer?",
                        "Open applications will be closed.",
                        "Restart",
                        system::reboot,
                    )
                },
            ));
        }
        if system::can_power_off() {
            let window_confirm = window.clone();
            let popover_confirm = popover.clone();
            session_row.append(&icon_button(
                &resolve_icon(&["system-shutdown-symbolic", "system-shutdown"]),
                "Shut down",
                move || {
                    confirm_session_action(
                        &window_confirm,
                        &popover_confirm,
                        "Shut down the computer?",
                        "Open applications will be closed.",
                        "Shut down",
                        system::power_off,
                    )
                },
            ));
        }
        content.append(&session_row);

        content.append(&divider(&tokens, gtk::Orientation::Horizontal));

        // Appearance
        let appearance = gtk::Box::new(gtk::Orientation::Vertical, tokens.spacing.s1);
        content.append(&appearance);
        let theme_row = gtk::Box::new(gtk::Orientation::Horizontal, tokens.spacing.s2);
        theme_row.set_homogeneous(true);
        appearance.append(&theme_row);
        let access_row = gtk::Box::new(gtk::Orientation::Horizontal, tokens.spacing.s2);
        access_row.set_homogeneous(true);
        appearance.append(&access_row);
        let check = |parent: &gtk::Box, label: &str| {
            let btn = gtk::CheckButton::builder().label(label).build();
            btn.add_css_class("nbd-menu-item");
            btn.update_property(&[gtk::accessible::Property::Label(label)]);
            parent.append(&btn);
            btn
        };
        let checks = MenuChecks {
            dark: check(&theme_row, "Dark"),
            light: check(&theme_row, "Light"),
            contrast: check(&theme_row, "Contrast"),
            reduced_decoration: check(&access_row, "No dots"),
            reduced_motion: check(&access_row, "No motion"),
        };

        let quit_button = gtk::Button::builder().label("Quit NBD").build();
        quit_button.add_css_class("nbd-button");
        content.append(&quit_button);

        // Notification center popover
        let notif_popover = gtk::Popover::new();
        notif_popover.set_parent(&notif_button);
        notif_popover.add_css_class("nbd-popover");
        let notif_content = gtk::Box::new(gtk::Orientation::Vertical, tokens.spacing.s2);
        notif_content.add_css_class("nbd-cc");
        notif_content.set_size_request(tokens.spacing.s16 * 6, -1);
        notif_popover.set_child(Some(&notif_content));

        let notif_header = gtk::Box::new(gtk::Orientation::Horizontal, tokens.spacing.s2);
        let notif_title = caption("NOTIFICATIONS", "nbd-cc-title");
        notif_title.set_hexpand(true);
        notif_header.append(&notif_title);
        let clear_all = icon_button(
            &resolve_icon(&[
                "edit-clear-all-symbolic",
                "edit-clear-symbolic",
                "user-trash-symbolic",
            ]),
            "Clear all notifications",
            || {},
        );
        notif_header.append(&clear_all);
        notif_content.append(&notif_header);

        let dnd = gtk::CheckButton::with_label("Do not disturb");
        dnd.add_css_class("nbd-menu-item");
        dnd.update_property(&[gtk::accessible::Property::Label("Do not disturb")]);
        notif_content.append(&dnd);

        let notif_scroll = gtk::ScrolledWindow::new();
        notif_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        notif_scroll.set_max_content_height(tokens.spacing.s16 * 4);
        notif_scroll.set_propagate_natural_height(true);
        let notification_list = gtk::Box::new(gtk::Orientation::Vertical, tokens.spacing.s2);
        notif_scroll.set_child(Some(&notification_list));
        notif_content.append(&notif_scroll);

        let notification_empty = label_with_class("No notifications", "nbd-launcher-empty");
        notification_empty.set_halign(gtk::Align::Center);
        notif_content.append(&notification_empty);

        // Desktop surface with quiet dot-grid wallpaper and large clock
        let desktop_overlay = gtk::Overlay::new();
        let wallpaper = Wallpaper::new(&theme);
        desktop_overlay.set_child(Some(wallpaper.widget()));

        let initial_scale = config.dot_scale;
        let clock = ClockWidget::new(&theme, initial_scale);
        desktop_overlay.add_overlay(clock.widget());

        let dock = Dock::new(&tokens);
        dock.set_position(prefs.dock.position);
        dock.set_icon_size(prefs.dock.icon_size);

        let dock_revealer = gtk::Revealer::new();
        dock_revealer.set_child(Some(dock.widget()));
        dock_revealer.set_transition_type(revealer_transition(prefs.dock.position));
        dock_revealer.set_transition_duration(tokens.motion.ms(MotionStep::Normal));
        dock_revealer.set_reveal_child(!prefs.dock.auto_hide);
        dock_revealer.set_visible(config.show_dock);

        let launcher_backdrop = gtk::Box::new(gtk::Orientation::Vertical, 0);
        launcher_backdrop.add_css_class("nbd-backdrop");
        launcher_backdrop.set_visible(false);

        let launcher = Launcher::new(&theme);
        launcher.widget().set_visible(false);

        let toasts = gtk::Box::new(gtk::Orientation::Vertical, tokens.spacing.s2);
        toasts.add_css_class("nbd-toasts");
        toasts.set_halign(gtk::Align::End);
        toasts.set_valign(gtk::Align::Start);

        // In layered mode every part of the shell gets its own surface; in
        // windowed mode they are stacked in one window with an Overlay.
        let (panel_window, dock_window, launcher_window, toast_window, clock_width_source) =
            if layered {
                // Background: wallpaper and clock behind every window.
                init_layer(
                    &window,
                    "nbd-background",
                    layer_shell::Layer::Background,
                    layer_shell::KeyboardMode::None,
                );
                for edge in [
                    layer_shell::Edge::Left,
                    layer_shell::Edge::Right,
                    layer_shell::Edge::Top,
                    layer_shell::Edge::Bottom,
                ] {
                    layer_shell::set_anchor(&window, edge, true);
                }
                layer_shell::set_exclusive_zone(&window, 0);
                let background_column = ResponsiveBox::new(gtk::Orientation::Vertical, 0);
                background_column.append(&desktop_overlay);
                window.set_child(Some(&background_column));

                // Panel: its own surface, reserving its height.
                let panel_window = new_window();
                panel_window.add_css_class("nbd-layer-window");
                init_layer(
                    &panel_window,
                    "nbd-panel",
                    layer_shell::Layer::Top,
                    layer_shell::KeyboardMode::OnDemand,
                );
                layer_shell::set_anchor(&panel_window, layer_shell::Edge::Top, true);
                layer_shell::set_anchor(&panel_window, layer_shell::Edge::Left, true);
                layer_shell::set_anchor(&panel_window, layer_shell::Edge::Right, true);
                layer_shell::auto_exclusive_zone(&panel_window);
                panel_window.set_child(Some(&panel));

                // Dock: one edge, margin and exclusive zone kept in sync.
                let dock_window = new_window();
                dock_window.add_css_class("nbd-layer-window");
                init_layer(
                    &dock_window,
                    "nbd-dock",
                    layer_shell::Layer::Top,
                    layer_shell::KeyboardMode::OnDemand,
                );
                apply_dock_layer(
                    &dock_window,
                    &dock,
                    &dock_revealer,
                    prefs.dock.position,
                    prefs.dock.auto_hide,
                    tokens.spacing.s6,
                );
                dock_window.set_child(Some(&dock_revealer));

                // Launcher: full-screen overlay shown only while open.
                let launcher_window = new_window();
                launcher_window.add_css_class("nbd-layer-window");
                init_layer(
                    &launcher_window,
                    "nbd-launcher",
                    layer_shell::Layer::Overlay,
                    layer_shell::KeyboardMode::None,
                );
                for edge in [
                    layer_shell::Edge::Left,
                    layer_shell::Edge::Right,
                    layer_shell::Edge::Top,
                    layer_shell::Edge::Bottom,
                ] {
                    layer_shell::set_anchor(&launcher_window, edge, true);
                }
                layer_shell::set_exclusive_zone(&launcher_window, 0);
                let launcher_overlay = gtk::Overlay::new();
                launcher_overlay.set_child(Some(&launcher_backdrop));
                launcher_overlay.add_overlay(launcher.widget());
                launcher_window.set_child(Some(&launcher_overlay));
                launcher_window.set_visible(false);

                // Toasts: small overlay in the top-right corner.
                let toast_window = new_window();
                toast_window.add_css_class("nbd-layer-window");
                init_layer(
                    &toast_window,
                    "nbd-toasts",
                    layer_shell::Layer::Overlay,
                    layer_shell::KeyboardMode::None,
                );
                layer_shell::set_anchor(&toast_window, layer_shell::Edge::Top, true);
                layer_shell::set_anchor(&toast_window, layer_shell::Edge::Right, true);
                layer_shell::set_margin(&toast_window, layer_shell::Edge::Top, tokens.spacing.s10);
                layer_shell::set_margin(&toast_window, layer_shell::Edge::Right, tokens.spacing.s4);
                layer_shell::set_exclusive_zone(&toast_window, 0);
                toast_window.set_child(Some(&toasts));
                toast_window.set_visible(false);

                (
                    Some(panel_window),
                    Some(dock_window),
                    Some(launcher_window),
                    Some(toast_window),
                    background_column,
                )
            } else {
                let desktop = gtk::Box::new(gtk::Orientation::Vertical, 0);
                desktop.set_hexpand(true);
                desktop.set_vexpand(true);
                desktop.append(&desktop_overlay);

                let main_column = ResponsiveBox::new(gtk::Orientation::Vertical, 0);
                main_column.append(&panel);
                main_column.append(&desktop);

                let overlay = gtk::Overlay::new();
                overlay.set_child(Some(&main_column));
                // Keep the revealer anchored to the dock edge; as a full-window
                // overlay child it would otherwise swallow panel clicks.
                apply_revealer_anchor(&dock_revealer, prefs.dock.position);
                overlay.add_overlay(&dock_revealer);
                overlay.add_overlay(&launcher_backdrop);
                overlay.add_overlay(launcher.widget());
                overlay.add_overlay(&toasts);
                toasts.set_margin_top(tokens.spacing.s12);
                toasts.set_margin_end(tokens.spacing.s4);

                window.set_child(Some(&overlay));

                (None, None, None, None, main_column)
            };

        // Place every layer surface on the requested monitor and follow
        // monitor hot-plug (GDK exposes outputs as a ListModel).
        if layered {
            if let Some(display) = gtk::gdk::Display::default() {
                let mut layer_windows = vec![window.clone()];
                for window in [&panel_window, &dock_window, &launcher_window, &toast_window]
                    .into_iter()
                    .flatten()
                {
                    layer_windows.push(window.clone());
                }
                let monitor_index = config.monitor;
                if let Some(monitor) = monitor_at(&display, monitor_index) {
                    for window in &layer_windows {
                        layer_shell::set_monitor(window, &monitor);
                    }
                }
                display.monitors().connect_items_changed(move |_, _, _, _| {
                    if let Some(monitor) = monitor_at(&display, monitor_index) {
                        for window in &layer_windows {
                            layer_shell::set_monitor(window, &monitor);
                        }
                    }
                });
            }
        }

        let shell = Rc::new_cyclic(|weak: &Weak<Shell>| {
            // Launcher from the Dock
            let launcher_icon: gio::Icon =
                gio::ThemedIcon::new(&resolve_icon(&["system-search-symbolic", "system-search"]))
                    .into();
            let weak_dock = weak.clone();
            let launcher_item = DockItem::new(&launcher_icon, "Launcher", &tokens, move || {
                if let Some(shell) = weak_dock.upgrade() {
                    shell.open_launcher();
                }
            });
            dock.add_item(LAUNCHER_DOCK_ID.to_string(), launcher_item);
            dock.set_active(None);

            let weak_launch = weak.clone();
            launcher.set_on_launch(move |id| {
                if let Some(shell) = weak_launch.upgrade() {
                    shell.launch_app(id);
                }
            });
            let weak_close = weak.clone();
            launcher.set_on_close(move || {
                if let Some(shell) = weak_close.upgrade() {
                    shell.close_launcher();
                }
            });

            // Control Center entry point
            let weak_cc = weak.clone();
            let popover_handle = popover.clone();
            cc_button.connect_clicked(move |_| {
                if let Some(shell) = weak_cc.upgrade() {
                    shell.refresh_control_center();
                }
                popover_handle.set_visible(true);
            });

            // Notification center and toasts
            if let Some(server) = &notifications {
                let weak_notify = weak.clone();
                server.set_on_notify(move |notification| {
                    if let Some(shell) = weak_notify.upgrade() {
                        shell.show_toast(notification);
                    }
                });
                let weak_closed = weak.clone();
                server.set_on_closed(move |id, _reason| {
                    if let Some(shell) = weak_closed.upgrade() {
                        shell.remove_toast(id);
                    }
                });
                let weak_changed = weak.clone();
                server.set_on_changed(move || {
                    if let Some(shell) = weak_changed.upgrade() {
                        shell.refresh_notifications();
                    }
                });

                let weak_open = weak.clone();
                let notif_popover_handle = notif_popover.clone();
                notif_button.connect_clicked(move |_| {
                    if let Some(shell) = weak_open.upgrade() {
                        shell.refresh_notifications();
                    }
                    notif_popover_handle.set_visible(true);
                });

                let server_dnd = server.clone();
                dnd.connect_toggled(move |button| server_dnd.set_dnd(button.is_active()));
                let server_clear = server.clone();
                clear_all.connect_clicked(move |_| server_clear.clear_all());
            }

            // Dock customization
            for (position, button) in &dock_buttons {
                let position = *position;
                let weak_dock = weak.clone();
                button.connect_toggled(move |button| {
                    if let Some(shell) = weak_dock.upgrade() {
                        if shell.dock_controls.updating.get() {
                            return;
                        }
                        if button.is_active() {
                            shell.set_dock_position(position);
                        } else {
                            // Keep one edge always selected.
                            shell.sync_dock_controls();
                        }
                    }
                });
            }
            let weak_icon = weak.clone();
            dock_icon_scale.connect_value_changed(move |scale| {
                if let Some(shell) = weak_icon.upgrade() {
                    if shell.dock_controls.updating.get() {
                        return;
                    }
                    shell.set_dock_icon_size(scale.value().round() as i32);
                }
            });
            let weak_hide = weak.clone();
            dock_auto_hide.connect_toggled(move |button| {
                if let Some(shell) = weak_hide.upgrade() {
                    if shell.dock_controls.updating.get() {
                        return;
                    }
                    shell.set_dock_auto_hide(button.is_active());
                }
            });
            let weak_only = weak.clone();
            dock_only_running.connect_toggled(move |button| {
                if let Some(shell) = weak_only.upgrade() {
                    if shell.dock_controls.updating.get() {
                        return;
                    }
                    shell.set_dock_only_running(button.is_active());
                }
            });

            // Super menu entry point and extended launcher behavior.
            let weak_super = weak.clone();
            super_button.connect_clicked(move |_| {
                if let Some(shell) = weak_super.upgrade() {
                    shell.toggle_launcher();
                }
            });
            let weak_pin = weak.clone();
            launcher.set_on_pin_toggle(move |id, pinned| {
                if let Some(shell) = weak_pin.upgrade() {
                    shell.set_pinned(id, pinned);
                }
            });
            let weak_query = weak.clone();
            launcher.set_on_query(move |query| {
                if let Some(shell) = weak_query.upgrade() {
                    shell.search_files(query);
                }
            });

            // Reveal the auto-hidden dock when the pointer approaches its edge.
            let motion = gtk::EventControllerMotion::new();
            let weak_motion = weak.clone();
            motion.connect_motion(move |_, x, y| {
                if let Some(shell) = weak_motion.upgrade() {
                    if shell.layered {
                        // The dock surface is only as large as the dock area,
                        // so any motion inside it means the pointer is near.
                        if shell.prefs.borrow().dock.auto_hide && !shell.dock_pointer_near.get() {
                            shell.dock_pointer_near.set(true);
                            shell.update_dock_reveal();
                        }
                    } else {
                        shell.on_pointer_motion(x, y);
                    }
                }
            });
            let weak_leave = weak.clone();
            motion.connect_leave(move |_| {
                if let Some(shell) = weak_leave.upgrade() {
                    shell.dock_pointer_near.set(false);
                    shell.update_dock_reveal();
                }
            });
            if let Some(dock_window) = &dock_window {
                dock_window.add_controller(motion);
            } else {
                window.add_controller(motion);
            }

            let weak_focus = weak.clone();
            dock.widget().connect_has_focus_notify(move |_| {
                if let Some(shell) = weak_focus.upgrade() {
                    shell.update_dock_reveal();
                }
            });

            // Quick settings
            let weak_wifi = weak.clone();
            wifi_tile.widget().connect_clicked(move |_| {
                if let Some(shell) = weak_wifi.upgrade() {
                    shell.toggle_wifi();
                }
            });
            let weak_bt = weak.clone();
            bluetooth_tile.widget().connect_clicked(move |_| {
                if let Some(shell) = weak_bt.upgrade() {
                    shell.toggle_bluetooth();
                }
            });
            let weak_nl = weak.clone();
            night_light_tile.widget().connect_clicked(move |_| {
                if let Some(shell) = weak_nl.upgrade() {
                    shell.toggle_night_light();
                }
            });
            let weak_power = weak.clone();
            power_tile.widget().connect_clicked(move |_| {
                if let Some(shell) = weak_power.upgrade() {
                    shell.cycle_power_profile();
                }
            });

            // Audio
            let weak_volume = weak.clone();
            volume_scale.connect_value_changed(move |scale| {
                if let Some(shell) = weak_volume.upgrade() {
                    if !shell.cc.updating.get() {
                        shell.schedule_volume(scale.value().round() as u8);
                    }
                }
            });
            let weak_mute = weak.clone();
            mute_button.connect_clicked(move |_| {
                if let Some(shell) = weak_mute.upgrade() {
                    let weak = Rc::downgrade(&shell);
                    worker::spawn(system::toggle_audio_mute, move |_| {
                        if let Some(shell) = weak.upgrade() {
                            shell.refresh_control_center();
                        }
                    });
                }
            });

            // Brightness
            if let Some(scale) = &brightness_scale {
                let weak_brightness = weak.clone();
                scale.connect_value_changed(move |scale| {
                    if let Some(shell) = weak_brightness.upgrade() {
                        if !shell.cc.updating.get() {
                            shell.schedule_brightness(scale.value());
                        }
                    }
                });
            }

            // Appearance toggles
            let register_mode = |btn: &gtk::CheckButton, mode: ThemeMode, weak: &Weak<Shell>| {
                let weak = weak.clone();
                btn.connect_toggled(move |button| {
                    if !button.is_active() {
                        return;
                    }
                    if let Some(shell) = weak.upgrade() {
                        if shell.updating_checks.get() {
                            return;
                        }
                        shell.set_mode(mode);
                        shell.sync_checks();
                    }
                });
            };
            register_mode(&checks.dark, ThemeMode::Dark, weak);
            register_mode(&checks.light, ThemeMode::Light, weak);
            register_mode(&checks.contrast, ThemeMode::HighContrast, weak);

            let weak_deco = weak.clone();
            checks.reduced_decoration.connect_toggled(move |button| {
                if let Some(shell) = weak_deco.upgrade() {
                    if shell.updating_checks.get() {
                        return;
                    }
                    let mut t = shell.theme.get();
                    t.reduced_decoration = button.is_active();
                    shell.theme.set(t);
                    shell.prefs.borrow_mut().appearance.reduced_decoration =
                        Some(button.is_active());
                    shell.save_prefs();
                }
            });

            let weak_motion = weak.clone();
            checks.reduced_motion.connect_toggled(move |button| {
                if let Some(shell) = weak_motion.upgrade() {
                    if shell.updating_checks.get() {
                        return;
                    }
                    let mut t = shell.theme.get();
                    t.motion.reduced = button.is_active();
                    shell.theme.set(t);
                    shell.prefs.borrow_mut().appearance.reduced_motion = Some(button.is_active());
                    shell.save_prefs();
                }
            });

            let weak_app = weak.clone();
            quit_button.connect_clicked(move |_| {
                if let Some(shell) = weak_app.upgrade() {
                    shell.window.application().unwrap().quit();
                }
            });

            // Escape closes the Launcher; window actions handle shortcuts
            let key = gtk::EventControllerKey::new();
            key.set_propagation_phase(gtk::PropagationPhase::Capture);
            let weak_key = weak.clone();
            key.connect_key_pressed(move |_, k, _, _| {
                if k == gtk::gdk::Key::Escape {
                    if let Some(shell) = weak_key.upgrade() {
                        if shell.launcher_open.get() {
                            shell.close_launcher();
                            return glib::Propagation::Stop;
                        }
                    }
                }
                glib::Propagation::Proceed
            });
            window.add_controller(key);

            let weak_scale = weak.clone();
            clock_width_source.connect_width(move |width| {
                if let Some(shell) = weak_scale.upgrade() {
                    let scale = (f64::from(width) / 1280.0).clamp(0.6, 1.25) * shell.dot_scale;
                    if (scale - shell.last_clock_scale.get()).abs() > 0.02 {
                        shell.last_clock_scale.set(scale);
                        shell.clock.set_scale(scale);
                    }
                }
            });

            let weak_sync = weak.clone();
            theme.subscribe(move |_| {
                if let Some(shell) = weak_sync.upgrade() {
                    shell.sync_checks();
                }
            });

            Shell {
                window,
                layered,
                panel_window,
                dock_window,
                launcher_window,
                toast_window,
                theme,
                dock,
                dock_revealer,
                prefs: RefCell::new(prefs),
                save_debounce: RefCell::new(None),
                dock_controls: DockControls {
                    buttons: dock_buttons,
                    icon_scale: dock_icon_scale,
                    icon_value: dock_icon_value,
                    auto_hide: dock_auto_hide,
                    only_running: dock_only_running,
                    updating: Cell::new(false),
                },
                dock_pointer_near: Cell::new(false),
                pinned: RefCell::new(Vec::new()),
                running: RefCell::new(HashSet::new()),
                window_ids: RefCell::new(HashMap::new()),
                running_scan_in_flight: Cell::new(false),
                apps_reload_timer: RefCell::new(None),
                file_generation: Cell::new(0),
                file_cancel: file_search::CancelToken::default(),
                cc_generation: Cell::new(0),
                volume_debounce: RefCell::new(None),
                brightness_debounce: RefCell::new(None),
                launcher,
                launcher_backdrop,
                launcher_open: Cell::new(false),
                close_timer: RefCell::new(None),
                previous_focus: RefCell::new(None),
                apps: RefCell::new(Vec::new()),
                context_label,
                clock,
                dot_scale: config.dot_scale,
                last_clock_scale: Cell::new(initial_scale),
                checks,
                updating_checks: Cell::new(false),
                cc: ControlCenter {
                    date: cc_date,
                    wifi: wifi_tile,
                    bluetooth: bluetooth_tile,
                    night_light: night_light_tile,
                    power: power_tile,
                    volume: volume_scale,
                    mute_button,
                    mute_image,
                    brightness: brightness_scale,
                    battery_row,
                    battery_bar,
                    battery_label: cc_battery_label,
                    updating: Cell::new(false),
                },
                network_label,
                battery_label,
                brightness_backend: RefCell::new(None),
                notifications,
                notification_badge,
                notification_list,
                notification_empty,
                toasts,
                toast_cards: RefCell::new(HashMap::new()),
                toast_order: RefCell::new(VecDeque::new()),
                dnd,
                watchers: RefCell::new(Vec::new()),
            }
        });

        // Application actions so shortcuts work whichever surface has focus.
        let launcher_action = gio::SimpleAction::new("launcher", None);
        let weak_action = Rc::downgrade(&shell);
        launcher_action.connect_activate(move |_, _| {
            if let Some(shell) = weak_action.upgrade() {
                shell.toggle_launcher();
            }
        });
        app.add_action(&launcher_action);

        let quit_action = gio::SimpleAction::new("quit", None);
        let app_handle = app.clone();
        quit_action.connect_activate(move |_, _| app_handle.quit());
        app.add_action(&quit_action);

        app.set_accels_for_action(
            "app.launcher",
            &["<Primary>space", "<Alt>space", "<Super>space", "<Super>s"],
        );
        app.set_accels_for_action("app.quit", &["<Primary>q"]);

        // Closing any NBD surface ends the shell.
        for window in shell.windows() {
            let weak_close = Rc::downgrade(&shell);
            window.connect_close_request(move |_| {
                if let Some(shell) = weak_close.upgrade() {
                    shell.flush_prefs();
                    shell.window.application().unwrap().quit();
                }
                glib::Propagation::Stop
            });
        }

        // Persist debounced changes even when quitting via Ctrl+Q.
        let weak_flush = Rc::downgrade(&shell);
        app.connect_shutdown(move |_| {
            if let Some(shell) = weak_flush.upgrade() {
                shell.flush_prefs();
            }
        });

        shell.load_apps(config.show_dock);
        shell.watch_app_list();
        shell.start_running_monitor();
        start_panel_clock(panel_clock);
        shell.watch_panel_state();
        shell.sync_checks();
        shell.update_dock_reveal();
        shell
    }

    /// Brings the shell surfaces to the front, e.g. when the application is
    /// launched again while already running.
    pub fn present(&self) {
        self.window.present();
        if let Some(panel) = &self.panel_window {
            panel.present();
        }
        if let Some(dock) = &self.dock_window {
            // is_visible() checks ancestors too, and the window is not mapped
            // yet at this point.
            if self.dock_revealer.get_visible() {
                dock.present();
            }
        }
    }

    /// Every mapped application window of the shell.
    fn windows(&self) -> Vec<&gtk::ApplicationWindow> {
        let mut windows = vec![&self.window];
        for window in [
            &self.panel_window,
            &self.dock_window,
            &self.launcher_window,
            &self.toast_window,
        ]
        .into_iter()
        .flatten()
        {
            windows.push(window);
        }
        windows
    }

    /// The widget that currently has focus in whichever surface is active.
    fn focused_widget(&self) -> Option<gtk::Widget> {
        for window in self.windows() {
            if window.is_active() {
                if let Some(focus) = gtk::prelude::RootExt::focus(window) {
                    return Some(focus);
                }
            }
        }
        None
    }

    /// Keeps the panel network and battery indicators event-driven: values
    /// change only when the underlying services emit properties-changed.
    /// The blocking D-Bus reads run on worker threads.
    fn watch_panel_state(&self) {
        if let Some(proxy) = system::network_proxy() {
            let label = self.network_label.clone();
            let update = move || {
                let label = label.clone();
                worker::spawn(system::network_state, move |state| {
                    label.set_text(if state.available {
                        system::connectivity_label(state.connectivity)
                    } else {
                        ""
                    });
                });
            };
            update();
            system::subscribe_changes(&proxy, update);
            self.watchers.borrow_mut().push(proxy);
        }
        if let Some(proxy) = system::battery_proxy() {
            let label = self.battery_label.clone();
            let update = move || {
                let label = label.clone();
                worker::spawn(system::battery_state, move |battery| {
                    label.set_visible(battery.present);
                    if battery.present {
                        label.set_text(&format!("{}%", battery.percentage.round() as u32));
                    }
                });
            };
            update();
            system::subscribe_changes(&proxy, update);
            self.watchers.borrow_mut().push(proxy);
        }
    }

    /// Gathers Control Center values on a worker thread. Results from older
    /// in-flight requests are discarded by generation.
    fn refresh_control_center(self: &Rc<Self>) {
        let generation = self.cc_generation.get() + 1;
        self.cc_generation.set(generation);
        let weak = Rc::downgrade(self);
        worker::spawn(system::control_center_state, move |state| {
            if let Some(shell) = weak.upgrade() {
                if shell.cc_generation.get() == generation {
                    shell.apply_control_center(state);
                }
            }
        });
    }

    fn apply_control_center(&self, state: system::ControlCenterState) {
        let cc = &self.cc;
        cc.updating.set(true);

        if let Ok(now) = glib::DateTime::now_local() {
            if let Ok(text) = now.format("%d %b") {
                cc.date.set_text(&text.to_uppercase());
            }
        }

        let network = state.network;
        cc.wifi.widget().set_visible(network.available);
        cc.wifi.set_active(network.wifi_enabled);
        cc.wifi.set_state(&if !network.available {
            "Unavailable".to_string()
        } else if network.wifi_enabled {
            format!(
                "{} · {}",
                network.kind,
                system::connectivity_label(network.connectivity)
            )
        } else {
            "Off".to_string()
        });

        let bluetooth = state.bluetooth;
        cc.bluetooth.widget().set_visible(bluetooth.available);
        cc.bluetooth.set_active(bluetooth.powered);
        cc.bluetooth.set_state(if !bluetooth.available {
            "Unavailable"
        } else if bluetooth.powered {
            "On"
        } else {
            "Off"
        });

        let night_light = state.night_light;
        cc.night_light.widget().set_visible(night_light.available);
        cc.night_light.set_active(night_light.enabled);
        cc.night_light.set_state(if !night_light.available {
            "Unavailable"
        } else if night_light.enabled {
            "On"
        } else {
            "Off"
        });

        let power = state.power;
        cc.power.widget().set_visible(power.available);
        cc.power.set_active(power.active == "performance");
        cc.power.set_state(if !power.available {
            "Unavailable"
        } else {
            match power.active.as_str() {
                "power-saver" => "Saver",
                "balanced" => "Balanced",
                "performance" => "Performance",
                other => other,
            }
        });

        let battery = state.battery;
        cc.battery_row.set_visible(battery.present);
        if battery.present {
            cc.battery_bar.set_fraction(battery.percentage / 100.0);
            let mut text = format!(
                "{}% · {}",
                battery.percentage.round() as u32,
                system::battery_state_label(battery.state)
            );
            let remaining = if battery.state == 2 {
                battery.time_to_empty
            } else {
                battery.time_to_full
            };
            let duration = system::format_duration(remaining);
            if !duration.is_empty() {
                text.push_str(&format!(" · {duration}"));
            }
            cc.battery_label.set_text(&text);
        }

        if let Some(scale) = &cc.brightness {
            if let Some(backend) = state.brightness {
                scale.set_value(backend.percent());
                *self.brightness_backend.borrow_mut() = Some(backend);
            }
        }

        let audio = state.audio;
        cc.volume.set_sensitive(audio.available);
        cc.mute_button.set_sensitive(audio.available);
        cc.volume.set_value(f64::from(audio.volume));
        let icon = resolve_icon(system::volume_icon_candidates(audio.volume, audio.muted));
        cc.mute_image.set_icon_name(Some(&icon));

        cc.updating.set(false);
    }

    fn toggle_wifi(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        worker::spawn(
            || {
                let state = system::network_state();
                system::set_wifi(!state.wifi_enabled)
            },
            move |result| {
                if let Err(err) = result {
                    eprintln!("NBD: cannot toggle Wi-Fi: {err}");
                }
                if let Some(shell) = weak.upgrade() {
                    shell.refresh_control_center();
                }
            },
        );
    }

    fn toggle_bluetooth(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        worker::spawn(
            || {
                let state = system::bluetooth_state();
                system::set_bluetooth(!state.powered)
            },
            move |result| {
                if let Err(err) = result {
                    eprintln!("NBD: cannot toggle Bluetooth: {err}");
                }
                if let Some(shell) = weak.upgrade() {
                    shell.refresh_control_center();
                }
            },
        );
    }

    fn toggle_night_light(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        worker::spawn(
            || {
                let state = system::night_light_state();
                system::set_night_light(!state.enabled)
            },
            move |result| {
                if let Err(err) = result {
                    eprintln!("NBD: cannot toggle night light: {err}");
                }
                if let Some(shell) = weak.upgrade() {
                    shell.refresh_control_center();
                }
            },
        );
    }

    fn cycle_power_profile(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        worker::spawn(
            || {
                let state = system::power_profile_state();
                if state.profiles.is_empty() {
                    return Ok(());
                }
                let index = state
                    .profiles
                    .iter()
                    .position(|p| p == &state.active)
                    .map(|i| (i + 1) % state.profiles.len())
                    .unwrap_or(0);
                system::set_power_profile(&state.profiles[index])
            },
            move |result| {
                if let Err(err) = result {
                    eprintln!("NBD: cannot set power profile: {err}");
                }
                if let Some(shell) = weak.upgrade() {
                    shell.refresh_control_center();
                }
            },
        );
    }

    /// Debounces volume writes while the slider is dragged.
    fn schedule_volume(self: &Rc<Self>, percent: u8) {
        if let Some(id) = self.volume_debounce.borrow_mut().take() {
            id.remove();
        }
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_local_once(Duration::from_millis(150), move || {
            if let Some(shell) = weak.upgrade() {
                *shell.volume_debounce.borrow_mut() = None;
                worker::spawn(move || system::set_audio_volume(percent), |_| {});
            }
        });
        *self.volume_debounce.borrow_mut() = Some(id);
    }

    /// Debounces brightness writes while the slider is dragged.
    fn schedule_brightness(self: &Rc<Self>, percent: f64) {
        if let Some(id) = self.brightness_debounce.borrow_mut().take() {
            id.remove();
        }
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_local_once(Duration::from_millis(150), move || {
            if let Some(shell) = weak.upgrade() {
                *shell.brightness_debounce.borrow_mut() = None;
                let backend = shell.brightness_backend.borrow().clone();
                if let Some(backend) = backend {
                    let value = backend.raw_value(percent);
                    worker::spawn(
                        move || system::set_brightness(&backend, value),
                        |result| {
                            if let Err(err) = result {
                                eprintln!("NBD: cannot set brightness: {err}");
                            }
                        },
                    );
                }
            }
        });
        *self.brightness_debounce.borrow_mut() = Some(id);
    }

    fn load_apps(self: &Rc<Self>, _show_dock: bool) {
        let apps = apps::discover_apps();
        let items: Vec<LauncherItem> = apps
            .iter()
            .map(|a| {
                LauncherItem::app(
                    a.id.clone(),
                    a.name.clone(),
                    a.subtitle.clone(),
                    a.icon.clone(),
                )
            })
            .collect();
        self.launcher.set_items(items);
        *self.apps.borrow_mut() = apps.clone();

        // Resolve pinned apps: explicit user choice, or the built-in defaults.
        let pinned = self.prefs.borrow().dock.pinned.clone().unwrap_or_else(|| {
            apps::dock_apps(&apps, 6)
                .into_iter()
                .map(|app| app.id.clone())
                .collect()
        });
        *self.pinned.borrow_mut() = pinned;

        self.sync_favorites();
        self.rebuild_dock();
    }

    /// Reloads applications when the desktop database changes (install or
    /// removal), coalescing bursts into one reload.
    fn watch_app_list(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        gio::AppInfoMonitor::get().connect_changed(move |_| {
            let Some(shell) = weak.upgrade() else {
                return;
            };
            if let Some(id) = shell.apps_reload_timer.borrow_mut().take() {
                id.remove();
            }
            let weak = Rc::downgrade(&shell);
            let id = glib::timeout_add_local_once(Duration::from_millis(500), move || {
                if let Some(shell) = weak.upgrade() {
                    *shell.apps_reload_timer.borrow_mut() = None;
                    shell.load_apps(true);
                }
            });
            *shell.apps_reload_timer.borrow_mut() = Some(id);
        });
    }

    fn app_by_id(&self, id: &str) -> Option<AppEntry> {
        self.apps.borrow().iter().find(|a| a.id == id).cloned()
    }

    /// Pinned applications shown as favorites in the Super menu.
    fn sync_favorites(&self) {
        let items: Vec<LauncherItem> = self
            .pinned
            .borrow()
            .iter()
            .filter_map(|id| self.app_by_id(id))
            .map(|app| LauncherItem::app(app.id, app.name, String::new(), app.icon))
            .collect();
        self.launcher.set_favorites(items);
    }

    /// Rebuilds dock items from pinned and running applications, preserving
    /// active/running state held by the dock itself.
    fn rebuild_dock(self: &Rc<Self>) {
        let tokens = self.theme.get();
        self.dock.remove_all_items();

        let launcher_icon: gio::Icon =
            gio::ThemedIcon::new(&resolve_icon(&["system-search-symbolic", "system-search"]))
                .into();
        let weak = Rc::downgrade(self);
        let launcher_item = DockItem::new(&launcher_icon, "Super menu", &tokens, move || {
            if let Some(shell) = weak.upgrade() {
                shell.toggle_launcher();
            }
        });
        self.dock
            .add_item(LAUNCHER_DOCK_ID.to_string(), launcher_item);

        // Pinned entries win over a running window of the same application
        // even when the two desktop ids differ (e.g. an app pinned by its
        // Flatpak id and launched through a wrapper).
        let mut seen: HashSet<String> = HashSet::new();
        let mut ids: Vec<String> = Vec::new();
        for id in self.pinned.borrow().iter() {
            if let Some(app) = self.app_by_id(id) {
                if seen.insert(app.identity()) {
                    ids.push(id.clone());
                }
            }
        }
        for id in self.running.borrow().iter() {
            if let Some(app) = self.app_by_id(id) {
                if seen.insert(app.identity()) {
                    ids.push(id.clone());
                }
            }
        }

        for id in ids {
            let Some(app) = self.app_by_id(&id) else {
                continue;
            };
            let weak = Rc::downgrade(self);
            let launch_id = app.id.clone();
            let icon = app
                .icon
                .clone()
                .unwrap_or_else(|| gio::ThemedIcon::new("application-x-executable").into());
            let item = DockItem::new(&icon, &app.name, &tokens, move || {
                if let Some(shell) = weak.upgrade() {
                    shell.launch_app(&launch_id);
                }
            });

            let right = gtk::GestureClick::new();
            right.set_button(gtk::gdk::BUTTON_SECONDARY);
            let weak_menu = Rc::downgrade(self);
            let menu_id = app.id.clone();
            let parent = item.widget().clone();
            right.connect_pressed(move |_, _, _, _| {
                if let Some(shell) = weak_menu.upgrade() {
                    shell.show_dock_menu(&parent, &menu_id);
                }
            });
            item.widget().add_controller(right);

            self.dock.add_item(app.id.clone(), item);
        }

        self.dock
            .set_only_running(self.prefs.borrow().dock.only_running);
    }

    fn show_dock_menu(self: &Rc<Self>, parent: &gtk::Button, app_id: &str) {
        let Some(app) = self.app_by_id(app_id) else {
            return;
        };
        let pinned = self.pinned.borrow().iter().any(|id| id == app_id);

        let popover = gtk::Popover::new();
        popover.set_parent(parent);
        popover.add_css_class("nbd-popover");
        let menu = gtk::Box::new(gtk::Orientation::Vertical, 0);
        menu.add_css_class("nbd-menu");
        menu.append(&caption(&app.name, "nbd-cc-title"));

        let pin_button = gtk::Button::with_label(if pinned {
            "Unpin from Dock"
        } else {
            "Pin to Dock"
        });
        pin_button.add_css_class("nbd-menu-item");
        {
            let weak = Rc::downgrade(self);
            let popover = popover.clone();
            let id = app.id.clone();
            pin_button.connect_clicked(move |_| {
                popover.set_visible(false);
                if let Some(shell) = weak.upgrade() {
                    shell.set_pinned(&id, !pinned);
                }
            });
        }
        menu.append(&pin_button);

        let open_button = gtk::Button::with_label("Open");
        open_button.add_css_class("nbd-menu-item");
        {
            let weak = Rc::downgrade(self);
            let popover = popover.clone();
            let id = app.id.clone();
            open_button.connect_clicked(move |_| {
                popover.set_visible(false);
                if let Some(shell) = weak.upgrade() {
                    shell.launch_app(&id);
                }
            });
        }
        menu.append(&open_button);

        popover.connect_closed(|popover| popover.unparent());
        popover.set_child(Some(&menu));
        popover.set_visible(true);
    }

    /// Pins or unpins an application, persisting the choice.
    fn set_pinned(self: &Rc<Self>, app_id: &str, pinned: bool) {
        let mut list = self.pinned.borrow().clone();
        if pinned {
            if !list.iter().any(|id| id == app_id) {
                list.push(app_id.to_string());
            }
        } else {
            list.retain(|id| id != app_id);
        }
        *self.pinned.borrow_mut() = list.clone();
        self.prefs.borrow_mut().dock.pinned = Some(list);
        self.save_prefs();
        self.sync_favorites();
        self.rebuild_dock();
    }

    fn set_dock_only_running(&self, enabled: bool) {
        self.dock.set_only_running(enabled);
        self.prefs.borrow_mut().dock.only_running = enabled;
        self.save_prefs();
    }

    /// Runs a bounded file search off the main thread; stale results are
    /// dropped by generation.
    fn search_files(self: &Rc<Self>, query: &str) {
        let generation = self.file_generation.get() + 1;
        self.file_generation.set(generation);
        // Cancels any older walk still running on a worker thread.
        let guard = self.file_cancel.next();

        // Drop results for the previous query immediately: they must not be
        // launched by an Enter that arrives before the new search completes.
        self.launcher.set_files(Vec::new());

        let query_owned = query.to_string();
        if query_owned.trim().chars().count() < 2 {
            return;
        }

        let (tx, rx) = async_channel::bounded::<Vec<file_search::FileHit>>(1);
        std::thread::spawn(move || {
            let results = file_search::search(&query_owned, &guard);
            let _ = tx.send_blocking(results);
        });

        let weak = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            if let Ok(hits) = rx.recv().await {
                if let Some(shell) = weak.upgrade() {
                    if shell.file_generation.get() == generation {
                        let items = hits.iter().map(file_search::to_item).collect();
                        shell.launcher.set_files(items);
                    }
                }
            }
        });
    }

    /// Opens a file result with the user's default application.
    fn open_file(&self, path: &str) {
        let file = gio::File::for_path(path);
        match gio::AppInfo::launch_default_for_uri(&file.uri(), None::<&gio::AppLaunchContext>) {
            Ok(()) => {}
            Err(err) => eprintln!("NBD: cannot open {path}: {err}"),
        }
    }

    /// Periodically reconciles running applications from process state.
    /// Needed until compositor window tracking is available.
    fn start_running_monitor(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        glib::timeout_add_seconds_local(3, move || {
            if let Some(shell) = weak.upgrade() {
                shell.update_running_apps();
            }
            glib::ControlFlow::Continue
        });
    }

    fn update_running_apps(self: &Rc<Self>) {
        if self.running_scan_in_flight.replace(true) {
            return;
        }
        let probes: Vec<apps::AppProbe> = self.apps.borrow().iter().map(AppEntry::probe).collect();
        let weak = Rc::downgrade(self);
        worker::spawn(
            move || match windows::list_windows() {
                // Prefer real windows: background processes have none.
                Some(open) => windows::running_apps(&probes, &open),
                None => {
                    let snapshot = apps::ProcessSnapshot::capture();
                    apps::running_ids(&probes, &snapshot)
                        .into_iter()
                        .map(|id| (id, String::new()))
                        .collect()
                }
            },
            move |running| {
                if let Some(shell) = weak.upgrade() {
                    shell.running_scan_in_flight.set(false);
                    shell.apply_running(running);
                }
            },
        );
    }

    fn apply_running(self: &Rc<Self>, entries: Vec<(String, String)>) {
        let mut window_ids = HashMap::new();
        let mut ids = Vec::with_capacity(entries.len());
        for (id, window_id) in entries {
            if !window_id.is_empty() {
                window_ids.insert(id.clone(), window_id);
            }
            ids.push(id);
        }
        *self.window_ids.borrow_mut() = window_ids;

        let running: HashSet<String> = ids.into_iter().collect();
        if *self.running.borrow() == running {
            return;
        }

        let needs_rebuild = {
            let old = self.running.borrow();
            let pinned = self.pinned.borrow();
            old.union(&running).any(|id| {
                !id.starts_with("nbd:")
                    && !pinned.contains(id)
                    && (!old.contains(id) || !running.contains(id))
            })
        };

        for id in self.running.borrow().difference(&running) {
            self.dock.set_running(id, false);
        }
        for id in running.difference(&self.running.borrow()) {
            self.dock.set_running(id, true);
        }
        *self.running.borrow_mut() = running;

        if needs_rebuild {
            self.rebuild_dock();
        }
    }

    fn launch_app(self: &Rc<Self>, id: &str) {
        if id == LAUNCHER_DOCK_ID {
            self.open_launcher();
            return;
        }
        // File results carry their absolute path as the id.
        if id.starts_with('/') {
            self.open_file(id);
            self.close_launcher();
            return;
        }
        let Some(app) = self.app_by_id(id) else {
            self.close_launcher();
            return;
        };

        // An app that already has a window is focused, not started again:
        // clicking an unfocused dock item must not open a new window.
        if let Some(window_id) = self.window_ids.borrow().get(&app.id).cloned() {
            let weak = Rc::downgrade(self);
            let app_id = app.id.clone();
            worker::spawn(
                move || windows::activate(&window_id),
                move |result| {
                    if let Err(err) = result {
                        // The window may have closed since the last scan.
                        eprintln!("NBD: cannot focus window: {err}");
                        if let Some(shell) = weak.upgrade() {
                            shell.start_app(&app_id);
                        }
                    }
                },
            );
            self.mark_active(&app);
            self.close_launcher();
            return;
        }

        self.start_app(&app.id);
        self.close_launcher();
    }

    /// Starts a new instance and reconciles running state shortly after.
    fn start_app(self: &Rc<Self>, id: &str) {
        let Some(app) = self.app_by_id(id) else {
            return;
        };
        if let Err(err) = apps::launch(&app.info) {
            eprintln!("NBD: failed to launch {}: {err}", app.name);
            return;
        }
        // Do not claim the app is running before a process exists: a
        // launcher that exits immediately would leave a stuck indicator.
        self.mark_active(&app);
        let weak = Rc::downgrade(self);
        glib::timeout_add_seconds_local_once(1, move || {
            if let Some(shell) = weak.upgrade() {
                shell.update_running_apps();
            }
        });
    }

    fn mark_active(&self, app: &AppEntry) {
        self.dock.set_active(Some(&app.id));
        self.context_label.set_text(&app.name);
    }

    fn toggle_launcher(self: &Rc<Self>) {
        if self.launcher_open.get() {
            self.close_launcher();
        } else {
            self.open_launcher();
        }
    }

    fn open_launcher(self: &Rc<Self>) {
        self.cancel_close_timer();
        self.launcher_backdrop.remove_css_class("nbd-fade-out");
        self.launcher.widget().remove_css_class("nbd-fade-out");
        if self.launcher_open.get() {
            self.launcher.focus_entry();
            return;
        }
        *self.previous_focus.borrow_mut() = self.focused_widget();
        self.launcher.reset();
        self.launcher.widget().set_sensitive(true);
        self.launcher_backdrop.set_visible(true);
        self.launcher.widget().set_visible(true);
        if let Some(window) = &self.launcher_window {
            // The launcher surface owns the keyboard only while it is open.
            layer_shell::set_keyboard_mode(window, layer_shell::KeyboardMode::Exclusive);
            window.present();
        }
        self.launcher_open.set(true);
        self.launcher.focus_entry();

        // Start from transparent and fade in on the next frame.
        if !self.theme.get().motion.reduced {
            self.launcher_backdrop.add_css_class("nbd-fade-out");
            self.launcher.widget().add_css_class("nbd-fade-out");
            let weak = Rc::downgrade(self);
            glib::timeout_add_local_once(Duration::from_millis(16), move || {
                if let Some(shell) = weak.upgrade() {
                    if shell.launcher_open.get() {
                        shell.launcher_backdrop.remove_css_class("nbd-fade-out");
                        shell.launcher.widget().remove_css_class("nbd-fade-out");
                    }
                }
            });
        }
    }

    fn close_launcher(self: &Rc<Self>) {
        if !self.launcher_open.get() {
            return;
        }
        self.launcher_open.set(false);
        if let Some(widget) = self.previous_focus.borrow().as_ref() {
            if widget.is_visible() {
                widget.grab_focus();
            }
        }
        *self.previous_focus.borrow_mut() = None;

        let duration = self.theme.get().motion.duration(MotionStep::Fast);
        if duration.is_zero() {
            self.hide_launcher();
            return;
        }
        self.launcher.widget().set_sensitive(false);
        self.launcher_backdrop.add_css_class("nbd-fade-out");
        self.launcher.widget().add_css_class("nbd-fade-out");
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_local_once(duration, move || {
            if let Some(shell) = weak.upgrade() {
                *shell.close_timer.borrow_mut() = None;
                if !shell.launcher_open.get() {
                    shell.hide_launcher();
                }
            }
        });
        *self.close_timer.borrow_mut() = Some(id);
    }

    fn hide_launcher(&self) {
        self.launcher.widget().set_visible(false);
        self.launcher_backdrop.set_visible(false);
        self.launcher.widget().set_sensitive(true);
        self.launcher.widget().remove_css_class("nbd-fade-out");
        self.launcher_backdrop.remove_css_class("nbd-fade-out");
        if let Some(window) = &self.launcher_window {
            layer_shell::set_keyboard_mode(window, layer_shell::KeyboardMode::None);
            window.set_visible(false);
        }
    }

    fn cancel_close_timer(&self) {
        if let Some(id) = self.close_timer.borrow_mut().take() {
            id.remove();
        }
    }

    fn set_mode(&self, mode: ThemeMode) {
        self.theme.set_mode(mode);
        self.prefs.borrow_mut().appearance.theme = Some(mode);
        self.save_prefs();
    }

    /// Shows a transient toast for a new notification. Critical notifications
    /// bypass Do Not Disturb and never expire on their own; ordinary toasts
    /// respect DND. Replacing an existing notification updates its toast
    /// instead of stacking a duplicate, and only the newest few are visible.
    fn show_toast(self: &Rc<Self>, notification: &notifications::Notification) {
        let Some(server) = &self.notifications else {
            return;
        };
        if server.dnd() && !notification.is_critical() {
            return;
        }

        // A replacement must not leave the previous card (or its timer) behind.
        self.remove_toast(notification.id);

        let tokens = self.theme.get();
        let card = NotificationCard::new(
            &notification.app_name,
            &notification.summary,
            &notification.body,
            notification.is_critical(),
            notification.icon.as_ref(),
            tokens.icons.standard,
        );

        for (key, label) in &notification.actions {
            let server = server.clone();
            let id = notification.id;
            let key = key.clone();
            card.add_action(label, move || server.invoke_action(id, &key));
        }

        let server_for_cap = server.clone();
        let server = server.clone();
        let id = notification.id;
        // Dismissing a toast hides it but keeps it in the notification center.
        card.set_on_close(move || server.expire(id));

        let widget = card.widget().clone();
        self.toasts.prepend(&widget);
        if let Some(window) = &self.toast_window {
            window.present();
        }
        self.toast_order.borrow_mut().push_front(id);
        self.toast_cards.borrow_mut().insert(
            id,
            Toast {
                widget,
                timer: None,
            },
        );

        // Cap visible toasts; the oldest ones expire first.
        let overflow: Vec<u32> = {
            let mut order = self.toast_order.borrow_mut();
            let mut overflow = Vec::new();
            while order.len() > MAX_TOASTS {
                if let Some(oldest) = order.pop_back() {
                    overflow.push(oldest);
                }
            }
            overflow
        };
        for oldest in overflow {
            self.remove_toast(oldest);
            server_for_cap.expire(oldest);
        }

        let timeout = notification.expire_timeout;
        let seconds = if timeout < 0 { 5 } else { timeout / 1000 };
        if seconds > 0 && !notification.is_critical() {
            let weak = Rc::downgrade(self);
            let timer = glib::timeout_add_seconds_local_once(seconds as u32, move || {
                if let Some(shell) = weak.upgrade() {
                    if let Some(entry) = shell.toast_cards.borrow_mut().get_mut(&id) {
                        // The source is gone once it fired; just forget it.
                        entry.timer = None;
                    }
                    if let Some(server) = &shell.notifications {
                        server.expire(id);
                    }
                }
            });
            if let Some(entry) = self.toast_cards.borrow_mut().get_mut(&id) {
                entry.timer = Some(timer);
            }
        }
    }

    fn remove_toast(&self, id: u32) {
        let entry = self.toast_cards.borrow_mut().remove(&id);
        if let Some(entry) = entry {
            if let Some(timer) = entry.timer {
                timer.remove();
            }
            entry.widget.unparent();
        }
        self.toast_order.borrow_mut().retain(|queued| *queued != id);
        let empty = self.toast_cards.borrow().is_empty();
        if empty {
            if let Some(window) = &self.toast_window {
                window.set_visible(false);
            }
        }
    }

    /// Rebuilds the notification center list and the panel badge.
    fn refresh_notifications(&self) {
        let Some(server) = &self.notifications else {
            return;
        };

        let count = server.count();
        self.notification_badge.set_visible(count > 0);
        self.notification_badge.set_text(&count.min(99).to_string());
        self.dnd.set_active(server.dnd());
        if !server.is_active() {
            self.notification_empty
                .set_text("Another notification server is active");
        } else {
            self.notification_empty.set_text("No notifications");
        }

        while let Some(child) = self.notification_list.first_child() {
            self.notification_list.remove(&child);
        }

        let history: Vec<_> = server.history().into_iter().rev().collect();
        self.notification_empty.set_visible(history.is_empty());
        let tokens = self.theme.get();

        for notification in history {
            let card = NotificationCard::new(
                &notification.app_name,
                &notification.summary,
                &notification.body,
                notification.is_critical(),
                notification.icon.as_ref(),
                tokens.icons.standard,
            );
            for (key, label) in &notification.actions {
                let server = server.clone();
                let id = notification.id;
                let key = key.clone();
                card.add_action(label, move || server.invoke_action(id, &key));
            }
            let server = server.clone();
            let id = notification.id;
            card.set_on_close(move || server.close(id, notifications::REASON_DISMISSED));
            self.notification_list.append(card.widget());
        }
    }

    fn sync_checks(&self) {
        self.updating_checks.set(true);
        let theme: NbdTheme = self.theme.get();
        self.checks.dark.set_active(theme.mode == ThemeMode::Dark);
        self.checks.light.set_active(theme.mode == ThemeMode::Light);
        self.checks
            .contrast
            .set_active(theme.mode == ThemeMode::HighContrast);
        self.checks
            .reduced_decoration
            .set_active(theme.reduced_decoration);
        self.checks.reduced_motion.set_active(theme.motion.reduced);
        self.updating_checks.set(false);
    }

    fn set_dock_position(&self, position: DockPosition) {
        self.dock.set_position(position);
        apply_revealer_anchor(&self.dock_revealer, position);
        self.dock_revealer
            .set_transition_type(revealer_transition(position));
        self.prefs.borrow_mut().dock.position = position;
        self.save_prefs();
        self.sync_dock_controls();
        self.reapply_dock_layer();
        self.update_dock_reveal();
    }

    fn set_dock_icon_size(self: &Rc<Self>, size: i32) {
        let size = size.clamp(MIN_ICON_SIZE, MAX_ICON_SIZE);
        self.dock.set_icon_size(size);
        self.prefs.borrow_mut().dock.icon_size = size;
        // The slider emits a change per pixel: coalesce the disk writes.
        self.schedule_save_prefs();
        self.dock_controls.icon_value.set_text(&format!("{size}px"));
        self.reapply_dock_layer();
    }

    fn set_dock_auto_hide(&self, enabled: bool) {
        self.prefs.borrow_mut().dock.auto_hide = enabled;
        self.save_prefs();
        self.reapply_dock_layer();
        self.update_dock_reveal();
    }

    /// Re-applies layer anchors, margins and exclusive zone after a dock
    /// setting changed (no-op in windowed mode).
    fn reapply_dock_layer(&self) {
        let Some(window) = &self.dock_window else {
            return;
        };
        let prefs = self.prefs.borrow();
        apply_dock_layer(
            window,
            &self.dock,
            &self.dock_revealer,
            prefs.dock.position,
            prefs.dock.auto_hide,
            self.theme.get().spacing.s6,
        );
    }

    /// Coalesces rapid preference changes (slider drags) into one write.
    fn schedule_save_prefs(self: &Rc<Self>) {
        if let Some(id) = self.save_debounce.borrow_mut().take() {
            id.remove();
        }
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_local_once(Duration::from_millis(250), move || {
            if let Some(shell) = weak.upgrade() {
                *shell.save_debounce.borrow_mut() = None;
                shell.save_prefs();
            }
        });
        *self.save_debounce.borrow_mut() = Some(id);
    }

    fn save_prefs(&self) {
        if let Err(err) = self.prefs.borrow().save() {
            eprintln!("NBD: cannot save preferences: {err}");
        }
    }

    /// Writes any pending debounced preferences immediately (on exit).
    fn flush_prefs(&self) {
        if self.save_debounce.borrow_mut().take().is_some() {
            self.save_prefs();
        }
    }

    fn sync_dock_controls(&self) {
        let controls = &self.dock_controls;
        controls.updating.set(true);
        let prefs = self.prefs.borrow();
        for (position, button) in &controls.buttons {
            button.set_active(*position == prefs.dock.position);
        }
        controls
            .icon_scale
            .set_value(f64::from(prefs.dock.icon_size));
        controls
            .icon_value
            .set_text(&format!("{}px", prefs.dock.icon_size));
        controls.auto_hide.set_active(prefs.dock.auto_hide);
        controls.only_running.set_active(prefs.dock.only_running);
        controls.updating.set(false);
    }

    /// Tracks pointer movement for dock auto-hide. Reveals the dock near its
    /// screen edge; hides it again when the pointer leaves.
    fn on_pointer_motion(&self, x: f64, y: f64) {
        if !self.prefs.borrow().dock.auto_hide {
            return;
        }
        let near = self.pointer_near_dock(x, y);
        if near != self.dock_pointer_near.get() {
            self.dock_pointer_near.set(near);
            self.update_dock_reveal();
        }
    }

    fn pointer_near_dock(&self, x: f64, y: f64) -> bool {
        let width = f64::from(self.window.width());
        let height = f64::from(self.window.height());
        let position = self.prefs.borrow().dock.position;
        let dock_width = f64::from(self.dock.widget().width());
        let dock_height = f64::from(self.dock.widget().height());
        let margin = f64::from(self.theme.get().spacing.s4 * 3);
        match position {
            DockPosition::Bottom => y >= height - (dock_height + margin).max(48.0),
            DockPosition::Top => y <= (dock_height + margin + 40.0).max(48.0),
            DockPosition::Left => x <= (dock_width + margin).max(48.0),
            DockPosition::Right => x >= width - (dock_width + margin).max(48.0),
        }
    }

    fn update_dock_reveal(&self) {
        let auto_hide = self.prefs.borrow().dock.auto_hide;
        if !auto_hide {
            self.dock_revealer.set_reveal_child(true);
            return;
        }
        let focused = self
            .dock
            .widget()
            .root()
            .and_then(|root| root.focus())
            .map(|widget| widget.is_ancestor(self.dock.widget()) || widget == *self.dock.widget())
            .unwrap_or(false);
        let revealed = self.dock_pointer_near.get() || focused;
        self.dock_revealer.set_reveal_child(revealed);
    }
}

/// Asks before a destructive session action, then runs it off the GTK
/// thread (logind calls can block).
fn confirm_session_action(
    window: &gtk::ApplicationWindow,
    popover: &gtk::Popover,
    title: &str,
    detail: &str,
    button: &str,
    action: fn(),
) {
    let dialog = gtk::AlertDialog::builder()
        .message(title)
        .detail(detail)
        .buttons(["Cancel", button])
        .cancel_button(0)
        .default_button(0)
        .build();
    let popover = popover.clone();
    dialog.choose(Some(window), gio::Cancellable::NONE, move |response| {
        if response == Ok(1) {
            popover.set_visible(false);
            worker::spawn(action, |_| {});
        }
    });
}

fn monitor_at(display: &gtk::gdk::Display, index: u32) -> Option<gtk::gdk::Monitor> {
    display
        .monitors()
        .item(index)
        .and_then(|item| item.downcast::<gtk::gdk::Monitor>().ok())
}

/// Configures a window as a layer surface before it is presented.
fn init_layer(
    window: &gtk::ApplicationWindow,
    namespace: &str,
    layer: layer_shell::Layer,
    keyboard: layer_shell::KeyboardMode,
) {
    layer_shell::init(window);
    layer_shell::set_namespace(window, namespace);
    layer_shell::set_layer(window, layer);
    layer_shell::set_keyboard_mode(window, keyboard);
}

/// Anchors the dock surface to the configured edge and keeps its exclusive
/// zone in sync. With auto-hide the zone is released, but the surface keeps
/// the dock's size so pointer motion over the hidden dock can reveal it.
fn apply_dock_layer(
    window: &gtk::ApplicationWindow,
    dock: &Dock,
    revealer: &gtk::Revealer,
    position: DockPosition,
    auto_hide: bool,
    margin: i32,
) {
    for edge in [
        layer_shell::Edge::Left,
        layer_shell::Edge::Right,
        layer_shell::Edge::Top,
        layer_shell::Edge::Bottom,
    ] {
        layer_shell::set_anchor(window, edge, false);
        layer_shell::set_margin(window, edge, 0);
    }

    let (edge, orientation) = match position {
        DockPosition::Bottom => (layer_shell::Edge::Bottom, gtk::Orientation::Vertical),
        DockPosition::Top => (layer_shell::Edge::Top, gtk::Orientation::Vertical),
        DockPosition::Left => (layer_shell::Edge::Left, gtk::Orientation::Horizontal),
        DockPosition::Right => (layer_shell::Edge::Right, gtk::Orientation::Horizontal),
    };
    layer_shell::set_anchor(window, edge, true);
    layer_shell::set_margin(window, edge, margin);

    let extent = dock.widget().measure(orientation, -1).1;
    if auto_hide {
        layer_shell::set_exclusive_zone(window, 0);
        match position {
            DockPosition::Bottom | DockPosition::Top => revealer.set_size_request(-1, extent),
            DockPosition::Left | DockPosition::Right => revealer.set_size_request(extent, -1),
        }
    } else {
        layer_shell::set_exclusive_zone(window, extent + margin * 2);
        revealer.set_size_request(-1, -1);
    }
}

/// Keeps the revealer aligned with the dock edge so it only occupies the
/// space the dock actually needs.
fn apply_revealer_anchor(revealer: &gtk::Revealer, position: DockPosition) {
    let (halign, valign) = match position {
        DockPosition::Bottom => (gtk::Align::Center, gtk::Align::End),
        DockPosition::Top => (gtk::Align::Center, gtk::Align::Start),
        DockPosition::Left => (gtk::Align::Start, gtk::Align::Center),
        DockPosition::Right => (gtk::Align::End, gtk::Align::Center),
    };
    revealer.set_halign(halign);
    revealer.set_valign(valign);
    revealer.set_hexpand(false);
    revealer.set_vexpand(false);
}

/// Revealer slide direction matching each dock edge.
fn revealer_transition(position: DockPosition) -> gtk::RevealerTransitionType {
    match position {
        DockPosition::Bottom => gtk::RevealerTransitionType::SlideUp,
        DockPosition::Top => gtk::RevealerTransitionType::SlideDown,
        DockPosition::Left => gtk::RevealerTransitionType::SlideRight,
        DockPosition::Right => gtk::RevealerTransitionType::SlideLeft,
    }
}

/// Updates the compact panel clock, rescheduling to the next minute
/// boundary after each tick so it cannot drift.
fn start_panel_clock(label: gtk::Label) {
    fn render(label: &gtk::Label) {
        if let Ok(now) = glib::DateTime::now_local() {
            if let Ok(text) = now.format("%H:%M") {
                label.set_text(&text);
            }
        }
    }
    fn schedule(label: gtk::Label) {
        render(&label);
        let second = glib::DateTime::now_local()
            .map(|dt| dt.second() as u32)
            .unwrap_or(0);
        glib::timeout_add_seconds_local_once(seconds_to_next_minute(second), move || {
            schedule(label)
        });
    }
    schedule(label);
}

/// Seconds until the next minute boundary (1..=60).
fn seconds_to_next_minute(second: u32) -> u32 {
    60 - (second % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_waits_until_the_next_minute() {
        assert_eq!(seconds_to_next_minute(0), 60);
        assert_eq!(seconds_to_next_minute(1), 59);
        assert_eq!(seconds_to_next_minute(59), 1);
        assert_eq!(seconds_to_next_minute(61), 59);
    }
}
