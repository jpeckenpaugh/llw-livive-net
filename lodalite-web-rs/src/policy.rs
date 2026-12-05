//! Deterministic pacing, timeout, rate-limit, and consistency primitives.

/// Execution pacing mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionMode {
    /// Advance logical time as fast as possible.
    AsFastAsPossible,
    /// Advance logical time without sleeping.
    LogicalPaced,
    /// Sleep to match wall time.
    WallPaced,
    /// Replay a recorded trace.
    Replay,
}

impl ExecutionMode {
    /// Manifest spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AsFastAsPossible => "as_fast_as_possible",
            Self::LogicalPaced => "logical_paced",
            Self::WallPaced => "wall_paced",
            Self::Replay => "replay",
        }
    }
}

/// Clock reference used by a policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockRef {
    /// Logical ticks.
    Logical,
    /// Real wall clock.
    Wall,
    /// Host-supplied clock.
    External,
}

impl ClockRef {
    /// Manifest spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Logical => "logical",
            Self::Wall => "wall",
            Self::External => "external",
        }
    }
}

/// Client-side request pacing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PacingMode {
    /// No pacing.
    None,
    /// Minimum interval between request sends.
    MinInterval,
    /// Token-bucket-shaped sending.
    TokenBucket,
}

impl PacingMode {
    /// Manifest spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::MinInterval => "min_interval",
            Self::TokenBucket => "token_bucket",
        }
    }
}

/// Server-side rate-limit algorithm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RateLimitAlgorithm {
    /// Fixed window counter.
    FixedWindow,
    /// Sliding window counter.
    SlidingWindow,
    /// Token bucket.
    TokenBucket,
    /// Leaky bucket.
    LeakyBucket,
}

impl RateLimitAlgorithm {
    /// Manifest spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FixedWindow => "fixed_window",
            Self::SlidingWindow => "sliding_window",
            Self::TokenBucket => "token_bucket",
            Self::LeakyBucket => "leaky_bucket",
        }
    }
}

/// What to do when a rate limit is exceeded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnExceeded {
    /// Queue until capacity is available.
    Queue,
    /// Reject and return a retry tick.
    Reject,
    /// Drop silently.
    Drop,
    /// Block the caller.
    Block,
}

impl OnExceeded {
    /// Manifest spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Queue => "queue",
            Self::Reject => "reject",
            Self::Drop => "drop",
            Self::Block => "block",
        }
    }
}

/// Consistency model for downstream visibility.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsistencyMode {
    /// Immediate visibility.
    Strong,
    /// Caller sees its own writes.
    ReadYourWrites,
    /// Reads never move backwards.
    MonotonicReads,
    /// Bounded staleness window.
    BoundedStaleness,
    /// Eventual visibility.
    Eventual,
}

impl ConsistencyMode {
    /// Manifest spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Strong => "strong",
            Self::ReadYourWrites => "read_your_writes",
            Self::MonotonicReads => "monotonic_reads",
            Self::BoundedStaleness => "bounded_staleness",
            Self::Eventual => "eventual",
        }
    }
}

/// Whether a caller waits for a reply or lets other work proceed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitPolicy {
    /// Wait for the request reply.
    AwaitReply,
    /// Wait for downstream visibility.
    AwaitVisible,
    /// Do not wait; handle a late reply if it arrives.
    FireAndForget,
    /// Allow only reply/timeout/service events while waiting.
    Quiescent,
}

impl WaitPolicy {
    /// Manifest spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AwaitReply => "await_reply",
            Self::AwaitVisible => "await_visible",
            Self::FireAndForget => "fire_and_forget",
            Self::Quiescent => "quiescent",
        }
    }
}

/// Declarative rate limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateLimitPolicy {
    /// Algorithm.
    pub algorithm: RateLimitAlgorithm,
    /// Requests allowed per window.
    pub limit: u64,
    /// Window in milliseconds.
    pub window_ms: u64,
    /// Maximum burst.
    pub burst: u64,
    /// Scope key, e.g. `client`, `global`, `route`.
    pub scope: &'static str,
    /// Clock reference.
    pub clock: ClockRef,
    /// Action on exceed.
    pub on_exceeded: OnExceeded,
    /// Whether retries consume quota.
    pub retry_counts: bool,
}

/// Declarative timeout and propagation windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimingPolicy {
    /// Reply timeout in milliseconds.
    pub reply_timeout_ms: u64,
    /// Downstream propagation window in milliseconds.
    pub propagation_ms: u64,
    /// Whether queue wait counts against the request timeout.
    pub queued_counts: bool,
    /// Same-tick policy for reply versus timeout.
    pub reply_before_timeout: bool,
}

/// The complete execution policy announced by the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExecutionPolicy {
    /// Execution mode.
    pub mode: ExecutionMode,
    /// Client pacing mode.
    pub pacing: PacingMode,
    /// Minimum request interval in milliseconds.
    pub min_interval_ms: u64,
    /// Clock reference.
    pub clock: ClockRef,
    /// Rate limit.
    pub rate_limit: RateLimitPolicy,
    /// Timeout and propagation windows.
    pub timing: TimingPolicy,
    /// Consistency mode.
    pub consistency: ConsistencyMode,
    /// Reply wait policy.
    pub wait: WaitPolicy,
}

impl ExecutionPolicy {
    /// Event ordering key.
    pub const fn event_order(self) -> &'static str {
        "tick,phase,sequence"
    }
}

/// Fixed-point token bucket using logical ticks.
///
/// Tokens are scaled by 1,000,000 internally so fractional refill rates remain
/// deterministic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenBucket {
    capacity: u64,
    tokens: u64,
    refill_num: u64,
    refill_den: u64,
    remainder: u64,
    last_tick: u64,
}

const SCALE: u64 = 1_000_000;

impl TokenBucket {
    /// Create a token bucket.
    ///
    /// `limit` tokens refill over `window_ticks`; `burst` is the bucket size.
    pub const fn new(limit: u64, window_ticks: u64, burst: u64) -> Self {
        let window = if window_ticks == 0 { 1 } else { window_ticks };
        let capacity = burst.saturating_mul(SCALE);
        Self {
            capacity,
            tokens: capacity,
            refill_num: limit.saturating_mul(SCALE),
            refill_den: window,
            remainder: 0,
            last_tick: 0,
        }
    }

    /// Refill to the given logical tick.
    pub fn refill_to(&mut self, now: u64) {
        if now <= self.last_tick {
            return;
        }
        let elapsed = now - self.last_tick;
        let numerator = (elapsed as u128) * (self.refill_num as u128) + self.remainder as u128;
        let added = (numerator / self.refill_den as u128) as u64;
        self.remainder = (numerator % self.refill_den as u128) as u64;
        self.tokens = self.tokens.saturating_add(added).min(self.capacity);
        self.last_tick = now;
    }

    /// Try to consume `cost` tokens.
    pub fn try_acquire(&mut self, now: u64, cost: u64) -> bool {
        self.refill_to(now);
        let need = cost.saturating_mul(SCALE);
        if self.tokens >= need {
            self.tokens -= need;
            true
        } else {
            false
        }
    }

    /// Current scaled token count.
    pub const fn tokens_scaled(&self) -> u64 {
        self.tokens
    }

    /// Bucket capacity in scaled tokens.
    pub const fn capacity_scaled(&self) -> u64 {
        self.capacity
    }
}

/// Enforces a minimum interval between sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MinIntervalPacer {
    interval_ticks: u64,
    next_tick: u64,
}

impl MinIntervalPacer {
    /// Create a pacer.
    pub const fn new(interval_ticks: u64) -> Self {
        Self {
            interval_ticks,
            next_tick: 0,
        }
    }

    /// Whether a send is allowed at `now`.
    pub const fn ready(&self, now: u64) -> bool {
        now >= self.next_tick
    }

    /// Record a send and return the next allowed tick.
    pub fn record_send(&mut self, now: u64) -> u64 {
        self.next_tick = now.saturating_add(self.interval_ticks);
        self.next_tick
    }
}

/// A scheduled deadline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deadline {
    /// Absolute logical tick.
    pub at_tick: u64,
}

impl Deadline {
    /// Create a deadline.
    pub const fn at(at_tick: u64) -> Self {
        Self { at_tick }
    }

    /// Whether the deadline has passed.
    pub const fn expired(&self, now: u64) -> bool {
        now >= self.at_tick
    }
}

/// Downstream visibility window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PropagationWindow {
    /// Window length in ticks.
    pub window_ticks: u64,
}

impl PropagationWindow {
    /// Visibility tick for a commit.
    pub const fn visible_at(&self, commit_tick: u64) -> u64 {
        commit_tick.saturating_add(self.window_ticks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_bucket_allows_burst_then_refills() {
        let mut bucket = TokenBucket::new(5, 1000, 5);
        for _ in 0..5 {
            assert!(bucket.try_acquire(0, 1));
        }
        assert!(!bucket.try_acquire(0, 1));
        bucket.refill_to(200);
        assert!(bucket.try_acquire(200, 1));
    }

    #[test]
    fn min_interval_pacer_blocks_until_ready() {
        let mut pacer = MinIntervalPacer::new(100);
        assert!(pacer.ready(0));
        assert_eq!(pacer.record_send(0), 100);
        assert!(!pacer.ready(99));
        assert!(pacer.ready(100));
    }

    #[test]
    fn propagation_window_is_deterministic() {
        let window = PropagationWindow { window_ticks: 500 };
        assert_eq!(window.visible_at(100), 600);
        assert_eq!(window.visible_at(0), 500);
    }
}
