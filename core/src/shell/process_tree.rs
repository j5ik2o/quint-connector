//! Child processes that are stopped together with all processes that they
//! started, also those that lost their parent.
//!
//! On Unix each child leads a process group of its own. On Windows it is in
//! a job object of its own.

use super::trace_directory::remove_all;
use process_wrap::std::{ChildWrapper, CommandWrap};
#[cfg(unix)]
use rustix::process::WaitIdOptions;
use std::io::{Error, Read, Result};
use std::process::{ChildStdin, ChildStdout, Command, ExitStatus, Output, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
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
      running_trees().remove(&self.child.id());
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

/// The job objects that run now, for the handler of console events. The key is
/// the process ID of the child.
#[cfg(windows)]
type Trees = std::collections::BTreeMap<u32, process_wrap::std::JobObjectHandle>;

/// The process groups that run now, for the signal handler. A group is
/// removed before its leader is reaped. After that the system can give the
/// same ID to another group.
#[cfg(unix)]
type Trees = std::collections::BTreeSet<u32>;

static RUNNING_TREES: Mutex<Trees> = Mutex::new(Trees::new());

fn running_trees() -> MutexGuard<'static, Trees> {
  RUNNING_TREES.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(windows)]
fn spawn(command: &mut CommandWrap) -> Result<Box<dyn ChildWrapper>> {
  use process_wrap::std::JobObjectChild;

  // Locked across the spawn, so that a console event cannot miss the new job.
  let mut trees = running_trees();
  let mut child = {
    let _kept = KeptOutput::new();
    command.spawn()?
  };
  let Some(job) = (&*child as &dyn std::any::Any).downcast_ref::<JobObjectChild>().map(|child| child.job_handle())
  else {
    let _ = child.start_kill();
    return Err(Error::other("the process is not in a job object"));
  };
  trees.insert(child.id(), job.clone());
  Ok(child)
}

/// Windows gives a child every handle that it can inherit, so also the output
/// of this process, whatever the child gets as its own. A process that the
/// driver leaves behind would then hold a pipe of the caller open after the
/// core has ended. While this value lives, no child inherits these handles.
///
/// The standard library duplicates a handle for `Stdio::inherit`, so the driver
/// still gets stderr.
#[cfg(windows)]
struct KeptOutput(Vec<windows_sys::Win32::Foundation::HANDLE>);

#[cfg(windows)]
impl KeptOutput {
  fn new() -> Self {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{GetHandleInformation, SetHandleInformation, HANDLE_FLAG_INHERIT};

    let mut kept = KeptOutput(Vec::new());
    for handle in [std::io::stdout().as_raw_handle(), std::io::stderr().as_raw_handle()] {
      let mut flags = 0;
      // SAFETY: `flags` is valid for the write. Both functions report a handle
      // that does not exist, and then there is nothing to inherit.
      let changed = unsafe {
        GetHandleInformation(handle, &mut flags) != 0
          && flags & HANDLE_FLAG_INHERIT != 0
          && SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) != 0
      };
      if changed {
        kept.0.push(handle);
      }
    }
    kept
  }
}

/// This process can be the test of a user, which can start other children.
#[cfg(windows)]
impl Drop for KeptOutput {
  fn drop(&mut self) {
    use windows_sys::Win32::Foundation::{SetHandleInformation, HANDLE_FLAG_INHERIT};

    for handle in &self.0 {
      // SAFETY: as in `new`.
      unsafe { SetHandleInformation(*handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) };
    }
  }
}

#[cfg(not(unix))]
fn wait(child: &mut dyn ChildWrapper) -> Result<ExitStatus> {
  child.inner_mut().wait()
}

#[cfg(not(unix))]
fn try_wait(child: &mut dyn ChildWrapper) -> Result<Option<ExitStatus>> {
  child.inner_mut().try_wait()
}

#[cfg(unix)]
fn spawn(command: &mut CommandWrap) -> Result<Box<dyn ChildWrapper>> {
  // Locked across the spawn, so that a signal cannot miss the new process.
  let mut trees = running_trees();
  let child = command.spawn()?;
  trees.insert(child.id());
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
/// [`Trees`].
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

fn kill_all(child: &mut dyn ChildWrapper) {
  let mut trees = running_trees();
  // The tree first: a process group lives as long as its leader is not reaped.
  let _ = child.start_kill();
  let _ = child.inner_mut().start_kill();
  trees.remove(&child.id());
}

/// When this process gets SIGHUP, SIGINT, or SIGTERM, kill Quint, the driver,
/// and all processes that they started, remove the generated traces, and then
/// end as the signal asks. The processes have process groups of their own, so
/// Ctrl-C in a terminal does not reach them.
///
/// A SIGHUP that this process ignores, for example because `nohup` started
/// it, stays ignored.
///
/// On Windows, Ctrl-C, Ctrl-Break, and the end of the console do the same.
///
/// The handler stays for the life of this process. Later calls do nothing.
///
/// # Errors
///
/// Returns an error when the handler cannot be installed.
pub fn kill_processes_on_signal() -> Result<()> {
  static INSTALLED: Mutex<bool> = Mutex::new(false);
  let mut installed = INSTALLED.lock().unwrap_or_else(PoisonError::into_inner);
  if !*installed {
    install_handler()?;
    *installed = true;
  }
  Ok(())
}

#[cfg(unix)]
fn install_handler() -> Result<()> {
  use nix::sys::signal::{killpg, Signal};
  use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

  let mut handled = vec![SIGINT, SIGTERM];
  if !ignores_sighup()? {
    handled.push(SIGHUP);
  }
  let mut signals = signal_hook::iterator::Signals::new(handled)?;
  thread::spawn(move || {
    if let Some(signal) = signals.forever().next() {
      // Locked until this process ends, so that no new process starts.
      let trees = running_trees();
      for group in trees.iter() {
        let _ = killpg(nix::unistd::Pid::from_raw(*group as i32), Signal::SIGKILL);
      }
      let _directories = remove_all();
      let _ = signal_hook::low_level::emulate_default_handler(signal);
    }
  });
  Ok(())
}

#[cfg(windows)]
fn install_handler() -> Result<()> {
  use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;

  // SAFETY: `end_on_console_event` is a function, so it lives as long as this
  // process.
  if unsafe { SetConsoleCtrlHandler(Some(end_on_console_event), 1) } == 0 {
    return Err(Error::last_os_error());
  }
  Ok(())
}

/// Windows calls this in a thread of its own.
#[cfg(windows)]
unsafe extern "system" fn end_on_console_event(event: u32) -> i32 {
  use windows_sys::Win32::{
    Foundation::STATUS_CONTROL_C_EXIT,
    System::Console::{CTRL_BREAK_EVENT, CTRL_CLOSE_EVENT, CTRL_C_EVENT},
  };

  if !matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT | CTRL_CLOSE_EVENT) {
    // Not handled here. The next handler gets it.
    return 0;
  }
  // Locked until this process ends, so that no new process starts.
  let trees = running_trees();
  for job in trees.values() {
    let _ = job.terminate(1);
  }
  let _directories = remove_all();
  // The default handler does this too. Another handler of this process could
  // keep it alive, and then the locks would block it forever.
  std::process::exit(STATUS_CONTROL_C_EXIT)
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
