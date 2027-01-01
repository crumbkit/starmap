//! End-to-end tests of `starmap diff`. Each test builds a git repository in
//! a temporary directory, commits a starmap.toml there, changes the file in
//! the working tree and runs the built binary with a cleared environment.

#![cfg(test)]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

use std::fs;
use std::path::Path;

use snapbox::cmd::{Command, OutputAssert};
use snapbox::file;
use tempfile::TempDir;

/// The spec that the repository commits on `main`.
const WAS: &str = r#"
[variables.SHELF_DEBUG]
purpose = "Logs each catalogue query."
type = "boolean"
unset = { default = "false" }
show = "shown"
source = "setting"

[variables.SHELF_PAGE_SIZE]
purpose = "How many books one page of a listing holds."
type = { integer = { min = 1, max = 50 } }
unset = { default = "20" }
show = "shown"
source = "setting"

[variables.SHELF_PORT]
purpose = "The port the api process listens on."
type = "port"
unset = { default = "8080" }
show = "shown"
source = "setting"

[variables.SHELF_VERBOSE]
purpose = "How much shelf logs."
type = { enumeration = ["quiet", "loud"] }
unset = "optional"
show = "shown"
source = "setting"
"#;

/// The spec in the working tree, which adds, changes and removes one
/// variable each and keeps `SHELF_DEBUG` as it was.
const NOW: &str = r#"
[variables.SHELF_DEBUG]
purpose = "Logs each catalogue query."
type = "boolean"
unset = { default = "false" }
show = "shown"
source = "setting"

[variables.SHELF_MIRROR_TOKEN]
purpose = "The token shelf sends to the catalogue mirror."
type = "string"
unset = "optional"
show = "withheld"
source = "secret"

[variables.SHELF_PAGE_SIZE]
purpose = "How many books one page of a listing holds."
type = { integer = { min = 1, max = 100 } }
unset = { default = "20" }
show = "shown"
source = "setting"

[variables.SHELF_PORT]
purpose = "The port the api process listens on."
type = "port"
unset = "required"
show = "shown"
source = "setting"
"#;

/// Returns the search path of the process that runs the tests, which the
/// binary needs to find git.
fn path() -> std::ffi::OsString {
    std::env::var_os("PATH").unwrap_or_default()
}

/// Returns `program` with `args` in `dir`, with a cleared environment
/// that holds only the search path, and stops git from reading any
/// repository above `dir` or any configuration of the person who runs the
/// tests.
fn command(program: &str, dir: &Path, args: &[&str]) -> Command {
    Command::new(program)
        .args(args)
        .current_dir(dir)
        .env_clear()
        .env("PATH", path())
        .env("GIT_CEILING_DIRECTORIES", dir.parent().unwrap())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", dir.join("no-gitconfig"))
        .env("XDG_STATE_HOME", dir.join("state"))
}

/// Runs the built `starmap` binary with `args` in `dir`.
fn starmap(dir: &Path, args: &[&str]) -> OutputAssert {
    command(env!("CARGO_BIN_EXE_starmap"), dir, args).assert()
}

/// Runs git with `args` in `dir`, and asserts that it succeeds.
fn git(dir: &Path, args: &[&str]) {
    command("git", dir, args).assert().success();
}

/// Commits everything in the working tree of the repository at `dir`.
fn commit(dir: &Path) {
    git(dir, &["add", "."]);
    git(
        dir,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "--quiet",
            "--message",
            "First",
        ],
    );
}

/// Returns an empty repository whose branch is `main`.
fn empty_repository() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "--quiet", "--initial-branch", "main"]);
    dir
}

/// Returns a repository whose branch `main` has one commit that holds
/// `committed` as starmap.toml, or holds a README without a spec when
/// `committed` is `None`. The working tree's starmap.toml is [`NOW`].
fn repository(committed: Option<&str>) -> TempDir {
    let dir = empty_repository();
    let path = dir.path();
    match committed {
        Some(text) => fs::write(path.join("starmap.toml"), text).unwrap(),
        None => fs::write(path.join("README"), "shelf\n").unwrap(),
    }
    commit(path);
    fs::write(path.join("starmap.toml"), NOW).unwrap();
    dir
}

#[test]
fn diff_lists_each_variable_that_was_added_changed_or_removed() {
    let dir = repository(Some(WAS));
    starmap(dir.path(), &["diff", "main"])
        .success()
        .stdout_eq(file!["../golden/diff/starmap-diff.txt"])
        .stderr_eq(file!["../golden/diff/starmap-diff.stderr"]);
}

#[test]
fn diff_prints_each_change_as_json() {
    let dir = repository(Some(WAS));
    starmap(dir.path(), &["diff", "main", "--json"])
        .success()
        .stdout_eq(file!["../golden/diff/starmap-diff-json.json"]);
}

#[test]
fn diff_exits_with_success_when_nothing_changed() {
    let dir = repository(Some(NOW));
    starmap(dir.path(), &["diff", "main"])
        .success()
        .stdout_eq(file!["../golden/diff/starmap-diff-same.txt"])
        .stderr_eq(file!["../golden/diff/starmap-diff-same.stderr"]);
}

#[test]
fn every_variable_counts_as_added_when_the_revision_has_no_spec() {
    let dir = repository(None);
    starmap(dir.path(), &["diff", "main"])
        .success()
        .stdout_eq(file!["../golden/diff/starmap-diff-no-spec.txt"])
        .stderr_eq(file!["../golden/diff/starmap-diff-no-spec.stderr"]);
}

#[test]
fn a_revision_that_does_not_exist_is_a_failure() {
    let dir = repository(Some(WAS));
    starmap(dir.path(), &["diff", "no-such-branch"])
        .code(1)
        .stdout_eq("")
        .stderr_eq(file!["../golden/diff/starmap-diff-not-found.stderr"]);
}

#[test]
fn diff_outside_a_git_repository_is_a_failure() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("starmap.toml"), NOW).unwrap();
    starmap(dir.path(), &["diff", "main"])
        .code(1)
        .stdout_eq("")
        .stderr_eq(file!["../golden/diff/starmap-diff-no-repository.stderr"]);
}

#[test]
fn a_result_over_the_output_budget_prints_the_changes_that_fit_and_says_how_many_it_left_out() {
    let dir = repository(Some(WAS));
    command(env!("CARGO_BIN_EXE_starmap"), dir.path(), &["diff", "main"])
        .env("STARMAP_OUTPUT_BUDGET", "200")
        .assert()
        .success()
        .stdout_eq(file!["../golden/diff/starmap-diff-over-budget.txt"])
        .stderr_eq(file!["../golden/diff/starmap-diff-over-budget.stderr"]);
}

#[test]
fn diff_compares_a_spec_in_a_subdirectory_with_the_same_path_at_the_revision() {
    let dir = empty_repository();
    let sub = dir.path().join("sub");
    fs::create_dir(&sub).unwrap();
    fs::write(sub.join("starmap.toml"), WAS).unwrap();
    commit(dir.path());
    fs::write(sub.join("starmap.toml"), NOW).unwrap();
    starmap(dir.path(), &["diff", "main", "--spec", "sub/starmap.toml"])
        .success()
        .stdout_eq(file!["../golden/diff/starmap-diff-sub.txt"])
        .stderr_eq(file!["../golden/diff/starmap-diff-sub.stderr"]);
}

#[test]
fn a_directory_at_the_spec_path_of_the_revision_is_unreadable() {
    let dir = empty_repository();
    fs::create_dir(dir.path().join("starmap.toml")).unwrap();
    fs::write(dir.path().join("starmap.toml/README"), "shelf\n").unwrap();
    commit(dir.path());
    fs::remove_dir_all(dir.path().join("starmap.toml")).unwrap();
    fs::write(dir.path().join("starmap.toml"), NOW).unwrap();
    starmap(dir.path(), &["diff", "main"])
        .code(1)
        .stdout_eq("")
        .stderr_eq(file!["../golden/diff/starmap-diff-directory.stderr"]);
}

#[cfg(unix)]
#[test]
fn a_symlink_at_the_spec_path_of_the_revision_is_unreadable() {
    let dir = empty_repository();
    fs::write(dir.path().join("other.toml"), WAS).unwrap();
    std::os::unix::fs::symlink("other.toml", dir.path().join("starmap.toml")).unwrap();
    commit(dir.path());
    fs::remove_file(dir.path().join("starmap.toml")).unwrap();
    fs::write(dir.path().join("starmap.toml"), NOW).unwrap();
    starmap(dir.path(), &["diff", "main"])
        .code(1)
        .stdout_eq("")
        .stderr_eq(file!["../golden/diff/starmap-diff-symlink.stderr"]);
}

#[test]
fn a_revision_that_starts_with_a_dash_names_no_revision() {
    let dir = repository(Some(WAS));
    starmap(dir.path(), &["diff", "--", "--output=out"])
        .code(1)
        .stdout_eq("")
        .stderr_eq(file!["../golden/diff/starmap-diff-dash.stderr"]);
    assert!(!dir.path().join("out").exists());
}

#[test]
fn an_empty_revision_is_refused() {
    let dir = repository(Some(WAS));
    starmap(dir.path(), &["diff", ""])
        .code(2)
        .stdout_eq("")
        .stderr_eq(file!["../golden/diff/starmap-diff-empty.stderr"]);
}

/// Returns a spec that declares `count` settings, `SHELF_EXTRA_01` and on.
fn many(count: usize) -> String {
    (1..=count)
        .map(|n| {
            format!(
                "[variables.SHELF_EXTRA_{n:02}]\npurpose = \"One more setting.\"\ntype = \"string\"\nunset = \"optional\"\nshow = \"shown\"\nsource = \"setting\"\n\n"
            )
        })
        .collect()
}

/// Returns a repository whose `main` commits [`WAS`] and whose working
/// tree holds [`NOW`] and 26 more settings, so diff finds 30 changes.
fn long_repository() -> TempDir {
    let dir = repository(Some(WAS));
    fs::write(
        dir.path().join("starmap.toml"),
        format!("{NOW}\n{}", many(26)),
    )
    .unwrap();
    dir
}

#[test]
fn a_long_diff_prints_the_removed_and_changed_variables_first_and_ends_with_the_count_line() {
    let dir = long_repository();
    starmap(dir.path(), &["diff", "main"])
        .success()
        .stdout_eq(file!["../golden/diff/starmap-diff-long.txt"])
        .stderr_eq(file!["../golden/diff/starmap-diff-long.stderr"]);
}

#[test]
fn diff_with_all_prints_every_change_and_no_count_line() {
    let dir = long_repository();
    let output = command(
        env!("CARGO_BIN_EXE_starmap"),
        dir.path(),
        &["diff", "main", "--all"],
    )
    .output()
    .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    // The summary line, the header and one row for each of the 30 changes.
    assert_eq!(stdout.lines().count(), 32, "{stdout}");
    assert_eq!(String::from_utf8(output.stderr).unwrap(), "");
}

#[test]
fn diff_as_json_prints_every_change_with_the_counts_of_each_kind() {
    let dir = long_repository();
    let output = command(
        env!("CARGO_BIN_EXE_starmap"),
        dir.path(),
        &["diff", "main", "--json"],
    )
    .output()
    .unwrap();
    let document: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["schema"], "starmap/diff/v2");
    assert_eq!(document["data"].as_array().unwrap().len(), 30);
    assert_eq!(document["total"], 30);
    assert_eq!(document["truncated"], false);
    assert_eq!(
        document["summary"],
        serde_json::json!({"removed": 1, "changed": 2, "added": 27})
    );
}

#[test]
fn a_typed_limit_prints_that_many_changes_and_the_count_line_counts_every_one() {
    let dir = long_repository();
    let output = command(
        env!("CARGO_BIN_EXE_starmap"),
        dir.path(),
        &["diff", "main", "--limit", "25"],
    )
    .output()
    .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    // The summary line, the header and the 25 changes that --limit asks for.
    assert_eq!(stdout.lines().count(), 27, "{stdout}");
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "25 of 30 changes; `starmap diff main --all` prints every one\n"
    );
}

#[test]
fn a_typed_limit_that_equals_the_default_prints_more_changes_than_fit_one_screen() {
    let dir = long_repository();
    for limit in [&["--limit", "1000"][..], &["--limit=1000"]] {
        let output = command(
            env!("CARGO_BIN_EXE_starmap"),
            dir.path(),
            &[&["diff", "main"], limit].concat(),
        )
        .output()
        .unwrap();
        assert!(output.status.success());
        let stdout = String::from_utf8(output.stdout).unwrap();
        // The summary line, the header and one row for each of the 30 changes.
        assert_eq!(stdout.lines().count(), 32, "{limit:?}: {stdout}");
        assert_eq!(String::from_utf8(output.stderr).unwrap(), "");
    }
}
