//! Consolidated end-to-end integration test suite for the `starmap` CLI.

#![cfg(test)]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

#[path = "cli_suite/auth.rs"]
mod auth;
#[path = "cli_suite/base_21.rs"]
mod base_21;
#[path = "cli_suite/check.rs"]
mod check;
#[path = "cli_suite/completion.rs"]
mod completion;
#[path = "cli_suite/diff.rs"]
mod diff;
#[path = "cli_suite/explain.rs"]
mod explain;
#[path = "cli_suite/init.rs"]
mod init;
#[path = "cli_suite/paths.rs"]
mod paths;
#[path = "cli_suite/pointer.rs"]
mod pointer;
#[path = "cli_suite/run.rs"]
mod run;
#[cfg(unix)]
#[path = "cli_suite/run_interrupt.rs"]
mod run_interrupt;
#[cfg(unix)]
#[path = "cli_suite/run_one_password.rs"]
mod run_one_password;
#[path = "cli_suite/skills.rs"]
mod skills;
#[path = "cli_suite/spec.rs"]
mod spec;
#[path = "cli_suite/ui_clients.rs"]
mod ui_clients;
#[path = "cli_suite/usage.rs"]
mod usage;
#[path = "cli_suite/verify.rs"]
mod verify;
