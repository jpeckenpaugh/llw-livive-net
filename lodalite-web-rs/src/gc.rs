//! Deterministic GC state machine.

use core::fmt;

/// GC phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GcPhase {
    /// No collection.
    Idle,
    /// Young-generation collection.
    Scavenge,
    /// Mark phase.
    Mark,
    /// Sweep phase.
    Sweep,
    /// Compact phase.
    Compact,
    /// Finalization.
    Finalize,
}

impl GcPhase {
    /// Text label.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Scavenge => "scavenge",
            Self::Mark => "mark",
            Self::Sweep => "sweep",
            Self::Compact => "compact",
            Self::Finalize => "finalize",
        }
    }
}

/// GC state and telemetry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GcState {
    /// Current phase.
    pub phase: GcPhase,
    /// Collection cycle.
    pub cycle: u32,
    /// Bytes before collection.
    pub bytes_before: u64,
    /// Bytes after collection.
    pub bytes_after: u64,
    /// Pause ticks.
    pub pause_ticks: u64,
    /// Promotions.
    pub promotions: u32,
}

impl GcState {
    /// Create an idle GC state.
    pub const fn new() -> Self {
        Self {
            phase: GcPhase::Idle,
            cycle: 0,
            bytes_before: 0,
            bytes_after: 0,
            pause_ticks: 0,
            promotions: 0,
        }
    }

    /// Begin a collection.
    pub fn begin(&mut self, bytes_before: u64) {
        self.cycle = self.cycle.saturating_add(1);
        self.bytes_before = bytes_before;
        self.bytes_after = bytes_before;
        self.phase = GcPhase::Scavenge;
    }

    /// Advance one phase.
    pub fn advance(&mut self) -> GcPhase {
        self.pause_ticks = self.pause_ticks.saturating_add(1);
        self.phase = match self.phase {
            GcPhase::Scavenge => GcPhase::Mark,
            GcPhase::Mark => GcPhase::Sweep,
            GcPhase::Sweep => GcPhase::Compact,
            GcPhase::Compact => GcPhase::Finalize,
            GcPhase::Finalize | GcPhase::Idle => GcPhase::Idle,
        };
        self.phase
    }

    /// Complete collection with the remaining bytes.
    pub fn finish(&mut self, bytes_after: u64) {
        self.bytes_after = bytes_after;
        self.phase = GcPhase::Idle;
    }

    /// Write as text.
    pub fn write_text(&self, out: &mut impl fmt::Write) -> fmt::Result {
        writeln!(
            out,
            "gc|{}|cycle|{}|before|{}|after|{}|pause|{}|promotions|{}",
            self.phase.as_str(),
            self.cycle,
            self.bytes_before,
            self.bytes_after,
            self.pause_ticks,
            self.promotions
        )
    }
}

impl Default for GcState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::TextSink;

    #[test]
    fn gc_phases_progress() {
        let mut gc = GcState::new();
        gc.begin(100);
        assert_eq!(gc.phase, GcPhase::Scavenge);
        assert_eq!(gc.advance(), GcPhase::Mark);
        assert_eq!(gc.advance(), GcPhase::Sweep);
        assert_eq!(gc.advance(), GcPhase::Compact);
        assert_eq!(gc.advance(), GcPhase::Finalize);
        assert_eq!(gc.advance(), GcPhase::Idle);
        gc.finish(20);
        assert_eq!(gc.bytes_after, 20);
    }

    #[test]
    fn gc_renders() {
        let mut gc = GcState::new();
        gc.begin(100);
        let mut sink = TextSink::<256>::new();
        gc.write_text(&mut sink).unwrap();
        assert!(sink.as_str().contains("gc|scavenge|cycle|1"));
    }
}
