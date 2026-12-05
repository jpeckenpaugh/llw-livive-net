//! Inspectable browser telemetry: metadata, events, console, and network logs.

use core::fmt;

use crate::text::FixedText;

/// Browser metadata projection.
pub struct Metadata<'a> {
    /// Current browser mode.
    pub mode: &'a str,
    /// Current URL.
    pub url: &'a str,
    /// Current title.
    pub title: &'a str,
    /// Loading state.
    pub loading: bool,
    /// History index.
    pub history_index: u32,
    /// History length.
    pub history_len: u32,
    /// Screen columns.
    pub cols: usize,
    /// Screen rows.
    pub rows: usize,
    /// Scroll position.
    pub scroll: usize,
    /// Focused element.
    pub focus: &'a str,
    /// Document ready state.
    pub ready_state: &'a str,
    /// Pending requests.
    pub pending_requests: u32,
    /// Completed requests.
    pub completed_requests: u32,
    /// Failed requests.
    pub failed_requests: u32,
    /// Timebase in Hz.
    pub timebase_hz: u32,
    /// Current logical tick.
    pub tick: u64,
    /// Engine state.
    pub engine_state: &'a str,
    /// Heap used bytes.
    pub heap_used: u64,
    /// GC phase.
    pub gc_phase: &'a str,
}

/// Write metadata as `key|value` lines.
pub fn write_metadata(out: &mut impl fmt::Write, meta: &Metadata<'_>) -> fmt::Result {
    writeln!(out, "mode|{}", meta.mode)?;
    writeln!(out, "url|{}", meta.url)?;
    writeln!(out, "title|{}", meta.title)?;
    writeln!(out, "loading|{}", meta.loading)?;
    writeln!(out, "history_index|{}", meta.history_index)?;
    writeln!(out, "history_len|{}", meta.history_len)?;
    writeln!(out, "cols|{}", meta.cols)?;
    writeln!(out, "rows|{}", meta.rows)?;
    writeln!(out, "scroll|{}", meta.scroll)?;
    writeln!(out, "focus|{}", meta.focus)?;
    writeln!(out, "ready_state|{}", meta.ready_state)?;
    writeln!(out, "pending_requests|{}", meta.pending_requests)?;
    writeln!(out, "completed_requests|{}", meta.completed_requests)?;
    writeln!(out, "failed_requests|{}", meta.failed_requests)?;
    writeln!(out, "timebase_hz|{}", meta.timebase_hz)?;
    writeln!(out, "tick|{}", meta.tick)?;
    writeln!(out, "engine_state|{}", meta.engine_state)?;
    writeln!(out, "heap_used|{}", meta.heap_used)?;
    writeln!(out, "gc_phase|{}", meta.gc_phase)?;
    Ok(())
}

/// Event kinds recorded under the browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    /// Navigation started.
    NavigationStart,
    /// Navigation committed.
    NavigationCommit,
    /// Navigation completed.
    NavigationComplete,
    /// Request started.
    RequestStart,
    /// Request completed.
    RequestEnd,
    /// Request timed out.
    Timeout,
    /// Keyboard input.
    Key,
    /// Pointer input.
    Click,
    /// Scroll event.
    Scroll,
    /// Console output.
    Console,
    /// Script started.
    ScriptStart,
    /// Script ended.
    ScriptEnd,
    /// Script error.
    ScriptError,
    /// Task ran.
    Task,
    /// Timer fired.
    Timer,
    /// Storage write.
    StorageWrite,
    /// Storage became visible.
    StorageVisible,
    /// GC started.
    GcStart,
    /// GC finished.
    GcEnd,
    /// Engine state changed.
    EngineTransition,
}

impl EventKind {
    /// Text label.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NavigationStart => "navigation_start",
            Self::NavigationCommit => "navigation_commit",
            Self::NavigationComplete => "navigation_complete",
            Self::RequestStart => "request_start",
            Self::RequestEnd => "request_end",
            Self::Timeout => "timeout",
            Self::Key => "key",
            Self::Click => "click",
            Self::Scroll => "scroll",
            Self::Console => "console",
            Self::ScriptStart => "script_start",
            Self::ScriptEnd => "script_end",
            Self::ScriptError => "script_error",
            Self::Task => "task",
            Self::Timer => "timer",
            Self::StorageWrite => "storage_write",
            Self::StorageVisible => "storage_visible",
            Self::GcStart => "gc_start",
            Self::GcEnd => "gc_end",
            Self::EngineTransition => "engine_transition",
        }
    }
}

/// One event record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventRecord {
    /// Monotonic sequence.
    pub seq: u64,
    /// Logical tick.
    pub tick: u64,
    /// Event kind.
    pub kind: EventKind,
    /// Actor/source label.
    pub actor: &'static str,
    /// Correlation id.
    pub correlation: u32,
    /// Numeric detail.
    pub detail: u32,
}

/// Fixed-capacity event ring.
pub struct EventLog<const N: usize> {
    entries: [Option<EventRecord>; N],
    start: usize,
    len: usize,
    next_seq: u64,
    dropped: u32,
}

impl<const N: usize> EventLog<N> {
    /// Create an empty event log.
    pub const fn new() -> Self {
        Self {
            entries: [None; N],
            start: 0,
            len: 0,
            next_seq: 1,
            dropped: 0,
        }
    }

    /// Append an event.
    pub fn push(
        &mut self,
        tick: u64,
        kind: EventKind,
        actor: &'static str,
        correlation: u32,
        detail: u32,
    ) {
        let record = EventRecord {
            seq: self.next_seq,
            tick,
            kind,
            actor,
            correlation,
            detail,
        };
        self.next_seq += 1;
        if self.len == N {
            self.start = (self.start + 1) % N;
            self.dropped = self.dropped.saturating_add(1);
            self.len -= 1;
        }
        let index = (self.start + self.len) % N;
        self.entries[index] = Some(record);
        self.len += 1;
    }

    /// Number of retained records.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Number of records dropped due to overflow.
    pub const fn dropped(&self) -> u32 {
        self.dropped
    }

    /// Record at a logical index, oldest first.
    pub fn get(&self, index: usize) -> Option<EventRecord> {
        if index >= self.len {
            return None;
        }
        self.entries[(self.start + index) % N]
    }

    /// Write the log as text.
    pub fn write_text(&self, out: &mut impl fmt::Write) -> fmt::Result {
        writeln!(out, "event_log|{}|dropped|{}", self.len, self.dropped)?;
        for index in 0..self.len {
            if let Some(record) = self.get(index) {
                writeln!(
                    out,
                    "{}|{}|{}|{}|{}|{}",
                    record.seq,
                    record.tick,
                    record.kind.as_str(),
                    record.actor,
                    record.correlation,
                    record.detail
                )?;
            }
        }
        Ok(())
    }
}

impl<const N: usize> Default for EventLog<N> {
    fn default() -> Self {
        Self::new()
    }
}

/// Console severity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleLevel {
    /// Debug.
    Debug,
    /// Info.
    Info,
    /// Log.
    Log,
    /// Warning.
    Warn,
    /// Error.
    Error,
    /// Assertion.
    Assert,
    /// Uncaught exception/rejection.
    Uncaught,
}

impl ConsoleLevel {
    /// Text label.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Log => "log",
            Self::Warn => "warn",
            Self::Error => "error",
            Self::Assert => "assert",
            Self::Uncaught => "uncaught",
        }
    }
}

/// One console record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConsoleRecord {
    /// Sequence.
    pub seq: u64,
    /// Tick.
    pub tick: u64,
    /// Level.
    pub level: ConsoleLevel,
    /// Source.
    pub source: &'static str,
    /// Message.
    pub message: FixedText<160>,
}

/// Fixed console ring.
pub struct ConsoleLog<const N: usize> {
    entries: [Option<ConsoleRecord>; N],
    start: usize,
    len: usize,
    next_seq: u64,
    dropped: u32,
}

impl<const N: usize> ConsoleLog<N> {
    /// Create an empty console log.
    pub const fn new() -> Self {
        Self {
            entries: [None; N],
            start: 0,
            len: 0,
            next_seq: 1,
            dropped: 0,
        }
    }

    /// Append a console record.
    pub fn push(&mut self, tick: u64, level: ConsoleLevel, source: &'static str, message: &str) {
        let mut text = FixedText::new();
        text.set(message);
        let record = ConsoleRecord {
            seq: self.next_seq,
            tick,
            level,
            source,
            message: text,
        };
        self.next_seq += 1;
        if self.len == N {
            self.start = (self.start + 1) % N;
            self.dropped = self.dropped.saturating_add(1);
            self.len -= 1;
        }
        let index = (self.start + self.len) % N;
        self.entries[index] = Some(record);
        self.len += 1;
    }

    /// Number retained.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Dropped count.
    pub const fn dropped(&self) -> u32 {
        self.dropped
    }

    /// Write as text.
    pub fn write_text(&self, out: &mut impl fmt::Write) -> fmt::Result {
        writeln!(out, "console_log|{}|dropped|{}", self.len, self.dropped)?;
        for index in 0..self.len {
            if let Some(record) = self.entries[(self.start + index) % N] {
                writeln!(
                    out,
                    "{}|{}|{}|{}|{}",
                    record.seq,
                    record.tick,
                    record.level.as_str(),
                    record.source,
                    record.message.as_str()
                )?;
            }
        }
        Ok(())
    }
}

impl<const N: usize> Default for ConsoleLog<N> {
    fn default() -> Self {
        Self::new()
    }
}

/// One network record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkRecord {
    /// Sequence.
    pub seq: u64,
    /// Request id.
    pub request_id: u32,
    /// Method.
    pub method: &'static str,
    /// URL.
    pub url: FixedText<192>,
    /// Response status.
    pub status: u16,
    /// Bytes.
    pub bytes: u32,
    /// Start tick.
    pub start_tick: u64,
    /// End tick.
    pub end_tick: u64,
    /// Error text.
    pub error: FixedText<96>,
}

/// Fixed network ring.
pub struct NetworkLog<const N: usize> {
    entries: [Option<NetworkRecord>; N],
    start: usize,
    len: usize,
    next_seq: u64,
    next_request_id: u32,
    dropped: u32,
}

impl<const N: usize> NetworkLog<N> {
    /// Create an empty network log.
    pub const fn new() -> Self {
        Self {
            entries: [None; N],
            start: 0,
            len: 0,
            next_seq: 1,
            next_request_id: 1,
            dropped: 0,
        }
    }

    /// Allocate a request id.
    pub fn begin(&mut self) -> u32 {
        let id = self.next_request_id;
        self.next_request_id = self.next_request_id.saturating_add(1);
        id
    }

    /// Append a completed request.
    #[allow(clippy::too_many_arguments)]
    pub fn push(
        &mut self,
        request_id: u32,
        method: &'static str,
        url: &str,
        status: u16,
        bytes: u32,
        start_tick: u64,
        end_tick: u64,
        error: &str,
    ) {
        let mut url_text = FixedText::new();
        url_text.set(url);
        let mut error_text = FixedText::new();
        error_text.set(error);
        let record = NetworkRecord {
            seq: self.next_seq,
            request_id,
            method,
            url: url_text,
            status,
            bytes,
            start_tick,
            end_tick,
            error: error_text,
        };
        self.next_seq += 1;
        if self.len == N {
            self.start = (self.start + 1) % N;
            self.dropped = self.dropped.saturating_add(1);
            self.len -= 1;
        }
        let index = (self.start + self.len) % N;
        self.entries[index] = Some(record);
        self.len += 1;
    }

    /// Number retained.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Dropped count.
    pub const fn dropped(&self) -> u32 {
        self.dropped
    }

    /// Write as text.
    pub fn write_text(&self, out: &mut impl fmt::Write) -> fmt::Result {
        writeln!(out, "network_log|{}|dropped|{}", self.len, self.dropped)?;
        for index in 0..self.len {
            if let Some(record) = self.entries[(self.start + index) % N] {
                writeln!(
                    out,
                    "{}|{}|{}|{}|{}|{}|{}|{}|{}",
                    record.seq,
                    record.request_id,
                    record.method,
                    record.url.as_str(),
                    record.status,
                    record.bytes,
                    record.start_tick,
                    record.end_tick,
                    record.error.as_str()
                )?;
            }
        }
        Ok(())
    }
}

impl<const N: usize> Default for NetworkLog<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::TextSink;

    #[test]
    fn event_log_wraps_and_counts_dropped() {
        let mut log = EventLog::<2>::new();
        log.push(0, EventKind::NavigationStart, "browser", 1, 0);
        log.push(1, EventKind::NavigationCommit, "browser", 1, 0);
        log.push(2, EventKind::NavigationComplete, "browser", 1, 0);
        assert_eq!(log.len(), 2);
        assert_eq!(log.dropped(), 1);
        assert_eq!(log.get(0).unwrap().tick, 1);
        assert_eq!(log.get(1).unwrap().tick, 2);
    }

    #[test]
    fn console_and_network_render() {
        let mut console = ConsoleLog::<4>::new();
        console.push(1, ConsoleLevel::Log, "page", "hello");
        let mut network = NetworkLog::<4>::new();
        let id = network.begin();
        network.push(id, "GET", "https://example.com/", 200, 12, 1, 2, "");
        let mut sink = TextSink::<1024>::new();
        console.write_text(&mut sink).unwrap();
        network.write_text(&mut sink).unwrap();
        let text = sink.as_str();
        assert!(text.contains("console_log|1|dropped|0"));
        assert!(text.contains("hello"));
        assert!(text.contains("network_log|1|dropped|0"));
        assert!(text.contains("https://example.com/"));
    }
}
