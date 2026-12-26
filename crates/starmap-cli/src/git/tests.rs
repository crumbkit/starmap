#![expect(
    clippy::disallowed_methods,
    reason = "BASE-5: these tests use the file system, the clock or sockets themselves, as the rule lets a test do"
)]

use std::path::Path;

use super::*;

#[test]
fn a_tree_entry_reads_its_mode_id_and_size() {
    let listed = b"100644 blob 3b18e512dba79e4c8300dd08aeb37f8e728b8dad     412\tstarmap.toml\0";
    assert_eq!(
        tree_entry(listed),
        Some(TreeEntry {
            mode: "100644",
            id: "3b18e512dba79e4c8300dd08aeb37f8e728b8dad",
            size: Some(412),
        })
    );
}

#[test]
fn a_tree_entry_of_a_directory_has_no_size() {
    let listed = b"040000 tree 4b825dc642cb6eb9a060e54bf8d69288fbee4904       -\tstarmap.toml\0";
    let entry = tree_entry(listed).unwrap();
    assert_eq!((entry.mode, entry.size), ("040000", None));
}

#[test]
fn an_empty_listing_has_no_tree_entry() {
    assert_eq!(tree_entry(b""), None);
}

#[test]
fn a_revision_that_starts_with_a_dash_names_no_commit_and_git_never_runs() {
    let missing = Path::new("/a/directory/that/does/not/exist");
    let result = read_at(missing, "--output=/tmp/x", "starmap.toml");
    assert!(matches!(result, Err(GitError::NotFound)), "{result:?}");
}

#[test]
fn a_git_run_that_prints_more_than_its_limit_fails_and_says_so() {
    // git may exit before the run notices the limit, or be stopped first;
    // either way the run fails with the same message.
    let deadline = Instant::now() + DEADLINE;
    let error = git(Path::new("."), &["--version"], 1, deadline).unwrap_err();
    assert_eq!(error.to_string(), "git printed more than 1 bytes");
}

#[test]
fn a_run_that_passed_its_limit_fails_whatever_its_status() {
    let over = crumbkit_process::GitError::OverLimit {
        limit: 1,
        stderr: Vec::new(),
    };
    let error = ran(Err(over)).unwrap_err();
    assert_eq!(error.to_string(), "git printed more than 1 bytes");
}

#[test]
fn a_run_that_timed_out_reports_the_timeout() {
    let error = ran(Err(crumbkit_process::GitError::TimedOut {
        stderr: Vec::new(),
    }))
    .unwrap_err();
    assert_eq!(error.to_string(), "git did not finish within 30 seconds");
}

#[test]
fn a_run_within_its_limit_reports_its_exit_status() {
    let deadline = Instant::now() + DEADLINE;
    assert!(
        git(Path::new("."), &["--version"], SMALL, deadline)
            .unwrap()
            .success
    );
    let missing = [
        "rev-parse",
        "--verify",
        "--quiet",
        "no-such-revision^{commit}",
    ];
    assert!(
        !git(Path::new("."), &missing, SMALL, deadline)
            .unwrap()
            .success
    );
}

#[test]
fn a_git_run_ended_by_a_signal_says_so() {
    // The alias's shell kills git, its parent, with SIGKILL.
    let dies = ["-c", "alias.die=!kill -9 $PPID", "die"];
    let deadline = Instant::now() + DEADLINE;
    let error = git(Path::new("."), &dies, SMALL, deadline).unwrap_err();
    assert_eq!(error.to_string(), "git was ended by a signal");
}

#[test]
fn git_runs_without_lazy_fetching_and_with_every_password_question_failing() {
    let names =
        "$GIT_NO_LAZY_FETCH $GIT_TERMINAL_PROMPT $GIT_ASKPASS $SSH_ASKPASS_REQUIRE $SSH_ASKPASS";
    let alias = format!("alias.vars=!echo \"{names}\"");
    let deadline = Instant::now() + DEADLINE;
    let ran = git(Path::new("."), &["-c", &alias, "vars"], SMALL, deadline).unwrap();
    assert!(ran.success);
    assert_eq!(ran.stdout, b"1 0 false force false\n");
}

#[test]
fn a_git_run_still_going_at_its_deadline_fails_and_says_so() {
    // The alias runs a shell that sleeps, so git is still running when the
    // run first checks the deadline.
    let sleeps = ["-c", "alias.wait=!sleep 5", "wait"];
    let error = git(Path::new("."), &sleeps, SMALL, Instant::now()).unwrap_err();
    assert_eq!(error.to_string(), "git did not finish within 30 seconds");
}
