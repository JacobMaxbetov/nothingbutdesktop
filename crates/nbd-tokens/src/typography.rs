//! Typography roles, scale, and fallback chains (DESIGN.md §4).

/// Font families with a system fallback chain. No proprietary or unlicensed
/// assets are bundled; installed system fonts are used as available.
pub const FONT_UI: &str = "Inter, 'Noto Sans', 'Liberation Sans', 'DejaVu Sans', sans-serif";
pub const FONT_DISPLAY: &str = "Inter, 'Quicksand', 'Noto Sans', 'Liberation Sans', sans-serif";
pub const FONT_MONO: &str = "'IBM Plex Mono', 'JetBrains Mono', 'DejaVu Sans Mono', monospace";

/// Logical-pixel type scale from DESIGN.md §4.2.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypographyTokens {
    pub display_xl: f32,
    pub display_lg: f32,
    pub heading_lg: f32,
    pub heading_md: f32,
    pub title: f32,
    pub body: f32,
    pub body_sm: f32,
    pub caption: f32,
    pub text_scale: f32,
    pub tabular_numerals: bool,
}

impl TypographyTokens {
    pub const BASE: Self = Self {
        display_xl: 64.0,
        display_lg: 48.0,
        heading_lg: 32.0,
        heading_md: 24.0,
        title: 18.0,
        body: 14.0,
        body_sm: 12.0,
        caption: 10.0,
        text_scale: 1.0,
        tabular_numerals: true,
    };

    /// Returns the effective size for a role after user text scaling.
    pub fn scaled(&self, role: TypeRole) -> f32 {
        let base = match role {
            TypeRole::DisplayXl => self.display_xl,
            TypeRole::DisplayLg => self.display_lg,
            TypeRole::HeadingLg => self.heading_lg,
            TypeRole::HeadingMd => self.heading_md,
            TypeRole::Title => self.title,
            TypeRole::Body => self.body,
            TypeRole::BodySm => self.body_sm,
            TypeRole::Caption => self.caption,
        };
        base * self.text_scale
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeRole {
    DisplayXl,
    DisplayLg,
    HeadingLg,
    HeadingMd,
    Title,
    Body,
    BodySm,
    Caption,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontRole {
    Ui,
    Display,
    Mono,
}

impl FontRole {
    pub fn family(self) -> &'static str {
        match self {
            Self::Ui => FONT_UI,
            Self::Display => FONT_DISPLAY,
            Self::Mono => FONT_MONO,
        }
    }
}

/// CSS `font-variant-numeric` value derived from token configuration.
pub fn numeric_variant(tabular: bool) -> &'static str {
    if tabular {
        "tabular-nums"
    } else {
        "normal"
    }
}
