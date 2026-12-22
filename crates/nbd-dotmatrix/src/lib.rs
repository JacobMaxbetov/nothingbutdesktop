//! # nbd-dotmatrix
//!
//! A generated 5x7 Dot Matrix pattern for NBD's signature displays
//! (DESIGN.md §4.1 and §6.2). Patterns are defined in code rather than
//! bundling a licensed dot-matrix typeface, so there are no font licensing
//! concerns and no external assets to ship.
//!
//! Intended for large clock numerals, short section labels, and status
//! visualizations — never for dense body copy.

/// Width of a full glyph in dot columns.
pub const GLYPH_COLS: usize = 5;
/// Height of a full glyph in dot rows.
pub const GLYPH_ROWS: usize = 7;

/// A 5x7 pattern. Bit `col` of `rows[row]` is set when the dot at
/// `(col, row)` is lit; `col = 0` is the leftmost column.
pub type Pattern = [u8; GLYPH_ROWS];

/// Digits 0-9 and punctuation used by the clock and status labels.
pub const DIGIT_PATTERNS: [Pattern; 10] = [
    // 0
    [
        0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
    ],
    // 1
    [
        0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
    ],
    // 2
    [
        0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
    ],
    // 3
    [
        0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
    ],
    // 4
    [
        0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
    ],
    // 5
    [
        0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
    ],
    // 6
    [
        0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110,
    ],
    // 7
    [
        0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
    ],
    // 8
    [
        0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
    ],
    // 9
    [
        0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b11100,
    ],
];

const PUNCTUATION: &[(char, Pattern)] = &[
    (':', [0b000, 0b010, 0b010, 0b000, 0b010, 0b010, 0b000]),
    ('.', [0b000, 0b000, 0b000, 0b000, 0b000, 0b110, 0b110]),
    ('-', [0b000, 0b000, 0b000, 0b111, 0b000, 0b000, 0b000]),
    ('/', [0b001, 0b001, 0b010, 0b010, 0b100, 0b100, 0b100]),
    (' ', [0b000, 0b000, 0b000, 0b000, 0b000, 0b000, 0b000]),
];

/// Uppercase 5x7 glyphs for short technical labels only.
const LETTERS: &[(char, Pattern)] = &[
    (
        'A',
        [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
    ),
    (
        'B',
        [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
    ),
    (
        'C',
        [
            0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
        ],
    ),
    (
        'D',
        [
            0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
        ],
    ),
    (
        'E',
        [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
    ),
    (
        'F',
        [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
    ),
    (
        'G',
        [
            0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110,
        ],
    ),
    (
        'H',
        [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
    ),
    (
        'I',
        [
            0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
    ),
    (
        'J',
        [
            0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100,
        ],
    ),
    (
        'K',
        [
            0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
        ],
    ),
    (
        'L',
        [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
    ),
    (
        'M',
        [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
    ),
    (
        'N',
        [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
    ),
    (
        'O',
        [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
    ),
    (
        'P',
        [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
    ),
    (
        'Q',
        [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
        ],
    ),
    (
        'R',
        [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
    ),
    (
        'S',
        [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
    ),
    (
        'T',
        [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
    ),
    (
        'U',
        [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
    ),
    (
        'V',
        [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
    ),
    (
        'W',
        [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001,
        ],
    ),
    (
        'X',
        [
            0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
        ],
    ),
    (
        'Y',
        [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
    ),
    (
        'Z',
        [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ],
    ),
];

/// Returns the 5x7 pattern for a character, if supported.
/// Lowercase letters resolve to their uppercase equivalent.
pub fn pattern_for(ch: char) -> Option<Pattern> {
    if let Some(digit) = ch.to_digit(10) {
        return DIGIT_PATTERNS.get(digit as usize).copied();
    }
    let upper = ch.to_ascii_uppercase();
    for &(key, pattern) in PUNCTUATION {
        if key == ch {
            return Some(pattern);
        }
    }
    for &(key, pattern) in LETTERS {
        if key == upper {
            return Some(pattern);
        }
    }
    None
}

/// Number of 5-column grid slots a character occupies before the inter-glyph gap.
fn columns_for(ch: char) -> usize {
    match ch {
        ':' | '.' | '-' | '/' | ' ' => 3,
        _ => GLYPH_COLS,
    }
}

/// Layout configuration for a Dot Matrix display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DotMatrixLayout {
    /// Distance between adjacent dot centers, in logical pixels.
    pub dot_pitch: f64,
    /// Radius of each dot, in logical pixels.
    pub dot_radius: f64,
    /// Extra space between glyphs, in logical pixels.
    pub char_gap: f64,
    /// Draw unlit grid dots. Disable via reduced-decoration setting.
    pub show_inactive: bool,
}

impl Default for DotMatrixLayout {
    fn default() -> Self {
        Self {
            dot_pitch: 12.0,
            dot_radius: 2.4,
            char_gap: 12.0,
            show_inactive: true,
        }
    }
}

impl DotMatrixLayout {
    /// Total width and height of `text` in logical pixels.
    pub fn measure(&self, text: &str) -> (f64, f64) {
        let chars: Vec<char> = text.chars().collect();
        if chars.is_empty() {
            return (0.0, 0.0);
        }
        let width = chars
            .iter()
            .enumerate()
            .map(|(i, ch)| {
                let glyph = columns_for(*ch) as f64 * self.dot_pitch;
                if i + 1 < chars.len() {
                    glyph + self.char_gap
                } else {
                    glyph
                }
            })
            .sum();
        (width, GLYPH_ROWS as f64 * self.dot_pitch)
    }

    /// Produces dot centers and active state for `text`, relative to `(0, 0)`.
    /// The center of the first dot is at `(dot_pitch / 2, dot_pitch / 2)`.
    pub fn dots(&self, text: &str) -> Vec<Dot> {
        let mut dots = Vec::new();
        let mut origin_x = 0.0;

        for (index, ch) in text.chars().enumerate() {
            let cols = columns_for(ch);
            let pattern = pattern_for(ch).unwrap_or([0; GLYPH_ROWS]);
            for (row, bits) in pattern.iter().enumerate() {
                for col in 0..cols {
                    // Patterns are written visually: the most significant bit
                    // of the glyph-width field is the leftmost column.
                    let bit = cols - 1 - col;
                    let active = (bits >> bit) & 1 == 1;
                    if active || self.show_inactive {
                        dots.push(Dot {
                            x: origin_x + (col as f64 + 0.5) * self.dot_pitch,
                            y: (row as f64 + 0.5) * self.dot_pitch,
                            active,
                        });
                    }
                }
            }
            origin_x += cols as f64 * self.dot_pitch + self.char_gap;
            let _ = index;
        }
        dots
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    pub x: f64,
    pub y: f64,
    pub active: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_digits_and_letters_have_patterns() {
        for ch in "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz:.-/ ".chars() {
            assert!(pattern_for(ch).is_some(), "missing glyph for {ch:?}");
        }
        assert!(pattern_for('Ж').is_none());
    }

    #[test]
    fn digits_have_reasonable_dot_count() {
        for pattern in DIGIT_PATTERNS {
            let lit: u32 = pattern.iter().map(|row| row.count_ones()).sum();
            assert!((10..=20).contains(&lit), "unexpected dot count: {lit}");
        }
    }

    #[test]
    fn measure_matches_dots_bounds() {
        let layout = DotMatrixLayout::default();
        let text = "12:34";
        let (width, height) = layout.measure(text);
        let dots = layout.dots(text);
        assert!(dots.iter().all(|d| d.x <= width && d.y <= height));
        assert!(dots.iter().any(|d| d.active));
        assert!(dots.iter().any(|d| !d.active));
        assert!(layout.measure("").0 == 0.0);
    }

    #[test]
    fn reduced_decoration_drops_inactive_dots() {
        let layout = DotMatrixLayout {
            show_inactive: false,
            ..Default::default()
        };
        assert!(layout.dots("09").iter().all(|d| d.active));
    }

    #[test]
    fn glyphs_are_oriented_like_their_bit_patterns() {
        // 'J' top row is 0b00111: the three low bits are set. Since patterns
        // are written visually (MSB leftmost), they must appear on the right.
        let layout = DotMatrixLayout {
            show_inactive: false,
            ..Default::default()
        };
        let pitch = layout.dot_pitch;
        let xs: Vec<f64> = layout
            .dots("J")
            .into_iter()
            .filter(|d| d.y < pitch)
            .map(|d| d.x / pitch - 0.5)
            .collect();
        assert_eq!(xs, vec![2.0, 3.0, 4.0]);

        // The colon is centered in its 3-column cell.
        let xs: Vec<f64> = layout
            .dots(":")
            .into_iter()
            .filter(|d| d.y > pitch && d.y < 2.0 * pitch)
            .map(|d| d.x / pitch - 0.5)
            .collect();
        assert_eq!(xs, vec![1.0]);
    }
}
