//! Runs the `quint-connector` program against real driver processes.
//!
//! `PATH` is empty or has only stand-ins in every run, so nothing here can use
//! Quint. The ignored tests are the exception.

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
mod batch_file;
mod conformance;
mod failures;
mod processes;
mod quint;
mod requests;
mod support;
mod usage;
