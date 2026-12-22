//! quint-connector-core: a multilingual MBT replay core.
//!
//! Quint is the behaviour master. The core replays ITF traces
//! generated from a Quint specification against an implementation,
//! one step at a time, comparing observable state after every step.
//!
//! The core splits into two parts (see the design doc):
//! - [`domain`]: the Functional Core. Pure Rust: no I/O, no
//!   filesystem, no process spawning, no clock, no randomness.
//!   This is the part Lean can prove.
//! - [`shell`]: the Imperative Shell. Thin: Quint CLI invocation,
//!   file reading, and (in Phase 2) adapter communication.
//!
//! This crate is NOT official quint-connect. Official quint-connect
//! is Rust-only; quint-connector is the multilingual core, with one
//! Rust core and thin per-language adapters. Java/C# adapters are
//! NOT in this phase (Phase 0/1).

#![deny(
  missing_docs,
  clippy::missing_safety_doc,
  clippy::missing_errors_doc,
  clippy::missing_panics_doc,
  clippy::doc_markdown,
  clippy::empty_docs,
  clippy::doc_lazy_continuation,
  clippy::suspicious_doc_comments,
  clippy::needless_doctest_main
)]
#![cfg_attr(not(test), deny(clippy::redundant_clone, clippy::unwrap_used))]
#![cfg_attr(not(test), deny(clippy::expect_used))]

pub mod domain;
pub mod shell;

pub use domain::{
  parse_trace, replay_trace, Config, Divergence, Driver, ItfState, ItfTrace, MissingFrom, QuintValue, ReplayError,
  ReplayOutcome, State, Step,
};
pub use shell::{ShellError, PINNED_QUINT_VERSION};
