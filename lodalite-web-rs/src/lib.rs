//! # lodalite-web
//!
//! A reduced-fidelity, inspectable `#![no_std]` state machine that replays the
//! cp.livive.net scenario and renders the same text snapshots as the Python
//! `LodaLiteWeb` harness.
//!
//! The crate deliberately does not implement HTTP, JSON, JavaScript, CSS, or a
//! layout engine. A host is expected to fetch the real data and generate
//! [`scenario`] fixtures. This crate owns only:
//!
//! * explicit phases and event transitions,
//! * the semantic text of each view,
//! * fixed-buffer rendering without allocation.
//!
//! Every transition is a pure state update. The current user, job, detail, and
//! phase are readable from [`Machine::state`].

#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod contract;
pub mod engine;
pub mod gc;
pub mod heap;
pub mod machine;
pub mod policy;
pub mod render;
pub mod scenario;
pub mod screen;
pub mod storage;
pub mod telemetry;
pub mod text;
pub mod time;

pub use contract::{
    contract_fingerprint, write_help, write_manifest, write_manual, write_provenance, Action,
    ActionSpec, ArgKind, ArgSpec, ControlKind, Domain, MachineContract, OutputSpec, Provenance,
    RateSpec, ScreenSpec, StateSpec, StyleKind, ACTIONS, CONTRACT, OUTPUTS, RATES, STATES,
};
pub use engine::{Engine, EngineEvent, EngineState};
pub use gc::{GcPhase, GcState};
pub use heap::{Heap, HeapRegion, RegionState};
pub use machine::{Event, Machine, Phase, Role, State};
pub use policy::{
    ClockRef, ConsistencyMode, Deadline, ExecutionMode, ExecutionPolicy, MinIntervalPacer,
    OnExceeded, PacingMode, PropagationWindow, RateLimitAlgorithm, RateLimitPolicy, TimingPolicy,
    TokenBucket, WaitPolicy,
};
pub use render::{render_machine, render_view};
pub use scenario::SCENARIO;
pub use screen::{
    Screen, MAX_SCREEN_COLS, MAX_SCREEN_ROWS, MIN_SCREEN_COLS, MIN_SCREEN_ROWS, SCREEN_COLS,
    SCREEN_ROWS,
};
pub use storage::{Storage, StorageKind, StorageRecord};
pub use telemetry::{
    write_metadata, ConsoleLevel, ConsoleLog, ConsoleRecord, EventKind, EventLog, EventRecord,
    Metadata, NetworkLog, NetworkRecord,
};
pub use text::TextSink;
pub use time::{Clock, Timebase};
