//! Shell configuration from CLI flags and desktop settings.

use clap::Parser;
use gio::prelude::SettingsExt;
use nbd_tokens::{NbdTheme, ThemeMode};

use crate::prefs::Prefs;

#[derive(Parser, Debug, Clone)]
#[command(
    name = "nbd-shell",
    version,
    about = "Nothing, but Desktop (NBD) — Wayland desktop shell 0.1",
    long_about = "NBD is an independent Nothing-inspired desktop environment. It is not affiliated with Nothing Technology Limited."
)]
pub struct Args {
    /// Initial color theme (defaults to dark, or the desktop color scheme)
    #[arg(long, value_parser = parse_theme)]
    pub theme: Option<ThemeMode>,

    /// Disable decorative dot patterns (reduced decoration)
    #[arg(long)]
    pub reduced_decoration: bool,

    /// Disable motion transitions
    #[arg(long)]
    pub reduced_motion: bool,

    /// Text scaling multiplier (0.75..=2.0)
    #[arg(long, value_name = "FACTOR")]
    pub text_scale: Option<f32>,

    /// Scale factor for the Dot Matrix clock
    #[arg(long, value_name = "FACTOR", default_value_t = 1.0)]
    pub dot_scale: f64,

    /// Hide the Dock at startup
    #[arg(long)]
    pub no_dock: bool,

    /// Run in a regular window instead of fullscreen (development)
    #[arg(long)]
    pub windowed: bool,

    /// Monitor index for the shell surfaces (0 is the first output)
    #[arg(long, default_value_t = 0)]
    pub monitor: u32,
}

fn parse_theme(value: &str) -> Result<ThemeMode, String> {
    ThemeMode::parse(value)
        .ok_or_else(|| format!("expected 'dark', 'light', or 'high-contrast', got '{value}'"))
}

#[derive(Clone, Debug)]
pub struct Config {
    pub theme: NbdTheme,
    pub dot_scale: f64,
    pub show_dock: bool,
    pub start_fullscreen: bool,
    pub monitor: u32,
}

impl Config {
    pub fn from_args(args: Args) -> Self {
        let saved = Prefs::load();
        // Command line wins over saved choices; saved choices win over the
        // desktop color scheme.
        let requested_theme = args.theme.or(saved.appearance.theme);
        let mut theme = NbdTheme::new(requested_theme.unwrap_or(ThemeMode::Dark));

        // Respect desktop-wide accessibility and appearance settings where
        // they exist, unless overridden explicitly on the command line.
        if let Some(settings) = desktop_interface_settings() {
            let schema = settings.settings_schema();
            if args.text_scale.is_none()
                && schema
                    .as_ref()
                    .map(|s| s.has_key("text-scaling-factor"))
                    .unwrap_or(false)
            {
                let scale = settings.double("text-scaling-factor");
                theme.typography.text_scale = scale.clamp(0.75, 2.0) as f32;
            }
            if requested_theme.is_none()
                && schema
                    .as_ref()
                    .map(|s| s.has_key("color-scheme"))
                    .unwrap_or(false)
            {
                let prefers_light = settings.string("color-scheme").as_str() == "prefer-light";
                theme = NbdTheme::new(resolve_initial_mode(requested_theme, prefers_light));
            }
        }

        if let Some(scale) = args.text_scale {
            theme = theme.with_text_scale(scale);
        }

        theme = theme.with_reduced_motion(
            args.reduced_motion || saved.appearance.reduced_motion.unwrap_or(false),
        );
        theme = theme.with_reduced_decoration(
            args.reduced_decoration || saved.appearance.reduced_decoration.unwrap_or(false),
        );

        for issue in theme.validate() {
            eprintln!("NBD theme warning: {}", issue.message);
        }

        Self {
            theme,
            dot_scale: args.dot_scale.clamp(0.5, 2.0),
            show_dock: !args.no_dock,
            start_fullscreen: !args.windowed,
            monitor: args.monitor,
        }
    }
}

fn desktop_interface_settings() -> Option<gio::Settings> {
    let source = gio::SettingsSchemaSource::default()?;
    let schema = source.lookup("org.gnome.desktop.interface", true)?;
    Some(gio::Settings::new_full(
        &schema,
        None::<&gio::SettingsBackend>,
        None,
    ))
}

/// Chooses the starting theme. An explicit CLI choice always wins; the
/// desktop color scheme only applies when the user did not ask for one.
fn resolve_initial_mode(requested: Option<ThemeMode>, desktop_prefers_light: bool) -> ThemeMode {
    match requested {
        Some(mode) => mode,
        None if desktop_prefers_light => ThemeMode::Light,
        None => ThemeMode::Dark,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_theme_beats_desktop_preference() {
        assert_eq!(
            resolve_initial_mode(Some(ThemeMode::Dark), true),
            ThemeMode::Dark
        );
        assert_eq!(
            resolve_initial_mode(Some(ThemeMode::HighContrast), true),
            ThemeMode::HighContrast
        );
    }

    #[test]
    fn desktop_preference_applies_without_a_flag() {
        assert_eq!(resolve_initial_mode(None, true), ThemeMode::Light);
        assert_eq!(resolve_initial_mode(None, false), ThemeMode::Dark);
    }
}
