//! Finding and reading ITF trace files (Imperative Shell, thin).
//!
//! Reading the file is the shell's job. Parsing it is the pure
//! core's job ([`crate::domain::itf::parse_trace`]).

use super::quint::ShellError;
use crate::domain::itf::{parse_trace, ItfTrace};
use crate::domain::replay::ReplayError;
use std::cmp::Ordering;
use std::fmt;
use std::path::{Path, PathBuf};

const TRACE_SUFFIX: &str = ".itf.json";

/// Read a committed `.itf.json` file and parse it. Quint is never
/// invoked by this function.
///
/// # Errors
///
/// Returns a [`ShellError`] when the file cannot be read or parsed.
pub fn read_trace_file(path: &Path) -> Result<ItfTrace, ShellError> {
  parse_trace(&read(path)?).map_err(|e| cannot_parse(path, e))
}

/// Why a list of trace files cannot be replayed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadTracesError {
  /// A file is missing or is not a trace, so there is nothing to replay.
  File(ShellError),
  /// A state of a trace cannot be read. This is a failed replay.
  State(ReplayError),
}

impl fmt::Display for ReadTracesError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      | ReadTracesError::File(e) => write!(f, "{e}"),
      | ReadTracesError::State(e) => write!(f, "{e}"),
    }
  }
}

impl std::error::Error for ReadTracesError {}

/// Read the traces of one run. The position in `files` is the
/// `trace_index`.
///
/// # Errors
///
/// Returns [`ReadTracesError::File`] when a file cannot be read or is not a
/// trace, and [`ReadTracesError::State`] when a state cannot be read.
pub fn read_traces(files: &[PathBuf]) -> Result<Vec<ItfTrace>, ReadTracesError> {
  let read_one = |(trace_index, path): (usize, &PathBuf)| {
    parse_trace(&read(path).map_err(ReadTracesError::File)?).map_err(|e| {
      match ReplayError::from_trace_error(trace_index, e) {
        | Ok(failure) => ReadTracesError::State(failure),
        | Err(e) => ReadTracesError::File(cannot_parse(path, e)),
      }
    })
  };
  files.iter().enumerate().map(read_one).collect()
}

/// The trace files that `paths` name, in replay order. A directory stands
/// for the `.itf.json` files directly in it, and must have at least one.
///
/// # Errors
///
/// Returns a [`ShellError`] when a directory cannot be read or has no trace
/// file.
pub fn find_trace_files(paths: &[PathBuf]) -> Result<Vec<PathBuf>, ShellError> {
  let mut files = Vec::new();
  for path in paths {
    if path.is_dir() {
      files.extend(trace_files_in(path)?);
    } else {
      files.push(path.clone());
    }
  }
  Ok(files)
}

fn trace_files_in(directory: &Path) -> Result<Vec<PathBuf>, ShellError> {
  let cannot_read = |e| ShellError(format!("cannot read the directory {}: {e}", directory.display()));
  let mut files = Vec::new();
  for entry in std::fs::read_dir(directory).map_err(cannot_read)? {
    let entry = entry.map_err(cannot_read)?;
    if entry.file_name().to_string_lossy().ends_with(TRACE_SUFFIX) && !entry.path().is_dir() {
      files.push(entry.path());
    }
  }
  if files.is_empty() {
    return Err(ShellError(format!("the directory {} has no {TRACE_SUFFIX} file", directory.display())));
  }
  files.sort_by(|a, b| natural_order(a, b));
  Ok(files)
}

/// Order paths by name, but digits by their number, so that `trace_2` comes
/// before `trace_10`. Quint numbers its trace files without padding.
pub(super) fn natural_order(a: &Path, b: &Path) -> Ordering {
  let (a, b) = (a.to_string_lossy(), b.to_string_lossy());
  natural_key(&a).cmp(&natural_key(&b)).then_with(|| a.cmp(&b))
}

/// Text before a number, then the number as its length and its digits.
fn natural_key(name: &str) -> Vec<(&str, usize, &str)> {
  let mut key = Vec::new();
  let mut rest = name;
  while !rest.is_empty() {
    let (text, tail) = rest.split_at(rest.find(|c: char| c.is_ascii_digit()).unwrap_or(rest.len()));
    let (digits, tail) = tail.split_at(tail.find(|c: char| !c.is_ascii_digit()).unwrap_or(tail.len()));
    let number = digits.trim_start_matches('0');
    key.push((text, number.len(), number));
    rest = tail;
  }
  key
}

fn read(path: &Path) -> Result<String, ShellError> {
  std::fs::read_to_string(path).map_err(|e| ShellError(format!("cannot read trace file {}: {e}", path.display())))
}

fn cannot_parse(path: &Path, e: impl fmt::Display) -> ShellError {
  ShellError(format!("cannot parse trace file {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn numbers_in_names_sort_as_numbers() {
    let sorted = ["a.itf.json", "t_0.itf.json", "t_2.itf.json", "t_02x.itf.json", "t_10.itf.json", "t_10_1.itf.json"];
    let mut paths: Vec<PathBuf> = sorted.iter().rev().map(PathBuf::from).collect();
    paths.sort_by(|a, b| natural_order(a, b));
    assert_eq!(paths, sorted.map(PathBuf::from));
  }
}
