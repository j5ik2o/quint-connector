//! Imperative Shell: thin. Quint CLI invocation, file reading, and
//! (in Phase 2) communication with language adapters. The shell does
//! no replay decisions itself; those live in [`crate::domain`].

pub mod quint;
pub mod trace_file;

pub use quint::{
    check_quint_version, generate_traces, quint_version, GenerateTracesArgs, ShellError,
    PINNED_QUINT_VERSION,
};
pub use trace_file::read_trace_file;
