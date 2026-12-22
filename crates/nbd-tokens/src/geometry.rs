//! Spacing, radii, border, opacity, elevation, and icon tokens
//! (DESIGN.md §5 and §6.1).

/// Base spacing unit: 4 logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpacingTokens {
    pub s1: i32,
    pub s2: i32,
    pub s3: i32,
    pub s4: i32,
    pub s5: i32,
    pub s6: i32,
    pub s8: i32,
    pub s10: i32,
    pub s12: i32,
    pub s16: i32,
}

impl SpacingTokens {
    pub const BASE: Self = Self {
        s1: 4,
        s2: 8,
        s3: 12,
        s4: 16,
        s5: 20,
        s6: 24,
        s8: 32,
        s10: 40,
        s12: 48,
        s16: 64,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RadiusTokens {
    pub none: i32,
    pub sm: i32,
    pub md: i32,
    pub lg: i32,
    pub xl: i32,
    pub pill: i32,
}

impl RadiusTokens {
    pub const BASE: Self = Self {
        none: 0,
        sm: 6,
        md: 10,
        lg: 14,
        xl: 20,
        pill: 999,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BorderTokens {
    pub width: f32,
    pub focus_width: f32,
    pub focus_offset: i32,
}

impl BorderTokens {
    pub const BASE: Self = Self {
        width: 1.0,
        focus_width: 2.0,
        focus_offset: 2,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpacityTokens {
    pub disabled: f32,
    pub subtle: f32,
    pub backdrop: f32,
}

impl OpacityTokens {
    pub const BASE: Self = Self {
        disabled: 0.55,
        subtle: 0.65,
        backdrop: 0.72,
    };
}

/// Elevation is intentionally restrained: thin borders before shadows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElevationTokens {
    pub shadow_y: i32,
    pub shadow_blur: i32,
    pub shadow_opacity: f32,
}

impl ElevationTokens {
    pub const BASE: Self = Self {
        shadow_y: 4,
        shadow_blur: 18,
        shadow_opacity: 0.28,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconTokens {
    pub compact: i32,
    pub standard: i32,
    pub navigation: i32,
    pub prominent: i32,
    pub stroke_width: f32,
}

impl IconTokens {
    pub const BASE: Self = Self {
        compact: 16,
        standard: 20,
        navigation: 24,
        prominent: 32,
        stroke_width: 1.5,
    };
}
