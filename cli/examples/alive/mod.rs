//! Processes that the CLI tests can see: each one locks a file as long as it
//! lives.

use std::fs::{File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{exit, Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

/// The directory of the lock files, which the test names.
pub fn directory() -> Result<PathBuf, &'static str> {
  std::env::var_os("FAULTY_DRIVER_DIR").map(PathBuf::from).ok_or("FAULTY_DRIVER_DIR is not set")
}

pub fn hang() -> ! {
  sleep(Duration::from_secs(600));
  exit(0)
}

/// The lock ends with the returned file.
pub fn lock(dir: &Path, name: &str) -> io::Result<File> {
  let file = File::create(dir.join(name))?;
  file.lock()?;
  Ok(file)
}

/// What a program does when [`spawn_child`] started it.
pub fn run_as_child(dir: &Path) -> io::Result<()> {
  let _alive = lock(dir, "alive-child")?;
  hang()
}

/// Start this program again with the argument `child`. The child outlives
/// this process, so nothing waits for it.
pub fn spawn_child(dir: &Path, stdout: Stdio) -> io::Result<()> {
  Command::new(std::env::current_exe()?).arg("child").stdout(stdout).stderr(Stdio::null()).spawn()?;
  let is_alive = || match File::open(dir.join("alive-child")) {
    | Ok(file) => matches!(file.try_lock(), Err(TryLockError::WouldBlock)),
    | Err(_) => false,
  };
  while !is_alive() {
    sleep(Duration::from_millis(5));
  }
  Ok(())
}
