//! Functional Core: pure Rust. No I/O, no filesystem, no process
//! spawning, no clock, no randomness.
//!
//! The core is the part of quint-connector that Lean can prove (see
//! the design doc, Lv.4). Everything that touches the outside world
//! lives in [`crate::shell`].

pub mod itf;
pub mod json;
pub mod replay;
pub mod seed;
pub mod value;

pub use itf::{parse_trace, ItfState, ItfTrace, TraceError};
pub use replay::{
  replay_trace, Config, Divergence, Driver, MissingFrom, Position, ReplayError, ReplayOutcome, State, Step,
};
pub use value::QuintValue;
