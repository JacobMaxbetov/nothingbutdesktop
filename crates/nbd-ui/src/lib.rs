//! # nbd-ui
//!
//! GTK4 UI primitives and composed components for the NBD desktop shell.
//! Every component consumes `nbd-tokens` through `ThemeContext` or a theme
//! reference; none define their own palette or typography values.

pub mod theme;
pub mod widgets;

pub use theme::ThemeContext;
