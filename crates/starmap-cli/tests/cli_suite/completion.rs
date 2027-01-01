//! End-to-end tests of the `starmap completion` commands and of the completion
//! request that a shell makes. Each test runs the built binary with `HOME`
//! and the XDG directories set to a temporary directory of its own, so no
//! test writes into the real home directory.

// clippy allows `unwrap` only in code under `cfg(test)`, and an integration
// test's helper functions are not under it without this attribute.
#![cfg(test)]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

use std::path::Path;

use snapbox::cmd::{Command, OutputAssert};
use tempfile::TempDir;

/// Runs the built `starmap` binary with `args`, a cleared environment, `HOME`
/// set to `home` and the XDG directories under it, and returns its output
/// for assertions. `extra` adds environment variables to the run.
fn starmap(home: &Path, args: &[&str], extra: &[(&str, &str)]) -> OutputAssert {
    let mut command = Command::new(env!("CARGO_BIN_EXE_starmap"))
        .args(args)
        .current_dir(home)
        .env_clear()
        .env("HOME", home)
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("data"));
    for (name, value) in extra {
        command = command.env(name, value);
    }
    command.assert()
}

/// Returns the standard output of a run as text.
fn text(output: &OutputAssert) -> String {
    String::from_utf8(output.get_output().stdout.clone()).unwrap()
}

/// Returns an empty temporary home.
fn home() -> TempDir {
    tempfile::tempdir().unwrap()
}

#[test]
fn completion_print_writes_a_fish_registration_that_runs_starmap() {
    let home = home();

    let output = starmap(
        home.path(),
        &["completion", "print", "--shell", "fish"],
        &[],
    )
    .success();

    let script = text(&output);
    assert!(script.contains("COMPLETE=fish"), "{script}");
    assert!(script.contains("starmap"), "{script}");
    assert!(!home.path().join("config/fish").exists());
}

#[test]
fn the_complete_variable_makes_starmap_print_a_fish_registration() {
    let home = home();

    let output = starmap(home.path(), &[], &[("COMPLETE", "fish")]).success();

    let script = text(&output);
    assert!(script.contains("complete"), "{script}");
    assert!(script.contains("COMPLETE=fish"), "{script}");
}

#[test]
fn a_completion_request_writes_no_usage_line() {
    let home = home();

    starmap(home.path(), &[], &[("COMPLETE", "fish")]).success();

    assert!(!home.path().join("state").exists());
}
