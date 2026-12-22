//! Quint CLI invocation (Imperative Shell, thin).
//!
//! The shell shells out to the Quint CLI; it never embeds Quint.
//! The pinned Quint version is checked before generation so a replay
//! can never silently run under another Quint.

use super::{process_tree::output, trace_file::natural_order};
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The pinned Quint version (see `QUINT_VERSION` at the repository
/// root). Generation refuses to run under any other version.
pub const PINNED_QUINT_VERSION: &str = "0.35.0";

/// A shell error: something outside the pure core failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellError(pub String);

impl fmt::Display for ShellError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}", self.0)
  }
}

impl std::error::Error for ShellError {}

/// The files that Quint writes. It replaces `{seq}` with a number.
const TRACE_PATTERN: &str = "trace_{seq}.itf.json";

fn err<T>(msg: impl Into<String>) -> Result<T, ShellError> {
  Err(ShellError(msg.into()))
}

/// Run `quint --version` and return the version string.
///
/// # Errors
///
/// Returns a [`ShellError`] when Quint cannot be run, fails, or prints
/// nothing.
pub fn quint_version(quint_bin: &str) -> Result<String, ShellError> {
  let mut command = Command::new(quint_bin);
  command.arg("--version");
  let output = output(command).map_err(|e| ShellError(format!("cannot run {quint_bin} --version: {e}")))?;
  if !output.status.success() {
    return err(format!(
      "{quint_bin} --version failed with status {}: {}",
      output.status,
      String::from_utf8_lossy(&output.stderr)
    ));
  }
  let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
  if version.is_empty() {
    return err(format!("{quint_bin} --version printed nothing"));
  }
  Ok(version)
}

/// Check that the Quint on `PATH` is exactly the pinned version.
///
/// # Errors
///
/// Returns a [`ShellError`] when the version cannot be read or is not the
/// pinned one.
pub fn check_quint_version(quint_bin: &str) -> Result<String, ShellError> {
  let version = quint_version(quint_bin)?;
  if version != PINNED_QUINT_VERSION {
    return err(format!(
            "Quint version mismatch: pinned version is {PINNED_QUINT_VERSION}, but {quint_bin} reports {version}. Refusing to generate traces under another Quint."
        ));
  }
  Ok(version)
}

fn absolute(path: &Path) -> Result<PathBuf, ShellError> {
  std::path::absolute(path).map_err(|e| ShellError(format!("cannot find {}: {e}", path.display())))
}

/// The value of `PATH` for a process that runs in another directory.
fn absolute_entries(path: &OsStr) -> Result<OsString, ShellError> {
  let entries: Vec<PathBuf> = std::env::split_paths(path)
    // An empty entry is the current directory on Unix, and nothing on Windows.
    .filter(|entry| cfg!(unix) || !entry.as_os_str().is_empty())
    .map(|entry| absolute(&Path::new(".").join(entry)))
    .collect::<Result<_, _>>()?;
  std::env::join_paths(entries).map_err(|e| ShellError(format!("cannot make the entries of PATH absolute: {e}")))
}

/// Parameters for [`generate_traces`], grouped in one struct so the
/// call stays readable (eight separate arguments trip
/// `clippy::too_many_arguments`).
#[derive(Clone, Debug)]
pub struct GenerateTracesArgs<'a> {
  /// The Quint executable: a name on `PATH` or a path.
  pub quint_bin: &'a str,
  /// The Quint specification file.
  pub spec_path: &'a Path,
  /// The module to run (`--main`).
  pub main_module: &'a str,
  /// The seed, as a hex string (`--seed`).
  pub seed: &'a str,
  /// How many runs Quint tries (`--max-samples`).
  pub max_samples: u32,
  /// The maximum number of steps in one run (`--max-steps`).
  pub max_steps: u32,
  /// How many traces Quint must write (`--n-traces`).
  pub n_traces: u32,
}

/// Generate ITF traces with `quint run --mbt` into `out_dir`, which is
/// created if it does not exist. Returns the generated trace files, in order.
///
/// Quint writes files named
/// `trace_{seq}.itf.json` when `--out-itf` ends in `{seq}`; this
/// function passes exactly that pattern and collects the files it
/// finds afterwards, sorted by `{seq}`.
///
/// # Errors
///
/// Returns a [`ShellError`] when the Quint version is not the pinned one,
/// when the directory cannot be created or read, when Quint fails, or when
/// the number of traces is not `n_traces`.
pub fn generate_traces(args: &GenerateTracesArgs<'_>, out_dir: &Path) -> Result<Vec<PathBuf>, ShellError> {
  let quint_bin = args.quint_bin;
  let spec_path = args.spec_path;
  let main_module = args.main_module;
  let seed = args.seed;
  let max_samples = args.max_samples;
  let max_steps = args.max_steps;
  let n_traces = args.n_traces;
  check_quint_version(quint_bin)?;
  std::fs::create_dir_all(out_dir).map_err(|e| ShellError(format!("cannot create {}: {e}", out_dir.display())))?;
  let mut command = Command::new(quint_bin);
  let mut spec_path = spec_path.to_path_buf();
  let mut out_pattern = out_dir.join(TRACE_PATTERN);
  // Quint replaces every `{seq}` in the pattern, also one in the name of a
  // directory. The pattern must then not name the directory.
  if out_dir.to_string_lossy().contains("{seq}") {
    // A name without a directory is looked up on `PATH`.
    if Path::new(quint_bin).components().count() > 1 {
      command = Command::new(absolute(Path::new(quint_bin))?);
    }
    if let Some(path) = std::env::var_os("PATH") {
      command.env("PATH", absolute_entries(&path)?);
    }
    command.current_dir(out_dir);
    spec_path = absolute(&spec_path)?;
    out_pattern = PathBuf::from(TRACE_PATTERN);
  }
  command
    .arg("run")
    .arg("--mbt")
    // The TypeScript backend is Quint's reference simulator and needs no
    // download. The Rust backend fetches its evaluator binary from GitHub
    // releases without authentication, so it fails on rate-limited networks.
    .arg("--backend")
    .arg("typescript")
    .arg("--seed")
    .arg(seed)
    .arg("--max-samples")
    .arg(max_samples.to_string())
    .arg("--max-steps")
    .arg(max_steps.to_string())
    .arg("--n-traces")
    .arg(n_traces.to_string())
    .arg("--main")
    .arg(main_module)
    .arg(spec_path)
    .arg("--out-itf")
    .arg(&out_pattern);
  let output = output(command).map_err(|e| ShellError(format!("cannot run {quint_bin}: {e}")))?;
  if !output.status.success() {
    return err(format!(
      "quint run --mbt failed with status {}: {}",
      output.status,
      String::from_utf8_lossy(&output.stderr)
    ));
  }
  let mut traces = Vec::new();
  let entries =
    std::fs::read_dir(out_dir).map_err(|e| ShellError(format!("cannot read {}: {e}", out_dir.display())))?;
  for entry in entries {
    let entry = entry.map_err(|e| ShellError(format!("cannot read trace dir: {e}")))?;
    let name = entry.file_name().to_string_lossy().into_owned();
    if name.starts_with("trace_") && name.ends_with(".itf.json") {
      traces.push(entry.path());
    }
  }
  traces.sort_by(|a, b| natural_order(a, b));
  if traces.is_empty() {
    return err(
      "quint run --mbt succeeded but produced no trace files; the spec may be unsatisfiable or the main module wrong",
    );
  }
  if traces.len() as u32 != n_traces {
    return err(format!("quint run --mbt produced {} trace files, expected {n_traces}", traces.len()));
  }
  Ok(traces)
}
