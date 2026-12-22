use serde_json::{json, Value as Json};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// How long to wait for something that must happen. Reaching it is a
/// failure, so it can be long.
const PATIENCE: Duration = Duration::from_secs(60);

pub fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
  let start = Instant::now();
  while !condition() {
    assert!(start.elapsed() < PATIENCE, "gave up waiting until {what}");
    std::thread::sleep(Duration::from_millis(5));
  }
}

pub fn repository() -> PathBuf {
  Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// An example of this package. Cargo builds the examples with the tests, and
/// puts them next to the program.
pub fn example(name: &str) -> PathBuf {
  let program = Path::new(env!("CARGO_BIN_EXE_quint-connector"));
  let example = program.with_file_name("examples").join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
  assert!(example.exists(), "{} is missing; run cargo build --examples", example.display());
  example
}

pub fn quoted(path: &Path) -> String {
  format!("\"{}\"", path.display())
}

/// Creates a batch file that runs the stand-in for Quint.
pub fn install_batch_file(directory: &Path, name: &str) {
  fs::create_dir_all(directory).unwrap();
  fs::write(directory.join(name), format!("@{} %*\r\n", quoted(&example("fake_quint")))).unwrap();
}

/// A directory of one test, deleted at its end. The core uses `tmp` in it for
/// temporary files.
pub struct Scratch(PathBuf);

impl Scratch {
  pub fn new() -> Self {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let name = format!("cli-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::create_dir_all(dir.join("tmp")).unwrap();
    Scratch(dir)
  }

  pub fn path(&self) -> &Path {
    &self.0
  }

  pub fn write(&self, name: &str, text: &str) -> PathBuf {
    let path = self.0.join(name);
    fs::write(&path, text).unwrap();
    path
  }

  /// The requests that `faulty_driver` read.
  pub fn requests(&self) -> Vec<String> {
    let log = fs::read_to_string(self.0.join("requests")).unwrap_or_default();
    log.lines().map(str::to_string).collect()
  }

  /// How many times `faulty_driver` started.
  pub fn starts(&self) -> usize {
    fs::read_to_string(self.0.join("starts")).unwrap_or_default().lines().count()
  }

  /// The number of temporary files and directories of the core.
  pub fn temporary_files(&self) -> usize {
    fs::read_dir(self.0.join("tmp")).unwrap().count()
  }

  /// Whether the process that locks `name` runs now.
  pub fn is_alive(&self, name: &str) -> bool {
    File::open(self.0.join(name)).is_ok_and(|file| file.try_lock().is_err())
  }

  /// Check that exactly the processes in `expected` ran, and that they do not
  /// run any more.
  pub fn assert_no_process_left(&self, expected: &[&str]) {
    let mut started: Vec<String> = fs::read_dir(&self.0)
      .unwrap()
      .map(|entry| entry.unwrap().file_name().into_string().unwrap())
      .filter(|name| name.starts_with("alive-"))
      .collect();
    started.sort();
    assert_eq!(started, expected);
    for name in started {
      wait_until(&format!("{name} has ended"), || !self.is_alive(&name));
    }
  }
}

impl Drop for Scratch {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}

pub struct Output {
  pub code: Option<i32>,
  pub stdout: String,
  pub stderr: String,
}

impl Output {
  /// The report, which must be the only output on stdout.
  pub fn report(&self) -> Json {
    serde_json::from_str(&self.stdout).unwrap_or_else(|e| panic!("{e}: {:?}\n{}", self.stdout, self.stderr))
  }
}

/// The signals that end the core, with their numbers. SIGHUP is not one of
/// them if this process ignores it, because the core inherits that.
#[cfg(unix)]
pub fn ending_signals() -> Vec<(&'static str, i32)> {
  let hangup = Command::new("/bin/sh").args(["-c", "kill -HUP $$"]).status().unwrap();
  let mut signals = vec![("HUP", 1), ("INT", 2), ("TERM", 15)];
  signals.retain(|(name, _)| *name != "HUP" || !hangup.success());
  signals
}

/// A run of `quint-connector`. The output goes to files: a driver that is
/// left running would keep a pipe open and block the test.
pub struct Run<'a> {
  scratch: &'a Scratch,
  pub child: Child,
}

pub fn start<'a>(scratch: &'a Scratch, args: &[impl AsRef<str>]) -> Run<'a> {
  start_with(Command::new(env!("CARGO_BIN_EXE_quint-connector")), scratch, args)
}

/// Like [`start`], but `core` is the command that starts the core. `PATH` is
/// empty unless `core` sets it.
pub fn start_with<'a>(mut core: Command, scratch: &'a Scratch, args: &[impl AsRef<str>]) -> Run<'a> {
  if !core.get_envs().any(|(name, _)| name == "PATH") {
    core.env("PATH", "");
  }
  let child = core
    .args(args.iter().map(AsRef::as_ref))
    .env("TMPDIR", scratch.path().join("tmp"))
    // The name of that variable on Windows.
    .env("TMP", scratch.path().join("tmp"))
    .env("FAULTY_DRIVER_DIR", scratch.path())
    .stdin(Stdio::null())
    .stdout(File::create(scratch.path().join("stdout")).unwrap())
    .stderr(File::create(scratch.path().join("stderr")).unwrap())
    .spawn()
    .unwrap();
  Run { scratch, child }
}

impl Run<'_> {
  /// Send the signal `name` to the core.
  #[cfg(unix)]
  pub fn signal(&self, name: &str) {
    let core = self.child.id().to_string();
    assert!(Command::new("kill").args(["-s", name, &core]).status().unwrap().success());
  }

  pub fn finish(mut self) -> Output {
    let status = self.child.wait().unwrap();
    let read = |name: &str| fs::read_to_string(self.scratch.path().join(name)).unwrap();
    Output { code: status.code(), stdout: read("stdout"), stderr: read("stderr") }
  }
}

/// `replay-file --json` for `traces` with `driver` and more options.
pub fn replay_file<'a>(scratch: &'a Scratch, traces: &[&Path], driver: &str, options: &[&str]) -> Run<'a> {
  let mut args = vec!["replay-file".to_string(), "--json".to_string(), "--driver-cmd".to_string(), driver.to_string()];
  for trace in traces {
    args.extend(["--trace".to_string(), trace.display().to_string()]);
  }
  args.extend(options.iter().map(|option| option.to_string()));
  start(scratch, &args)
}

/// A counter trace whose states follow `init` with one `Increment` by 1 each.
pub fn counter_trace(steps: usize) -> Json {
  let states: Vec<Json> = (0..=steps)
    .map(|i| {
      let amount =
        if i == 0 { json!({"tag": "None", "value": {"#tup": []}}) } else { json!({"tag": "Some", "value": int(1)}) };
      json!({
        "count": int(i),
        "mbt::actionTaken": if i == 0 { "init" } else { "Increment" },
        "mbt::nondetPicks": {"amount": amount},
      })
    })
    .collect();
  json!({"#meta": {"format": "ITF", "status": "ok"}, "states": states})
}

pub fn int(n: usize) -> Json {
  json!({"#bigint": n.to_string()})
}
