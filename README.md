# Nothing, but Desktop (NBD)

[![CI](https://github.com/JacobMaxbetov/nothingbutdesktop/actions/workflows/ci.yml/badge.svg)](https://github.com/JacobMaxbetov/nothingbutdesktop/actions/workflows/ci.yml)

An independent, Nothing-inspired Linux Wayland desktop environment. NBD is a
personal/open-source project and is **not** affiliated with or endorsed by
Nothing Technology Limited.

The visual language, tokens, interaction rules, and accessibility requirements
are defined in [`DESIGN.md`](DESIGN.md). This repository implements the 0.1
visual foundation from §16 of that document plus the Control Center and
notification milestones.

## Status: 0.1 foundation

Implemented so far:

- [x] Centralized typed design tokens (`nbd-tokens`): dark, light, and
      high-contrast themes; color, type, spacing, radius, border, motion,
      opacity, elevation, and icon groups; WCAG contrast validation.
- [x] Generated GTK CSS from tokens (single source of truth, no duplicated
      hard-coded values in components).
- [x] Generated 5x7 Dot Matrix glyph patterns (`nbd-dotmatrix`): digits,
      punctuation, and short uppercase labels — no external font licensing.
- [x] Reusable GTK4 primitives (`nbd-ui`): text, buttons, icon buttons,
      cards, dividers, surfaces, status dots, Dot Matrix display, large
      clock, Dock items, Launcher, notification cards, quick-setting tiles,
      sliders, and quiet dot-grid wallpaper.
- [x] Runnable Wayland shell (`nbd-shell`): dark desktop surface, large Dot
      Matrix clock and locale-aware date, top panel, minimal Dock, keyboard-first
      Launcher with XDG application discovery and GIO launching.
- [x] Control Center: Wi-Fi/Bluetooth/night-light/power-profile quick settings,
      audio volume and mute (PipeWire/PulseAudio), display brightness (sysfs
      backlight), battery status (UPower), session actions (logind), and theme,
      text-scaling, reduced-motion, and reduced-decoration toggles.
- [x] Notification center: `org.freedesktop.Notifications` D-Bus server with
      replaces-id support, actions, urgency handling, do-not-disturb, history,
      panel badge, and non-blocking toasts that respect reduced motion.
- [x] Customizable Dock: position (bottom/top/left/right), icon size,
      auto-hide with edge reveal, pin/unpin via context menu, running-only
      mode, and persistent preferences.
- [x] Super menu: pinned favorites grid, application search, and file
      search across the home directory (bounded, off-thread) with default
      application opening.
- [x] Event-driven system integration: panel network and battery indicators
      update from D-Bus property signals instead of polling.
- [x] Optional native layer surfaces (`layer-shell` feature): background,
      panel, dock, toasts, and Super menu as separate `wlr-layer-shell`
      surfaces with per-monitor placement and hot-plug handling.

Later milestones (per `DESIGN.md`): widget framework, full settings
application, window management/compositor integration, one panel per
monitor, foreign-toplevel window tracking, and a global Super shortcut.

## Architecture

| Crate | Responsibility |
| --- | --- |
| `crates/nbd-tokens` | Pure-Rust design tokens, theme validation, GTK CSS generation |
| `crates/nbd-dotmatrix` | Generated 5x7 glyph patterns and dot layout math |
| `crates/nbd-ui` | Token-driven GTK4 primitives and composed components |
| `crates/nbd-shell` | Wayland shell application, app discovery, session controls, Control Center backends, notification server |

Components consume `ThemeContext` or `&NbdTheme` rather than defining their
own palette, typography, or spacing values.

## Requirements

- Rust (edition 2021)
- GTK 4.12+ with development headers (`libgtk-4-dev`), Cairo, GIO
- A Wayland compositor (or `--windowed` for development on X11/a nested session)

## Build and run

```sh
cargo build --workspace
cargo test --workspace
cargo run -p nbd-shell
```

Useful flags:

```sh
cargo run -p nbd-shell -- --theme light
cargo run -p nbd-shell -- --theme high-contrast
cargo run -p nbd-shell -- --reduced-motion --reduced-decoration
cargo run -p nbd-shell -- --text-scale 1.25 --dot-scale 1.15
cargo run -p nbd-shell -- --windowed      # regular window, for development
cargo run -p nbd-shell -- --monitor 1     # second output (layer mode)
```

Respects `org.gnome.desktop.interface` `text-scaling-factor` and
`color-scheme`, and GTK's `gtk-enable-animations` setting, unless overridden
on the command line.

## Layer surfaces (optional)

By default NBD is one regular window. On a Wayland compositor that supports
`wlr-layer-shell` (KWin, Sway, Hyprland, ...) the `layer-shell` feature gives
the background, panel, dock, toasts, and Super menu their own surfaces:

```sh
# gtk4-layer-shell must be installed (distro package or built from source)
cargo build -p nbd-shell --features layer-shell
cargo run -p nbd-shell --features layer-shell
```

If the library lives in a non-standard prefix, point the build and runtime at
it:

```sh
export PKG_CONFIG_PATH="$prefix/lib/x86_64-linux-gnu/pkgconfig"
export LD_LIBRARY_PATH="$prefix/lib/x86_64-linux-gnu"
```

The surfaces are placed on the output selected with `--monitor N` (default 0)
and are re-anchored when monitors are plugged or unplugged. One panel and dock
per monitor is not implemented yet. `--windowed` always keeps the single-window
layout, and on compositors without layer-shell support the shell falls back to
it automatically.

## Configuration

Dock preferences are stored in `$XDG_CONFIG_HOME/nbd/config.toml`
(`~/.config/nbd/config.toml` by default) and written by the Control Center:

```toml
[dock]
position = "bottom"   # bottom | top | left | right
icon-size = 24        # 16..48
auto-hide = false
only-running = false
pinned = ["firefox.desktop", "org.gnome.Terminal.desktop"]

[appearance]
theme = "dark"              # dark | light | high-contrast
reduced-motion = false
reduced-decoration = false
```

`pinned` is optional; when absent the built-in default set is used. Pin or
unpin applications by right-clicking a Dock item (or right-clicking a
favorite in the Super menu).

The file is optional; unknown keys and malformed values are ignored and
defaults are used, so a hand-edited file can never prevent the shell from
starting. Writes are atomic and update known keys in place, preserving
comments and unknown settings. Command-line flags win over saved values,
which win over desktop-wide settings.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+Space` / `Alt+Space` / `Super+Space` / `Super+S` | Open/close Super menu |
| `↑` / `↓` | Navigate Launcher results |
| `Enter` | Launch selected application |
| `Esc` | Close Super menu |
| `Ctrl+Q` | Quit shell |

The Super menu also opens from the panel's grid button. Binding the bare
`Super` key requires compositor-level integration (or the GlobalShortcuts
portal) planned for a later milestone; `Super+Space` and `Super+S` work while
the shell window has focus.

## System integration

NBD uses the services already running on the machine instead of implementing
hardware control itself:

| Feature | Service |
| --- | --- |
| Network state, Wi-Fi toggle | NetworkManager (`org.freedesktop.NetworkManager`) |
| Bluetooth toggle | BlueZ (`org.bluez`) |
| Battery | UPower (`org.freedesktop.UPower`) |
| Power profile | power-profiles-daemon (`net.hadess.PowerProfiles`) |
| Night light | GNOME color settings (KWin Night Light is read-only) |
| Brightness | systemd-logind `Session.SetBrightness` (sysfs fallback) |
| Session actions | systemd-logind (`Session.Lock` for the current session) |
| Notifications | `org.freedesktop.Notifications` (NBD is the server) |
| Audio | PipeWire (`wpctl`) with PulseAudio (`pactl`) fallback |
| Open windows (dock) | KWin D-Bus window list; process inspection as fallback |

Every backend is optional: when a service or device is missing, the matching
control is hidden rather than failing.

The lock action asks the current logind session to lock. A screen locker
(swaylock, kscreensaver, hyprlock, GNOME Shell's locker, ...) must be
registered on the session to actually show a lock screen; otherwise logind
only records the lock request and NBD reports the failure.

The notification server stays inactive when another notification daemon
already owns `org.freedesktop.Notifications` on the session bus; it never
replaces a running server.

## Accessibility

- Keyboard-first Launcher and Dock navigation, with visible focus rings that
  change border width as well as contrast.
- Accessible labels and roles on interactive controls.
- High-contrast theme, text scaling, reduced motion, and reduced decoration.
- Locale-aware clock and date formatting via GLib/GTK.
- Status is never communicated by color alone.

## License

MIT — see [LICENSE](LICENSE). Design tokens and Dot Matrix patterns are
original to this project.
