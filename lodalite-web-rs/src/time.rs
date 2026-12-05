//! Deterministic logical time for replayable scenarios.

/// A configurable logical clock rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timebase {
    /// Logical ticks per second. Must be greater than zero.
    pub ticks_per_second: u32,
}

impl Timebase {
    /// Create a timebase.
    pub const fn new(ticks_per_second: u32) -> Self {
        Self { ticks_per_second }
    }

    /// Convert milliseconds to ticks using ceiling quantization.
    ///
    /// This is the "no earlier than intended" policy: an event requested at
    /// 500 ms occurs at the first tick at or after 500 ms.
    pub fn ticks_for_ms_ceil(self, milliseconds: u64) -> u64 {
        let product = milliseconds as u128 * self.ticks_per_second as u128;
        ((product + 999) / 1000) as u64
    }

    /// Convert milliseconds to ticks using floor quantization.
    pub fn ticks_for_ms_floor(self, milliseconds: u64) -> u64 {
        let product = milliseconds as u128 * self.ticks_per_second as u128;
        (product / 1000) as u64
    }

    /// Convert ticks to whole milliseconds.
    pub fn ticks_to_ms(self, ticks: u64) -> u64 {
        if self.ticks_per_second == 0 {
            return 0;
        }
        (ticks as u128 * 1000 / self.ticks_per_second as u128) as u64
    }

    /// Convert ticks to microseconds.
    pub fn ticks_to_us(self, ticks: u64) -> u64 {
        if self.ticks_per_second == 0 {
            return 0;
        }
        (ticks as u128 * 1_000_000 / self.ticks_per_second as u128) as u64
    }
}

/// A monotonic logical clock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    /// Current logical tick.
    pub tick: u64,
}

impl Clock {
    /// Create a clock at tick zero.
    pub const fn new() -> Self {
        Self { tick: 0 }
    }

    /// Set the current tick.
    pub fn set_tick(&mut self, tick: u64) {
        self.tick = tick;
    }

    /// Advance by a number of ticks.
    pub fn advance(&mut self, ticks: u64) {
        self.tick = self.tick.saturating_add(ticks);
    }

    /// Whole elapsed milliseconds at the given timebase.
    pub fn elapsed_ms(&self, timebase: Timebase) -> u64 {
        timebase.ticks_to_ms(self.tick)
    }

    /// Elapsed microseconds at the given timebase.
    pub fn elapsed_us(&self, timebase: Timebase) -> u64 {
        timebase.ticks_to_us(self.tick)
    }
}
