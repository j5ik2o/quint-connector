//! The driver process, its pipes, and its end.
//!
//! One thread writes to the driver and one thread reads from it, so a
//! deadline holds even while a pipe is blocked. Stderr is inherited: the
//! core never has to drain it.

use super::DriverCommand;
use crate::shell::process_tree::ProcessTree;
use serde_json::Value as Json;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, ExitStatus, Stdio};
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

/// A running driver. Dropping it kills the process and its children, unless
/// the run passed and the driver ended as the protocol says.
pub struct DriverProcess {
  tree: ProcessTree,
  /// `None` closes the driver's stdin.
  requests: Option<Sender<Vec<u8>>>,
  events: Receiver<Event>,
}

impl DriverProcess {
  pub fn start(command: &DriverCommand) -> Result<Self, String> {
    let mut process = Command::new(&command.program);
    process.args(&command.args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit());
    let mut tree =
      ProcessTree::spawn(process).map_err(|e| format!("cannot start the driver {:?}: {e}", command.program))?;
    let (stdin, stdout) = tree.take_pipes().ok_or("the driver has no stdin or no stdout")?;
    let (requests, written) = channel();
    // Bounded, so that lines that nobody reads do not pile up.
    let (sender, events) = sync_channel(1);
    let write_events = sender.clone();
    thread::spawn(move || write_requests(stdin, &written, &write_events));
    thread::spawn(move || read_replies(stdout, &sender));
    Ok(DriverProcess { tree, requests: Some(requests), events })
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
        if passed {
          self.tree.release();
        }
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
      if let Ok(Some(status)) = self.tree.try_wait() {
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
