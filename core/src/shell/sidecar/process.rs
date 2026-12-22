//! The driver process, its pipes, and its end.
//!
//! One thread writes to the driver and one thread reads from it, so a
//! deadline holds even while a pipe is blocked. Stderr is inherited: the
//! core never has to drain it.

use super::DriverCommand;
use process_wrap::std::{ChildWrapper, CommandWrap};
use serde_json::Value as Json;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{ExitStatus, Stdio};
use std::sync::mpsc::{channel, sync_channel, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::thread;
use std::time::{Duration, Instant};

const EXIT_POLL_INTERVAL: Duration = Duration::from_millis(5);
/// How long to wait for the exit status of a driver that closed its
/// stdout. The status only improves the message.
const EXIT_STATUS_GRACE: Duration = Duration::from_secs(1);

/// The longest reply that the core accepts, in bytes. Without a limit, a
/// driver that never ends its line would fill the memory of the core.
const MAX_REPLY_BYTES: u64 = 64 << 20;

/// The time limit of one operation.
pub struct Deadline {
  start: Instant,
  timeout: Duration,
}

impl Deadline {
  pub fn after(timeout: Duration) -> Self {
    Deadline { start: Instant::now(), timeout }
  }

  fn remaining(&self) -> Duration {
    self.timeout.saturating_sub(self.start.elapsed())
  }
}

enum Event {
  /// One line, without its line ending.
  Line(Vec<u8>),
  TooLong,
  /// Stdout ended inside a line.
  Unterminated,
  Ended,
  ReadFailed(std::io::Error),
  WriteFailed(std::io::Error),
}

/// A running driver. Dropping it kills the process and its children.
pub struct DriverProcess {
  child: Box<dyn ChildWrapper>,
  /// `None` closes the driver's stdin.
  requests: Option<Sender<Vec<u8>>>,
  events: Receiver<Event>,
  /// The run passed and the driver ended as the protocol says, so there is
  /// nothing to kill.
  finished: bool,
}

impl DriverProcess {
  pub fn start(command: &DriverCommand) -> Result<Self, String> {
    let mut wrapped = CommandWrap::with_new(&command.program, |c| {
      c.args(&command.args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit());
    });
    #[cfg(unix)]
    wrapped.wrap(process_wrap::std::ProcessGroup::leader());
    #[cfg(windows)]
    wrapped.wrap(process_wrap::std::JobObject);

    let cannot_start = |e: std::io::Error| format!("cannot start the driver {:?}: {e}", command.program);
    let mut child = spawn(&mut wrapped).map_err(cannot_start)?;
    let (stdin, stdout) = (child.stdin().take(), child.stdout().take());
    let (requests, written) = channel();
    // Bounded, so that lines that nobody reads do not pile up.
    let (sender, events) = sync_channel(1);
    let process = DriverProcess { child, requests: Some(requests), events, finished: false };
    let (Some(stdin), Some(stdout)) = (stdin, stdout) else {
      return Err("the driver has no stdin or no stdout".to_string());
    };
    let write_events = sender.clone();
    thread::spawn(move || write_requests(stdin, &written, &write_events));
    thread::spawn(move || read_replies(stdout, &sender));
    Ok(process)
  }

  /// Send one request and return the next line that the driver writes.
  pub fn exchange(&mut self, request: &Json, deadline: &Deadline) -> Result<Vec<u8>, String> {
    if let Some(requests) = &self.requests {
      // This fails only if the writer has stopped, and then `WriteFailed`
      // is on its way.
      let _ = requests.send(format!("{request}\n").into_bytes());
    }
    match self.next_event(deadline)? {
      | Event::Line(line) => Ok(line),
      | Event::TooLong => Err(format!("malformed reply: longer than {MAX_REPLY_BYTES} bytes")),
      | Event::Unterminated => Err(self.describe_end("the driver ended its stdout inside a reply", deadline)),
      | Event::Ended => Err(self.describe_end("the driver ended its stdout before the reply", deadline)),
      | Event::ReadFailed(e) => Err(format!("cannot read the reply: {e}")),
      | Event::WriteFailed(e) => Err(self.describe_end(&format!("cannot send the request: {e}"), deadline)),
    }
  }

  /// Check the end of a driver that has answered `shutdown`. After a failed
  /// replay, the children that it left behind are killed.
  pub fn finish(mut self, deadline: &Deadline, passed: bool) -> Result<(), String> {
    self.requests = None;
    match self.next_event(deadline).map_err(|e| format!("{e} after the shutdown reply"))? {
      | Event::Ended => {},
      | Event::Line(_) | Event::TooLong | Event::Unterminated => {
        return Err("the driver wrote more after the shutdown reply".to_string())
      },
      | Event::ReadFailed(e) => return Err(format!("cannot read stdout to its end: {e}")),
      | Event::WriteFailed(e) => return Err(format!("the driver did not read the shutdown request: {e}")),
    }
    match self.wait_for_exit(deadline.remaining()) {
      | Some(status) if status.success() => {
        self.finished = passed;
        Ok(())
      },
      | Some(status) => Err(format!("the driver ended with {status} after shutdown")),
      | None => Err(format!("{}: the driver did not exit after shutdown", timed_out(deadline))),
    }
  }

  fn next_event(&self, deadline: &Deadline) -> Result<Event, String> {
    match self.events.recv_timeout(deadline.remaining()) {
      | Ok(event) => Ok(event),
      | Err(RecvTimeoutError::Timeout) => Err(timed_out(deadline)),
      | Err(RecvTimeoutError::Disconnected) => Ok(Event::Ended),
    }
  }

  fn describe_end(&mut self, what: &str, deadline: &Deadline) -> String {
    match self.wait_for_exit(deadline.remaining().min(EXIT_STATUS_GRACE)) {
      | Some(status) => format!("{what} ({status})"),
      | None => what.to_string(),
    }
  }

  /// Wait for the process itself, not for its children: a background
  /// process that the driver leaves behind on purpose does not hold its
  /// stdout and does not fail a run that passed.
  fn wait_for_exit(&mut self, limit: Duration) -> Option<ExitStatus> {
    let deadline = Deadline::after(limit);
    loop {
      if let Ok(Some(status)) = self.child.inner_mut().try_wait() {
        return Some(status);
      }
      let remaining = deadline.remaining();
      if remaining.is_zero() {
        return None;
      }
      thread::sleep(remaining.min(EXIT_POLL_INTERVAL));
    }
  }
}

impl Drop for DriverProcess {
  fn drop(&mut self) {
    if self.finished {
      #[cfg(unix)]
      running_groups().remove(&self.child.id());
      return;
    }
    kill_all(&mut *self.child);
    // Reaps the process, so that no zombie is left either.
    let _ = self.child.wait();
  }
}

#[cfg(not(unix))]
fn spawn(command: &mut CommandWrap) -> std::io::Result<Box<dyn ChildWrapper>> {
  command.spawn()
}

#[cfg(not(unix))]
fn kill_all(child: &mut dyn ChildWrapper) {
  let _ = child.start_kill();
  let _ = child.inner_mut().start_kill();
}

/// The process groups of the drivers that run now, for the signal handler.
#[cfg(unix)]
static RUNNING_GROUPS: std::sync::Mutex<std::collections::BTreeSet<u32>> =
  std::sync::Mutex::new(std::collections::BTreeSet::new());

#[cfg(unix)]
fn running_groups() -> std::sync::MutexGuard<'static, std::collections::BTreeSet<u32>> {
  RUNNING_GROUPS.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(unix)]
fn spawn(command: &mut CommandWrap) -> std::io::Result<Box<dyn ChildWrapper>> {
  // Locked across the spawn, so that a signal cannot miss the new driver.
  let mut groups = running_groups();
  let child = command.spawn()?;
  groups.insert(child.id());
  Ok(child)
}

#[cfg(unix)]
fn kill_all(child: &mut dyn ChildWrapper) {
  let mut groups = running_groups();
  // The group first: it lives as long as its leader is not reaped.
  let _ = child.start_kill();
  let _ = child.inner_mut().start_kill();
  groups.remove(&child.id());
}

/// Kill the running drivers when this process gets SIGINT or SIGTERM, and
/// then end as the signal asks. A driver has a process group of its own, so
/// Ctrl-C in a terminal does not reach it.
///
/// On Windows a driver shares the console and gets Ctrl-C itself.
///
/// # Errors
///
/// Returns an error when the signal handler cannot be installed.
pub fn kill_drivers_on_signal() -> std::io::Result<()> {
  #[cfg(unix)]
  {
    use nix::sys::signal::{killpg, Signal};
    use signal_hook::consts::{SIGINT, SIGTERM};

    let mut signals = signal_hook::iterator::Signals::new([SIGINT, SIGTERM])?;
    thread::spawn(move || {
      if let Some(signal) = signals.forever().next() {
        // Locked until this process ends, so that no new driver starts.
        let groups = running_groups();
        for group in groups.iter() {
          let _ = killpg(nix::unistd::Pid::from_raw(*group as i32), Signal::SIGKILL);
        }
        let _ = signal_hook::low_level::emulate_default_handler(signal);
      }
    });
  }
  Ok(())
}

fn timed_out(deadline: &Deadline) -> String {
  format!("timeout after {} ms", deadline.timeout.as_millis())
}

/// Ends, and closes the pipe, when the last request was written and the
/// `DriverProcess` is gone.
fn write_requests(mut stdin: impl Write, requests: &Receiver<Vec<u8>>, events: &SyncSender<Event>) {
  for request in requests {
    if let Err(e) = stdin.write_all(&request).and_then(|()| stdin.flush()) {
      let _ = events.send(Event::WriteFailed(e));
      return;
    }
  }
}

fn read_replies(stdout: impl Read, events: &SyncSender<Event>) {
  let mut stdout = BufReader::new(stdout);
  loop {
    let mut line = Vec::new();
    let event = match stdout.by_ref().take(MAX_REPLY_BYTES).read_until(b'\n', &mut line) {
      | Ok(0) => Event::Ended,
      | Ok(_) if line.pop() == Some(b'\n') => {
        if line.last() == Some(&b'\r') {
          line.pop();
        }
        Event::Line(line)
      },
      | Ok(read) if read as u64 == MAX_REPLY_BYTES => Event::TooLong,
      | Ok(_) => Event::Unterminated,
      | Err(e) => Event::ReadFailed(e),
    };
    let more = matches!(event, Event::Line(_));
    if events.send(event).is_err() || !more {
      return;
    }
  }
}
