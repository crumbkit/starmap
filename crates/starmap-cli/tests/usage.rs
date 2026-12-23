//! End-to-end tests of the `starmap` command's usage log (crumbkit's KIT-8,
//! KIT-USE-1 and KIT-USE-2). Each test runs the built binary with a cleared
//! environment and a state directory of its own, and reads the lines that
//! the runs appended to `starmap/usage.jsonl` there.

#![cfg(test)]
#![expect(
    clippy::disallowed_methods,
    reason = "BASE-5: these tests use the file system, the clock or sockets themselves, as the rule lets a test do"
)]

use std::fs;
use std::path::{Path, PathBuf};

use clap::CommandFactory as _;
use serde_json::Value;
use snapbox::cmd::Command;
use starmap_cli::{Cli, TOOL};

/// The directory that holds the example `starmap.toml`, relative to this
/// package.
const EXAMPLE: &str = "../starmap/tests/example";

/// The directory that holds the specs and `.env` files of `run`, relative
/// to this package.
const RUN_FIXTURES: &str = "tests/fixtures/run";

/// The word that each test plants in a value, so a log that holds it holds
/// a value that the caller typed.
const PLANTED: &str = "PLANTED";

/// Returns the `starmap` command with a cleared environment and its state
/// directory under `state`, run in `dir`.
fn starmap(state: &Path, dir: &str) -> Command {
    Command::new(env!("CARGO_BIN_EXE_starmap"))
        .current_dir(dir)
        .env_clear()
        .env("XDG_STATE_HOME", state)
}

/// Returns the path of starmap's usage log under `state`.
fn log(state: &Path) -> PathBuf {
    state.join("starmap").join("usage.jsonl")
}

/// Returns each line of starmap's usage log under `state`, parsed.
fn lines(state: &Path) -> Vec<Value> {
    fs::read_to_string(log(state))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn one_run_appends_exactly_one_line() {
    let state = tempfile::tempdir().unwrap();
    starmap(state.path(), EXAMPLE)
        .arg("check")
        .output()
        .unwrap();
    let lines = lines(state.path());
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0]["command"], "check");
}

#[test]
fn a_command_line_that_parsing_refuses_still_appends_its_line() {
    let state = tempfile::tempdir().unwrap();
    starmap(state.path(), EXAMPLE)
        .args(["check", "--no-such-flag"])
        .assert()
        .code(2);
    let lines = lines(state.path());
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0]["exit"], 2);
}

#[test]
fn each_run_appends_one_line_that_names_its_command_and_exit_code() {
    let state = tempfile::tempdir().unwrap();
    for args in [&["check"][..], &["explain", "SHELF_THEME"][..]] {
        starmap(state.path(), EXAMPLE).args(args).output().unwrap();
    }
    let commands: Vec<(String, u64)> = lines(state.path())
        .iter()
        .map(|line| {
            (
                line["command"].as_str().unwrap().to_owned(),
                line["exit"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        commands,
        [("check".to_owned(), 0), ("explain".to_owned(), 1)]
    );
}

#[test]
fn no_value_that_the_caller_typed_reaches_the_log() {
    let state = tempfile::tempdir().unwrap();
    let planted = tempfile::tempdir().unwrap();
    let dir = planted.path().join(PLANTED);
    fs::create_dir(&dir).unwrap();
    let spec = dir.join("starmap.toml");
    fs::copy(Path::new(EXAMPLE).join("starmap.toml"), &spec).unwrap();
    let spec = spec.to_str().unwrap();
    let value = format!("SHELF_DEBUG={PLANTED}");
    let runs: [(&str, &[&str]); 6] = [
        (EXAMPLE, &["check"]),
        (EXAMPLE, &["check", "--spec", spec]),
        (EXAMPLE, &["verify", "--env-file", spec]),
        (EXAMPLE, &["explain", PLANTED]),
        (EXAMPLE, &["explain", "--spec", spec, "SHELF_PORT"]),
        (
            RUN_FIXTURES,
            &["run", "--no-input", "--set", &value, "--", "/usr/bin/true"],
        ),
    ];
    for (dir, args) in runs {
        starmap(state.path(), dir)
            .env("SHELF_PORT", PLANTED)
            .env("SHELF_DEBUG", PLANTED)
            .args(args)
            .output()
            .unwrap();
    }
    let log = fs::read_to_string(log(state.path())).unwrap();
    assert_eq!(log.lines().count(), runs.len(), "{log}");
    assert!(
        !log.contains(PLANTED),
        "the usage log holds a value that the caller typed:\n{log}"
    );
}

#[test]
fn each_self_command_that_reads_the_log_exits_with_0() {
    let state = tempfile::tempdir().unwrap();
    starmap(state.path(), EXAMPLE)
        .arg("check")
        .output()
        .unwrap();
    for path in [
        &["self", "usage"][..],
        &["self", "figures", "list"][..],
        &["self", "runs", "list"][..],
        &["self", "runs", "export"][..],
    ] {
        starmap(state.path(), EXAMPLE)
            .args(path)
            .args(["--json", "--no-input"])
            .assert()
            .success();
    }
}

#[test]
fn starmap_usage_log_off_creates_no_directory() {
    let state = tempfile::tempdir().unwrap();
    starmap(state.path(), EXAMPLE)
        .env("STARMAP_USAGE_LOG", "off")
        .arg("check")
        .assert()
        .success();
    assert!(
        !state.path().join("starmap").exists(),
        "STARMAP_USAGE_LOG=off left a directory"
    );
}

#[test]
fn the_help_of_self_usage_names_the_log_file_and_starmaps_own_variable() {
    let state = tempfile::tempdir().unwrap();
    let output = starmap(state.path(), EXAMPLE)
        .args(["self", "usage", "--help"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.contains("usage.jsonl"), "{help}");
    assert!(help.contains("STARMAP_USAGE_LOG"), "{help}");
    assert!(!help.to_lowercase().contains("crumbkit"), "{help}");
}

#[test]
fn starmap_mounts_each_command_of_crumbkit_at_its_fixed_path() {
    crumbkit_test::check_mounts(&Cli::command(), &TOOL);
}
