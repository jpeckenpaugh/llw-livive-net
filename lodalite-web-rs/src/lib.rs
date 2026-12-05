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

pub mod machine;
pub mod render;
pub mod scenario;
pub mod text;

pub use machine::{Event, Machine, Phase, Role, State};
pub use render::{render_machine, render_view};
pub use scenario::SCENARIO;
pub use text::TextSink;
