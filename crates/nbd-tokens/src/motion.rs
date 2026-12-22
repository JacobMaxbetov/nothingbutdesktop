//! Motion timing tokens and reduced-motion handling (DESIGN.md §10).

use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionStep {
    Instant,
    Fast,
    Normal,
    Slow,
    Emphasis,
}

/// Durations in milliseconds from DESIGN.md §10.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MotionTokens {
    pub instant_ms: u32,
    pub fast_ms: u32,
    pub normal_ms: u32,
    pub slow_ms: u32,
    pub emphasis_ms: u32,
    pub reduced: bool,
}

impl MotionTokens {
    pub const BASE: Self = Self {
        instant_ms: 80,
        fast_ms: 120,
        normal_ms: 180,
        slow_ms: 260,
        emphasis_ms: 360,
        reduced: false,
    };

    pub fn duration(self, step: MotionStep) -> Duration {
        Duration::from_millis(u64::from(self.ms(step)))
    }

    /// Returns `0` when reduced motion is requested.
    pub fn ms(self, step: MotionStep) -> u32 {
        if self.reduced {
            return 0;
        }
        match step {
            MotionStep::Instant => self.instant_ms,
            MotionStep::Fast => self.fast_ms,
            MotionStep::Normal => self.normal_ms,
            MotionStep::Slow => self.slow_ms,
            MotionStep::Emphasis => self.emphasis_ms,
        }
    }
}
