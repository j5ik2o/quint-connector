//! Reading committed ITF trace files (Imperative Shell, thin).
//!
//! Reading the file is the shell's job. Parsing it is the pure
//! core's job ([`crate::domain::itf::parse_trace`]).

use super::quint::ShellError;
use crate::domain::itf::{parse_trace, ItfTrace};
use std::path::Path;

/// Read a committed `.itf.json` file and parse it. Quint is never
/// invoked by this function.
pub fn read_trace_file(path: &Path) -> Result<ItfTrace, ShellError> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| ShellError(format!("cannot read trace file {}: {e}", path.display())))?;
    parse_trace(&text)
        .map_err(|e| ShellError(format!("cannot parse trace file {}: {e}", path.display())))
}
