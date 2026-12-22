//! Imperative Shell: thin. Quint CLI invocation, file reading, and
//! communication with drivers in other processes. The shell does
//! no replay decisions itself; those live in [`crate::domain`].

pub mod new_traces;
mod process_tree;
pub mod quint;
pub mod sidecar;
mod trace_directory;
pub mod trace_file;

pub use new_traces::{new_traces, seed_of_new_run};
pub use process_tree::kill_processes_on_signal;
pub use quint::{
  check_quint_version, generate_traces, quint_version, GenerateTracesArgs, ShellError, PINNED_QUINT_VERSION,
};
pub use trace_file::{find_trace_files, read_trace_file, read_traces, ReadTracesError};
