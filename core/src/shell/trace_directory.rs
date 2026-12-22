//! The temporary directories for generated traces. A signal, or a console
//! event on Windows, can end this process before their owner removes them, so
//! the handler finds them here (`spec/replay-protocol.md` §6.1).

use std::{
  collections::BTreeSet,
  io::{Error, ErrorKind, Result, Write},
  path::{Path, PathBuf},
  sync::{Mutex, MutexGuard, PoisonError},
  thread::sleep,
  time::{Duration, Instant},
};

/// The directories that this process created and did not remove yet.
static CREATED: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

fn created() -> MutexGuard<'static, BTreeSet<PathBuf>> {
  CREATED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A directory that is removed with its content when this value is dropped.
pub struct TraceDirectory(PathBuf);

impl TraceDirectory {
  /// Fails when `path` exists, because then it belongs to someone else.
  pub fn create(path: PathBuf) -> Result<Self> {
    if let Some(parent) = path.parent() {
      std::fs::create_dir_all(parent)?;
    }
    // Locked across the creation, so that a signal cannot miss the directory.
    let mut created = created();
    std::fs::create_dir(&path)?;
    created.insert(path.clone());
    Ok(TraceDirectory(path))
  }

  pub fn path(&self) -> &Path {
    &self.0
  }
}

impl Drop for TraceDirectory {
  fn drop(&mut self) {
    let mut created = created();
    let removed = std::fs::remove_dir_all(&self.0);
    created.remove(&self.0);
    // The signal handler must not wait until someone reads stderr.
    drop(created);
    if let Err(e) = removed {
      // `eprintln` would panic if nobody reads stderr.
      let _ = writeln!(std::io::stderr(), "quint-connector: cannot remove {}: {e}", self.0.display());
    }
  }
}

/// How long [`remove_all`] tries. Windows ends a process 5 seconds after its
/// console was closed.
const REMOVAL_LIMIT: Duration = if cfg!(windows) { Duration::from_secs(4) } else { Duration::from_millis(500) };

/// Remove all directories, for the signal handler. No new one can be created
/// while the returned lock lives.
///
/// A process that was just killed can still finish a write, which makes the
/// removal fail. On Windows, its open file also does, with several kinds of
/// error. The removal is then tried again, for a short time.
///
/// It reports no error: after the terminal closed, a write to stderr fails.
pub fn remove_all() -> impl Sized {
  let created = created();
  let start = Instant::now();
  let is_temporary = |e: Error| match e.kind() {
    | ErrorKind::DirectoryNotEmpty => true,
    | ErrorKind::NotFound => false,
    | _ => cfg!(windows),
  };
  for path in created.iter() {
    while std::fs::remove_dir_all(path).is_err_and(is_temporary) && start.elapsed() < REMOVAL_LIMIT {
      sleep(Duration::from_millis(1));
    }
  }
  created
}

#[cfg(test)]
mod tests {
  use super::TraceDirectory;
  use std::{fs, path::PathBuf};

  fn unused_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("trace-directory-{}-{name}", std::process::id()))
  }

  #[test]
  fn a_directory_that_exists_is_refused_and_stays() {
    let path = unused_path("exists");
    fs::create_dir(&path).unwrap();
    assert!(TraceDirectory::create(path.clone()).is_err());
    fs::remove_dir(path).unwrap();
  }

  #[cfg(unix)]
  #[test]
  fn the_target_of_a_link_in_the_directory_stays() {
    let outside = unused_path("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("file"), "").unwrap();
    let directory = TraceDirectory::create(unused_path("linked")).unwrap();
    let path = directory.path().to_path_buf();
    std::os::unix::fs::symlink(&outside, path.join("link")).unwrap();
    drop(directory);
    assert!(!path.exists());
    assert!(outside.join("file").exists());
    fs::remove_dir_all(outside).unwrap();
  }
}
