//! Observable V8-shaped engine lifecycle model.

use core::fmt;

/// Engine lifecycle state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineState {
    /// No work.
    Idle,
    /// Parsing source.
    Parsing,
    /// Compiling bytecode.
    Compiling,
    /// Executing.
    Executing,
    /// Suspended.
    Suspended,
    /// Optimizing.
    Optimizing,
    /// Deoptimizing.
    Deoptimizing,
    /// Collecting.
    Collecting,
    /// Error.
    Error,
    /// Terminated.
    Terminated,
}

impl EngineState {
    /// Text label.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Parsing => "parsing",
            Self::Compiling => "compiling",
            Self::Executing => "executing",
            Self::Suspended => "suspended",
            Self::Optimizing => "optimizing",
            Self::Deoptimizing => "deoptimizing",
            Self::Collecting => "collecting",
            Self::Error => "error",
            Self::Terminated => "terminated",
        }
    }
}

/// Engine lifecycle event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineEvent {
    /// Compile a script.
    CompileScript,
    /// Run a script.
    RunScript,
    /// Call a function.
    CallFunction,
    /// Enqueue a task.
    EnqueueTask,
    /// Drain microtasks.
    DrainMicrotasks,
    /// Optimize.
    Optimize,
    /// Deoptimize.
    Deopt,
    /// Request GC.
    RequestGc,
    /// Raise an exception.
    Exception,
    /// Finish the current script and return to idle.
    Complete,
    /// Terminate.
    Terminate,
}

/// Observable engine state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Engine {
    /// Current state.
    pub state: EngineState,
    /// Script id.
    pub script_id: u32,
    /// Compile tier.
    pub compile_tier: &'static str,
    /// Bytecode size.
    pub bytecode_size: u32,
    /// Frame depth.
    pub frame_depth: u32,
    /// Pending tasks.
    pub pending_tasks: u32,
    /// Pending microtasks.
    pub pending_microtasks: u32,
    /// Exception flag.
    pub exception: bool,
}

impl Engine {
    /// Create an idle engine.
    pub const fn new() -> Self {
        Self {
            state: EngineState::Idle,
            script_id: 0,
            compile_tier: "none",
            bytecode_size: 0,
            frame_depth: 0,
            pending_tasks: 0,
            pending_microtasks: 0,
            exception: false,
        }
    }

    /// Apply one event.
    pub fn apply(&mut self, event: EngineEvent) -> EngineState {
        match event {
            EngineEvent::CompileScript => {
                self.script_id = self.script_id.saturating_add(1);
                self.state = EngineState::Parsing;
                self.compile_tier = "parser";
                self.exception = false;
            }
            EngineEvent::RunScript => {
                self.state = EngineState::Compiling;
                self.compile_tier = "bytecode";
            }
            EngineEvent::CallFunction => {
                self.state = EngineState::Executing;
                self.frame_depth = self.frame_depth.saturating_add(1);
                self.compile_tier = "ignition";
            }
            EngineEvent::EnqueueTask => {
                self.pending_tasks = self.pending_tasks.saturating_add(1);
            }
            EngineEvent::DrainMicrotasks => {
                self.pending_microtasks = 0;
            }
            EngineEvent::Optimize => {
                self.state = EngineState::Optimizing;
                self.compile_tier = "optimizing";
            }
            EngineEvent::Deopt => {
                self.state = EngineState::Deoptimizing;
                self.compile_tier = "ignition";
            }
            EngineEvent::RequestGc => {
                self.state = EngineState::Collecting;
            }
            EngineEvent::Exception => {
                self.state = EngineState::Error;
                self.exception = true;
            }
            EngineEvent::Complete => {
                self.state = EngineState::Idle;
                self.frame_depth = 0;
                self.pending_tasks = 0;
            }
            EngineEvent::Terminate => {
                self.state = EngineState::Terminated;
            }
        }
        self.state
    }

    /// Write as text.
    pub fn write_text(&self, out: &mut impl fmt::Write) -> fmt::Result {
        writeln!(
            out,
            "engine|{}|script|{}|tier|{}|bytecode|{}|frames|{}|tasks|{}|microtasks|{}|exception|{}",
            self.state.as_str(),
            self.script_id,
            self.compile_tier,
            self.bytecode_size,
            self.frame_depth,
            self.pending_tasks,
            self.pending_microtasks,
            self.exception
        )
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::TextSink;

    #[test]
    fn engine_lifecycle_transitions() {
        let mut engine = Engine::new();
        assert_eq!(
            engine.apply(EngineEvent::CompileScript),
            EngineState::Parsing
        );
        assert_eq!(engine.apply(EngineEvent::RunScript), EngineState::Compiling);
        assert_eq!(
            engine.apply(EngineEvent::CallFunction),
            EngineState::Executing
        );
        assert_eq!(engine.frame_depth, 1);
        assert_eq!(engine.apply(EngineEvent::Optimize), EngineState::Optimizing);
        assert_eq!(engine.apply(EngineEvent::Deopt), EngineState::Deoptimizing);
        assert_eq!(
            engine.apply(EngineEvent::RequestGc),
            EngineState::Collecting
        );
        assert_eq!(engine.apply(EngineEvent::Exception), EngineState::Error);
        assert_eq!(engine.apply(EngineEvent::Complete), EngineState::Idle);
        assert_eq!(engine.frame_depth, 0);
    }

    #[test]
    fn engine_renders() {
        let mut engine = Engine::new();
        engine.apply(EngineEvent::RunScript);
        let mut sink = TextSink::<256>::new();
        engine.write_text(&mut sink).unwrap();
        assert!(sink.as_str().contains("engine|compiling"));
    }
}
