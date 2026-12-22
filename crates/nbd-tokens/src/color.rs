//! Color tokens and basic color math.
//!
//! All values come from `DESIGN.md` section 3. No component should hard-code
//! a color; consume these tokens instead.

/// An sRGB color with 8-bit channels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Parses a `#RRGGBB` hex string. Returns `None` for malformed input.
    pub fn from_hex(hex: &str) -> Option<Self> {
        let hex = hex.strip_prefix('#').unwrap_or(hex);
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let value = u32::from_str_radix(hex, 16).ok()?;
        Some(Self {
            r: ((value >> 16) & 0xff) as u8,
            g: ((value >> 8) & 0xff) as u8,
            b: (value & 0xff) as u8,
        })
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// Relative luminance per WCAG 2.1.
    pub fn relative_luminance(self) -> f64 {
        fn linear(channel: u8) -> f64 {
            let c = f64::from(channel) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * linear(self.r) + 0.7152 * linear(self.g) + 0.0722 * linear(self.b)
    }

    /// WCAG contrast ratio between two colors, in `[1.0, 21.0]`.
    pub fn contrast_ratio(self, other: Self) -> f64 {
        let a = self.relative_luminance();
        let b = other.relative_luminance();
        let (light, dark) = if a >= b { (a, b) } else { (b, a) };
        (light + 0.05) / (dark + 0.05)
    }

    /// Linear blend between two colors (`t = 0.0` is `self`).
    pub fn mix(self, other: Self, t: f64) -> Self {
        let t = t.clamp(0.0, 1.0);
        let blend = |a: u8, b: u8| (f64::from(a) * (1.0 - t) + f64::from(b) * t).round() as u8;
        Self {
            r: blend(self.r, other.r),
            g: blend(self.g, other.g),
            b: blend(self.b, other.b),
        }
    }
}

/// Semantic color roles for a theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorTokens {
    pub background: Rgb,
    pub surface: Rgb,
    pub surface_raised: Rgb,
    pub surface_hover: Rgb,
    pub foreground: Rgb,
    pub foreground_muted: Rgb,
    pub foreground_subtle: Rgb,
    pub border: Rgb,
    pub accent: Rgb,
    pub success: Rgb,
    pub warning: Rgb,
    pub error: Rgb,
}

impl ColorTokens {
    /// Dark theme baseline from DESIGN.md §3.1.
    pub const DARK: Self = Self {
        background: Rgb::new(0x08, 0x08, 0x08),
        surface: Rgb::new(0x15, 0x15, 0x15),
        surface_raised: Rgb::new(0x20, 0x20, 0x20),
        surface_hover: Rgb::new(0x2A, 0x2A, 0x2A),
        foreground: Rgb::new(0xF4, 0xF4, 0xF4),
        foreground_muted: Rgb::new(0xA3, 0xA3, 0xA3),
        foreground_subtle: Rgb::new(0x73, 0x73, 0x73),
        border: Rgb::new(0x38, 0x38, 0x38),
        accent: Rgb::new(0xE6, 0x28, 0x28),
        success: Rgb::new(0x78, 0xA8, 0x8A),
        warning: Rgb::new(0xD6, 0xA3, 0x4A),
        error: Rgb::new(0xE0, 0x52, 0x52),
    };

    /// Light theme baseline from DESIGN.md §3.2. Semantic state colors are
    /// darkened slightly to stay legible on light surfaces while remaining
    /// distinct from the accent.
    pub const LIGHT: Self = Self {
        background: Rgb::new(0xF2, 0xF2, 0xF2),
        surface: Rgb::new(0xFF, 0xFF, 0xFF),
        surface_raised: Rgb::new(0xE8, 0xE8, 0xE8),
        surface_hover: Rgb::new(0xDE, 0xDE, 0xDE),
        foreground: Rgb::new(0x10, 0x10, 0x10),
        foreground_muted: Rgb::new(0x55, 0x55, 0x55),
        foreground_subtle: Rgb::new(0x77, 0x77, 0x77),
        border: Rgb::new(0xD0, 0xD0, 0xD0),
        accent: Rgb::new(0xD9, 0x23, 0x23),
        success: Rgb::new(0x2F, 0x6B, 0x4A),
        warning: Rgb::new(0x8C, 0x60, 0x14),
        error: Rgb::new(0xB4, 0x2B, 0x2B),
    };

    /// High-contrast theme for accessibility (DESIGN.md §11).
    pub const HIGH_CONTRAST: Self = Self {
        background: Rgb::new(0x00, 0x00, 0x00),
        surface: Rgb::new(0x0C, 0x0C, 0x0C),
        surface_raised: Rgb::new(0x18, 0x18, 0x18),
        surface_hover: Rgb::new(0x28, 0x28, 0x28),
        foreground: Rgb::new(0xFF, 0xFF, 0xFF),
        foreground_muted: Rgb::new(0xE0, 0xE0, 0xE0),
        foreground_subtle: Rgb::new(0xBC, 0xBC, 0xBC),
        border: Rgb::new(0x8C, 0x8C, 0x8C),
        accent: Rgb::new(0xFF, 0x4D, 0x4D),
        success: Rgb::new(0x82, 0xD1, 0xA0),
        warning: Rgb::new(0xFF, 0xC9, 0x66),
        error: Rgb::new(0xFF, 0x7A, 0x7A),
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip() {
        let c = Rgb::from_hex("#E62828").unwrap();
        assert_eq!(c, Rgb::new(230, 40, 40));
        assert_eq!(c.to_hex(), "#E62828");
        assert_eq!(Rgb::from_hex("080808").unwrap(), Rgb::new(8, 8, 8));
        assert!(Rgb::from_hex("#GGG").is_none());
        assert!(Rgb::from_hex("#12345").is_none());
    }

    #[test]
    fn contrast_extremes() {
        let black = Rgb::new(0, 0, 0);
        let white = Rgb::new(255, 255, 255);
        assert!((black.contrast_ratio(white) - 21.0).abs() < 0.001);
        assert!((black.contrast_ratio(black) - 1.0).abs() < 0.001);
    }
}
