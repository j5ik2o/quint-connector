//! Child processes that are stopped together with all processes that they
//! started, also those that lost their parent.
//!
//! On Unix each child leads a process group of its own. On Windows it is in
//! a job object of its own.

use process_wrap::std::{ChildWrapper, CommandWrap};
#[cfg(unix)]
use rustix::process::WaitIdOptions;
use std::io::{Error, Read, Result};
use std::process::{ChildStdin, ChildStdout, Command, ExitStatus, Output, Stdio};
use std::thread;

/// A running child process. Dropping it kills the whole tree, unless it was
/// released.
pub struct ProcessTree {
  child: Box<dyn ChildWrapper>,
  released: bool,
}

impl ProcessTree {
  pub fn spawn(command: Command) -> Result<Self> {
    Self::spawn_wrapped(CommandWrap::from(command))
  }

  /// Like [`ProcessTree::spawn`], but on Windows the tree also ends when this
  /// process ends in any way. A driver cannot have this, because it may leave
  /// processes behind on purpose.
  fn spawn_until_exit(command: Command) -> Result<Self> {
    #[cfg(windows)]
    {
      let mut command = CommandWrap::from(command);
      command.wrap(process_wrap::std::KillOnDrop);
      Self::spawn_wrapped(command)
    }
    #[cfg(not(windows))]
    Self::spawn(command)
  }

  fn spawn_wrapped(mut command: CommandWrap) -> Result<Self> {
    #[cfg(unix)]
    command.wrap(process_wrap::std::ProcessGroup::leader());
    #[cfg(windows)]
    command.wrap(process_wrap::std::JobObject);
    Ok(ProcessTree { child: spawn(&mut command)?, released: false })
  }

  /// Take the pipes to the stdin and from the stdout of the child.
  pub fn take_pipes(&mut self) -> Option<(ChildStdin, ChildStdout)> {
    self.child.stdin().take().zip(self.child.stdout().take())
  }

  /// The exit status of the child itself, not of the processes that it
  /// started. `None` while it runs.
  pub fn try_wait(&mut self) -> Result<Option<ExitStatus>> {
    try_wait(&mut *self.child)
  }

  /// Let the processes that the child left behind run on. The child itself
  /// must have ended.
  pub fn release(&mut self) {
    self.released = true;
  }
}

impl Drop for ProcessTree {
  fn drop(&mut self) {
    if self.released {
      #[cfg(unix)]
      running_groups().remove(&self.child.id());
      let _ = self.child.inner_mut().wait();
      return;
    }
    kill_all(&mut *self.child);
    // Reaps the process, so that no zombie is left either.
    let _ = self.child.wait();
  }
}

/// Run `command` to its end and collect its output, as [`Command::output`]
/// does. Processes that it left behind are killed.
pub fn output(mut command: Command) -> Result<Output> {
  command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
  let mut tree = ProcessTree::spawn_until_exit(command)?;

  let (Some(stdout), Some(stderr)) = (tree.child.stdout().take(), tree.child.stderr().take()) else {
    return Err(Error::other("the process has no stdout or no stderr"));
  };
  // Both pipes are read while the process runs, because a full pipe stops it.
  let stdout = thread::spawn(move || read_to_end(stdout));
  let stderr = thread::spawn(move || read_to_end(stderr));
  let status = wait(&mut *tree.child)?;
  // A process that was left behind can hold the pipes open.
  drop(tree);
  let read = |reader: thread::JoinHandle<Result<Vec<u8>>>| {
    reader.join().map_err(|_| Error::other("cannot read the output of the process"))?
  };
  Ok(Output { status, stdout: read(stdout)?, stderr: read(stderr)? })
}

fn read_to_end(mut pipe: impl Read) -> Result<Vec<u8>> {
  let mut bytes = Vec::new();
  pipe.read_to_end(&mut bytes)?;
  Ok(bytes)
}

#[cfg(not(unix))]
fn spawn(command: &mut CommandWrap) -> Result<Box<dyn ChildWrapper>> {
  command.spawn()
}

#[cfg(not(unix))]
fn wait(child: &mut dyn ChildWrapper) -> Result<ExitStatus> {
  child.inner_mut().wait()
}

#[cfg(not(unix))]
fn try_wait(child: &mut dyn ChildWrapper) -> Result<Option<ExitStatus>> {
  child.inner_mut().try_wait()
}

#[cfg(not(unix))]
fn kill_all(child: &mut dyn ChildWrapper) {
  let _ = child.start_kill();
  let _ = child.inner_mut().start_kill();
}

/// The process groups that run now, for the signal handler. A group is
/// removed before its leader is reaped. After that the system can give the
/// same ID to another group.
#[cfg(unix)]
static RUNNING_GROUPS: std::sync::Mutex<std::collections::BTreeSet<u32>> =
  std::sync::Mutex::new(std::collections::BTreeSet::new());

#[cfg(unix)]
fn running_groups() -> std::sync::MutexGuard<'static, std::collections::BTreeSet<u32>> {
  RUNNING_GROUPS.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(unix)]
fn spawn(command: &mut CommandWrap) -> Result<Box<dyn ChildWrapper>> {
  // Locked across the spawn, so that a signal cannot miss the new process.
  let mut groups = running_groups();
  let child = command.spawn()?;
  groups.insert(child.id());
  Ok(child)
}

#[cfg(unix)]
fn wait(child: &mut dyn ChildWrapper) -> Result<ExitStatus> {
  peek_status(child, WaitIdOptions::empty())?.ok_or_else(|| Error::other("the process has no exit status"))
}

#[cfg(unix)]
fn try_wait(child: &mut dyn ChildWrapper) -> Result<Option<ExitStatus>> {
  peek_status(child, WaitIdOptions::NOHANG)
}

/// The exit status of a process, which stays unreaped. See
/// [`RUNNING_GROUPS`].
#[cfg(unix)]
fn peek_status(child: &dyn ChildWrapper, options: WaitIdOptions) -> Result<Option<ExitStatus>> {
  use rustix::process::{waitid, Pid, WaitId};
  use std::os::unix::process::ExitStatusExt;

  let id = i32::try_from(child.id()).ok().and_then(Pid::from_raw).ok_or_else(|| Error::other("a wrong process ID"))?;
  let options = options | WaitIdOptions::EXITED | WaitIdOptions::NOWAIT;
  let Some(status) = rustix::io::retry_on_intr(|| waitid(WaitId::Pid(id), options))? else {
    return Ok(None);
  };
  // The encoding of wait(2): the exit code, or the signal and a flag for a
  // core dump.
  let core_dump = if status.dumped() { 0x80 } else { 0 };
  let raw = status.exit_status().map(|code| (code & 0xff) << 8).or(status.terminating_signal().map(|s| s | core_dump));
  Ok(raw.map(ExitStatus::from_raw))
}

#[cfg(unix)]
fn kill_all(child: &mut dyn ChildWrapper) {
  let mut groups = running_groups();
  // The group first: it lives as long as its leader is not reaped.
  let _ = child.start_kill();
  let _ = child.inner_mut().start_kill();
  groups.remove(&child.id());
}

/// When this process gets SIGHUP, SIGINT, or SIGTERM, kill Quint, the driver,
/// and all processes that they started, remove the generated traces, and then
/// end as the signal asks. The processes have process groups of their own, so
/// Ctrl-C in a terminal does not reach them.
///
/// A SIGHUP that this process ignores, for example because `nohup` started
/// it, stays ignored.
///
/// On Windows they share the console and get Ctrl-C themselves.
///
/// The handler stays for the life of this process. Later calls do nothing.
///
/// # Errors
///
/// Returns an error when the signal handler cannot be installed.
pub fn kill_processes_on_signal() -> Result<()> {
  #[cfg(unix)]
  {
    use super::trace_directory::remove_all;
    use nix::sys::signal::{killpg, Signal};
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

    static INSTALLED: std::sync::Mutex<bool> = std::sync::Mutex::new(false);
    let mut installed = INSTALLED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if *installed {
      return Ok(());
    }
    let mut handled = vec![SIGINT, SIGTERM];
    if !ignores_sighup()? {
      handled.push(SIGHUP);
    }
    let mut signals = signal_hook::iterator::Signals::new(handled)?;
    *installed = true;
    thread::spawn(move || {
      if let Some(signal) = signals.forever().next() {
        // Locked until this process ends, so that no new process starts.
        let groups = running_groups();
        for group in groups.iter() {
          let _ = killpg(nix::unistd::Pid::from_raw(*group as i32), Signal::SIGKILL);
        }
        let _directories = remove_all();
        let _ = signal_hook::low_level::emulate_default_handler(signal);
      }
    });
  }
  Ok(())
}

#[cfg(unix)]
fn ignores_sighup() -> Result<bool> {
  use nix::libc;

  let mut action = std::mem::MaybeUninit::<libc::sigaction>::uninit();
  // SAFETY: without a new action, `sigaction` only writes the current one to
  // `action`, which is valid for that.
  if unsafe { libc::sigaction(libc::SIGHUP, std::ptr::null(), action.as_mut_ptr()) } != 0 {
    return Err(Error::last_os_error());
  }
  // SAFETY: the call succeeded, so it wrote `action`.
  Ok(unsafe { action.assume_init() }.sa_sigaction == libc::SIG_IGN)
}

#[cfg(all(test, unix))]
mod tests {
  use super::output;
  use std::process::Command;

  #[test]
  fn output_equals_the_output_of_the_standard_library() {
    for script in ["echo a; echo b >&2", "exit 3", "exit 255", "kill -9 $$", "kill -15 $$"] {
      let command = || {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        command
      };
      assert_eq!(output(command()).unwrap(), command().output().unwrap(), "{script}");
    }
  }
}
