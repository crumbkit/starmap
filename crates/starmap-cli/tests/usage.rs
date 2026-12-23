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

/// The variables that each run of the PLANTED test sets, each holding
/// `PLANTED`: two that the spec declares, one that nothing reads, the trace
/// state, a program name that the log refuses because it is not lower case,
/// and a malformed trace parent. The log copies an environment value into a
/// line on purpose only in three fields: `program`, from a valid
/// `STARMAP_PROGRAM`, and `trace` and `parent`, from a valid `TRACEPARENT`.
/// Each value here is invalid for those fields or read by no field, so none
/// may reach the log.
const PLANTED_VARIABLES: [(&str, &str); 6] = [
    ("SHELF_PORT", PLANTED),
    ("SHELF_DEBUG", PLANTED),
    ("STARMAP_TEST_UNRELATED", PLANTED),
    ("TRACESTATE", "vendor=PLANTED"),
    ("STARMAP_PROGRAM", PLANTED),
    ("TRACEPARENT", "00-PLANTED-PLANTED-01"),
];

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
    let spec_joined = format!("--spec={spec}");
    let env_file_joined = format!("--env-file={spec}");
    let set_joined = format!("--set={value}");
    let runs: [(&str, &[&str]); 9] = [
        (EXAMPLE, &["check"]),
        (EXAMPLE, &["check", "--spec", spec]),
        (EXAMPLE, &["check", &spec_joined]),
        (EXAMPLE, &["verify", "--env-file", spec]),
        (EXAMPLE, &["verify", &env_file_joined]),
        (EXAMPLE, &["explain", PLANTED]),
        (EXAMPLE, &["explain", "--spec", spec, "SHELF_PORT"]),
        (
            RUN_FIXTURES,
            &["run", "--no-input", "--set", &value, "--", "/usr/bin/true"],
        ),
        (
            RUN_FIXTURES,
            &["run", "--no-input", &set_joined, "--", "/usr/bin/true"],
        ),
    ];
    for (dir, args) in runs {
        starmap(state.path(), dir)
            .envs(PLANTED_VARIABLES)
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

/// Returns the words of each leaf command of `command` with the long name
/// of each flag of that leaf that takes a value, the global flags such as
/// `--fields` included, in the order of the command tree.
fn value_flags(command: &mut clap::Command) -> Vec<(Vec<String>, String)> {
    fn walk(
        command: &clap::Command,
        path: &mut Vec<String>,
        pairs: &mut Vec<(Vec<String>, String)>,
    ) {
        if command.has_subcommands() {
            for sub in command.get_subcommands() {
                path.push(sub.get_name().to_owned());
                walk(sub, path, pairs);
                path.pop();
            }
            return;
        }
        for arg in command.get_arguments() {
            if let Some(long) = arg.get_long()
                && !arg.is_positional()
                && arg.get_action().takes_values()
            {
                pairs.push((path.clone(), format!("--{long}")));
            }
        }
    }
    command.build();
    let mut pairs = Vec::new();
    walk(command, &mut Vec::new(), &mut pairs);
    pairs
}

/// Copies the folder `from` and everything in it to `to`.
fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

#[test]
fn no_flag_of_any_command_writes_its_planted_value_to_the_log() {
    let pairs = value_flags(&mut Cli::command());
    for (path, flag) in [
        (&["check"][..], "--spec"),
        (&["check"][..], "--fields"),
        (&["run"][..], "--set"),
        (&["self", "figures", "list"][..], "--since"),
        (&["self", "figures", "list"][..], "--log"),
        (&["self", "runs", "list"][..], "--exclude-program"),
        (&["self", "runs", "list"][..], "--limit"),
    ] {
        assert!(
            pairs.iter().any(|(p, f)| p == path && f == flag),
            "{path:?} {flag} is missing from {pairs:?}"
        );
    }
    let state = tempfile::tempdir().unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("example");
    copy_dir(Path::new(EXAMPLE), &dir);
    let home = scratch.path().join("home");
    fs::create_dir(&home).unwrap();
    // Each run sets the flag in its `--flag=value` spelling, in a copy of
    // the example folder and with a home folder of its own, because some
    // commands, such as `init` and `skills install`, write files. A run of
    // `run` gives no program, so parsing refuses it and nothing starts.
    for (path, flag) in &pairs {
        Command::new(env!("CARGO_BIN_EXE_starmap"))
            .current_dir(&dir)
            .env_clear()
            .env("XDG_STATE_HOME", state.path())
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", home.join("config"))
            .env("XDG_DATA_HOME", home.join("data"))
            .envs(PLANTED_VARIABLES)
            .args(path)
            .arg(format!("{flag}={PLANTED}"))
            .output()
            .unwrap();
    }
    let log = fs::read_to_string(log(state.path())).unwrap();
    assert_eq!(log.lines().count(), pairs.len(), "{log}");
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

/// Runs `starmap` with `args` and `--json --full` under `state`, and
/// returns the rows of the document it prints.
fn rows(state: &Path, args: &[&str]) -> Vec<Value> {
    let output = starmap(state, EXAMPLE)
        .args(args)
        .args(["--json", "--full", "--no-input"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    document["data"].as_array().unwrap().clone()
}

#[test]
fn self_figures_list_and_self_runs_list_read_back_the_runs_in_the_log() {
    let state = tempfile::tempdir().unwrap();
    for args in [
        &["check"][..],
        &["check"][..],
        &["explain", "SHELF_THEME"][..],
    ] {
        starmap(state.path(), EXAMPLE).args(args).output().unwrap();
    }
    let figures: Vec<(String, u64)> = rows(state.path(), &["self", "figures", "list"])
        .iter()
        .map(|row| {
            (
                row["command"].as_str().unwrap().to_owned(),
                row["runs"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        figures,
        [("check".to_owned(), 2), ("explain".to_owned(), 1)]
    );
    let runs: Vec<(String, u64)> = rows(state.path(), &["self", "runs", "list", "--all"])
        .iter()
        .take(3)
        .map(|row| {
            (
                row["command"].as_str().unwrap().to_owned(),
                row["exit"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        runs,
        [
            ("check".to_owned(), 0),
            ("check".to_owned(), 0),
            ("explain".to_owned(), 1),
        ]
    );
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
