//! # nbd-tokens
//!
//! Centralized, typed design tokens for Nothing, but Desktop (NBD).
//! Every NBD component consumes these tokens; the GTK stylesheet is generated
//! from them so values are never duplicated as unrelated hard-coded strings.
//!
//! See `DESIGN.md` for the normative design system.

pub mod color;
pub mod css;
pub mod geometry;
pub mod motion;
pub mod theme;
pub mod typography;

pub use color::{ColorTokens, Rgb};
pub use css::generate as generate_css;
pub use geometry::{
    BorderTokens, ElevationTokens, IconTokens, OpacityTokens, RadiusTokens, SpacingTokens,
};
pub use motion::{MotionStep, MotionTokens};
pub use theme::{IssueLevel, NbdTheme, ThemeIssue, ThemeMode};
pub use typography::{FontRole, TypeRole, TypographyTokens};
