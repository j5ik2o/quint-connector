//! Sends Ctrl+C or Ctrl+Break to all processes on the console of another
//! process, for the CLI tests on Windows:
//!
//! ```text
//! console_event ctrl-c|ctrl-break <process ID>
//! ```
//!
//! Windows sends such an event only to the console of the caller, so the
//! caller must be a process of its own.

#![deny(
  missing_docs,
  clippy::missing_safety_doc,
  clippy::missing_errors_doc,
  clippy::missing_panics_doc,
  clippy::doc_markdown,
  clippy::empty_docs,
  clippy::doc_lazy_continuation,
  clippy::suspicious_doc_comments,
  clippy::needless_doctest_main
)]
#![cfg_attr(not(test), deny(clippy::redundant_clone, clippy::unwrap_used))]
#![cfg_attr(not(test), deny(clippy::expect_used))]

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
  use std::io::Error;
  use windows_sys::Win32::System::Console::{
    AttachConsole, FreeConsole, GenerateConsoleCtrlEvent, SetConsoleCtrlHandler, CTRL_BREAK_EVENT, CTRL_C_EVENT,
  };

  /// This process gets the event too.
  unsafe extern "system" fn ignore(_event: u32) -> i32 {
    1
  }

  let args: Vec<String> = std::env::args().skip(1).collect();
  let [event, process] = args.as_slice() else {
    return Err("usage: console_event ctrl-c|ctrl-break <process ID>".into());
  };
  let event = if event == "ctrl-c" { CTRL_C_EVENT } else { CTRL_BREAK_EVENT };
  let process = process.parse()?;
  let check = |result: i32| if result == 0 { Err(Error::last_os_error()) } else { Ok(()) };
  // SAFETY: these functions take no pointer to data, and `ignore` lives as
  // long as this process.
  unsafe {
    // Fails if this process has no console, and then there is none to leave.
    FreeConsole();
    check(AttachConsole(process))?;
    check(SetConsoleCtrlHandler(Some(ignore), 1))?;
    check(GenerateConsoleCtrlEvent(event, 0))?;
  }
  Ok(())
}

#[cfg(not(windows))]
fn main() {}
