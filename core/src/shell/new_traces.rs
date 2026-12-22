//! The traces of one `run` (`spec/replay-protocol.md` §6.1): choose the
//! seed, let Quint write the traces, and read them (Imperative Shell, thin).

use super::{
  quint::{generate_traces, GenerateTracesArgs, ShellError},
  trace_file::{read_traces, ReadTracesError},
};
use crate::domain::{
  itf::ItfTrace,
  seed::{resolve_seed, seed_suffix},
};
use std::{
  path::{Path, PathBuf},
  sync::atomic::{AtomicUsize, Ordering},
  time::{SystemTime, UNIX_EPOCH},
};

/// The seed of a new run: `explicit`, then the environment variable
/// `QUINT_SEED`, then one from the clock.
///
/// # Errors
///
/// Returns a message when the seed with the highest priority is invalid.
pub fn seed_of_new_run(explicit: Option<&str>) -> Result<String, String> {
  let generated = format!("0x{:x}", nanos_since_epoch());
  resolve_seed(explicit, std::env::var("QUINT_SEED").ok().as_deref(), &generated)
}

/// Generate traces with Quint and read them. The files are removed, because
/// the seed reproduces them.
///
/// # Errors
///
/// Returns [`ReadTracesError::File`], which names the seed, when Quint does
/// not generate the traces or a file is not a trace. Returns
/// [`ReadTracesError::State`] when a state cannot be read.
pub fn new_traces(args: &GenerateTracesArgs<'_>) -> Result<Vec<ItfTrace>, ReadTracesError> {
  let out_dir = unique_directory();
  let traces = generate_traces(args, &out_dir).map_err(ReadTracesError::File).and_then(|files| read_traces(&files));
  remove(&out_dir);
  traces.map_err(|e| match e {
    | ReadTracesError::File(e) => ReadTracesError::File(ShellError(format!("{e}{}", seed_suffix(Some(args.seed))))),
    | state => state,
  })
}

/// Tests replay in parallel threads, which can see the same time.
fn unique_directory() -> PathBuf {
  static COUNT: AtomicUsize = AtomicUsize::new(0);
  let count = COUNT.fetch_add(1, Ordering::Relaxed);
  std::env::temp_dir().join(format!("quint-connector-{}-{:x}-{count}", std::process::id(), nanos_since_epoch()))
}

fn nanos_since_epoch() -> u128 {
  SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
}

fn remove(out_dir: &Path) {
  if out_dir.exists() {
    if let Err(e) = std::fs::remove_dir_all(out_dir) {
      eprintln!("quint-connector: cannot remove {}: {e}", out_dir.display());
    }
  }
}
