//! Central theme aggregate and accessibility validation.

use crate::color::{ColorTokens, Rgb};
use crate::geometry::{
    BorderTokens, ElevationTokens, IconTokens, OpacityTokens, RadiusTokens, SpacingTokens,
};
use crate::motion::MotionTokens;
use crate::typography::TypographyTokens;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThemeMode {
    Dark,
    Light,
    HighContrast,
}

impl ThemeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
            Self::HighContrast => "high-contrast",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            "high-contrast" | "high_contrast" | "contrast" => Some(Self::HighContrast),
            _ => None,
        }
    }

    pub fn colors(self) -> ColorTokens {
        match self {
            Self::Dark => ColorTokens::DARK,
            Self::Light => ColorTokens::LIGHT,
            Self::HighContrast => ColorTokens::HIGH_CONTRAST,
        }
    }
}

/// Complete set of design tokens consumed by NBD components.
#[derive(Clone, Debug, PartialEq)]
pub struct NbdTheme {
    pub mode: ThemeMode,
    pub colors: ColorTokens,
    pub typography: TypographyTokens,
    pub spacing: SpacingTokens,
    pub radii: RadiusTokens,
    pub motion: MotionTokens,
    pub border: BorderTokens,
    pub opacity: OpacityTokens,
    pub elevation: ElevationTokens,
    pub icons: IconTokens,
    /// Disables decorative dot grids while preserving functional Dot Matrix
    /// content such as the clock (DESIGN.md §6.2).
    pub reduced_decoration: bool,
}

impl NbdTheme {
    pub fn new(mode: ThemeMode) -> Self {
        Self {
            mode,
            colors: mode.colors(),
            typography: TypographyTokens::BASE,
            spacing: SpacingTokens::BASE,
            radii: RadiusTokens::BASE,
            motion: MotionTokens::BASE,
            border: BorderTokens::BASE,
            opacity: OpacityTokens::BASE,
            elevation: ElevationTokens::BASE,
            icons: IconTokens::BASE,
            reduced_decoration: false,
        }
    }

    pub fn with_text_scale(mut self, scale: f32) -> Self {
        self.typography.text_scale = scale.clamp(0.75, 2.0);
        self
    }

    pub fn with_reduced_motion(mut self, reduced: bool) -> Self {
        self.motion.reduced = reduced;
        self
    }

    pub fn with_reduced_decoration(mut self, reduced: bool) -> Self {
        self.reduced_decoration = reduced;
        self
    }

    /// Generates GTK CSS exclusively from these tokens. Components reference
    /// the resulting class names instead of defining their own colors or sizes.
    pub fn to_css(&self) -> String {
        crate::css::generate(self)
    }

    /// Checks the theme against the accessibility rules in DESIGN.md.
    pub fn validate(&self) -> Vec<ThemeIssue> {
        let mut issues = Vec::new();
        let c = &self.colors;

        check_contrast(
            &mut issues,
            "foreground on background",
            c.foreground,
            c.background,
            7.0,
        );
        check_contrast(
            &mut issues,
            "foreground on surface",
            c.foreground,
            c.surface,
            7.0,
        );
        check_contrast(
            &mut issues,
            "foreground on surface-raised",
            c.foreground,
            c.surface_raised,
            7.0,
        );
        check_contrast(
            &mut issues,
            "foreground-muted on surface",
            c.foreground_muted,
            c.surface,
            4.5,
        );
        check_contrast(
            &mut issues,
            "foreground-subtle on surface",
            c.foreground_subtle,
            c.surface,
            3.0,
        );
        check_contrast(&mut issues, "border on surface", c.border, c.surface, 1.3);

        if c.accent == c.success || c.accent == c.warning || c.accent == c.error {
            issues.push(ThemeIssue {
                level: IssueLevel::Error,
                message: "accent must remain distinguishable from semantic state colors".into(),
            });
        }

        if self.typography.text_scale < 0.75 || self.typography.text_scale > 2.0 {
            issues.push(ThemeIssue {
                level: IssueLevel::Error,
                message: "text scale outside supported range 0.75..=2.0".into(),
            });
        }

        issues
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueLevel {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeIssue {
    pub level: IssueLevel,
    pub message: String,
}

fn check_contrast(issues: &mut Vec<ThemeIssue>, pair: &str, a: Rgb, b: Rgb, minimum: f64) {
    let ratio = a.contrast_ratio(b);
    if ratio + 0.005 < minimum {
        issues.push(ThemeIssue {
            level: IssueLevel::Error,
            message: format!("{pair}: contrast {ratio:.2}:1 is below {minimum:.2}:1"),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baseline_themes_pass_validation() {
        for mode in [ThemeMode::Dark, ThemeMode::Light, ThemeMode::HighContrast] {
            let issues = NbdTheme::new(mode).validate();
            assert!(issues.is_empty(), "{mode:?}: {issues:?}");
        }
    }

    #[test]
    fn modes_roundtrip() {
        for mode in [ThemeMode::Dark, ThemeMode::Light, ThemeMode::HighContrast] {
            assert_eq!(ThemeMode::parse(mode.as_str()), Some(mode));
        }
        assert_eq!(ThemeMode::parse("unknown"), None);
    }

    #[test]
    fn reduced_motion_zeroes_durations() {
        use crate::motion::MotionStep;
        let theme = NbdTheme::new(ThemeMode::Dark).with_reduced_motion(true);
        assert_eq!(theme.motion.ms(MotionStep::Normal), 0);
        assert_eq!(
            NbdTheme::new(ThemeMode::Dark).motion.ms(MotionStep::Normal),
            180
        );
    }
}
