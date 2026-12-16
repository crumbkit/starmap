//! Tests of which failures of `op` end a resolution's remaining reads.
//! Every run of `op` can show the person a 1Password prompt, so each test
//! counts how often its fake `op` ran.

#![expect(
    clippy::panic,
    reason = "a helper that meets a broken fixture fails the test"
)]

use std::time::Instant;

use starmap_resolve::{Resolution, ResolveProblem, SecretError};

use super::PATIENT;
use super::batch::{Fake, THREE, bound, failures, spec};

/// Three references that a template cannot hold, so each is read with its
/// own `op read`.
const SPACED: [(&str, &str); 3] = [
    ("SHELF_A", "op://Personal/shelf mirror/alpha"),
    ("SHELF_B", "op://Personal/shelf mirror/beta"),
    ("SHELF_C", "op://Personal/shelf mirror/gamma"),
];

/// Returns the shell text of a fake that prints each of `lines` on standard
/// error and fails. No line may hold a single quote.
fn failing(lines: &[&str]) -> String {
    let mut script = String::new();
    for line in lines {
        assert!(!line.contains('\''), "{line}");
        script.push_str(&format!("printf '%s\\n' '{line}' >&2\n"));
    }
    script.push_str("exit 1");
    script
}

/// Returns a batch failure that leaves each reference to its own `op read`.
fn batch_not_found() -> String {
    r#"echo '[ERROR] "shelf-tls" isn'"'"'t an item in the "Personal" vault.' >&2; exit 1"#
        .to_owned()
}

/// Returns the message of each failure of `resolution`, every one of which
/// must be a failure of the program.
fn messages(resolution: &Resolution) -> Vec<String> {
    resolution
        .failures
        .iter()
        .map(|failure| match &failure.problem {
            ResolveProblem::Secret(SecretError::Program(error)) => error.to_string(),
            other => panic!("{}: {other:?}", failure.name),
        })
        .collect()
}

/// Standard error that holds a refusal which starmap cannot read as the
/// whole failure: the test's name, the lines and the line of the refusal.
fn unclear() -> Vec<(&'static str, Vec<&'static str>, &'static str)> {
    let dismissed = "[ERROR] 2026/12/16 10:00:00 authorization prompt dismissed, please try again";
    let signed_out = "[ERROR] 2026/12/16 10:00:00 You are not currently signed in.";
    let mut many = vec![dismissed];
    many.extend(["op-wrapper: a line of its log"; 200]);
    let mut cases = vec![
        (
            "one-after",
            vec![dismissed, "op-wrapper: op exited with 1"],
            dismissed,
        ),
        ("many-after", many, dismissed),
        (
            "signed-out-after",
            vec![signed_out, "op-wrapper: op exited with 1"],
            signed_out,
        ),
        (
            "between",
            vec!["op-wrapper: starting op", dismissed, "", "op-wrapper: done"],
            dismissed,
        ),
    ];
    for (test, line) in [
        ("reworded", "authorization prompt dismissed by the person"),
        ("reworded-active", "The user DISMISSED the prompt"),
        ("not-signed-in", "account is not signed in"),
        ("signed-out", "the account was signed out"),
        (
            "expired",
            "session expired, sign in to create a new session",
        ),
    ] {
        cases.push((test, vec![line], line));
    }
    cases
}

#[test]
fn an_unclear_refusal_of_an_op_read_ends_the_remaining_reads_and_shows_op_s_lines() {
    for (batch, variables, before) in [
        ("single", SPACED, &[][..]),
        ("after-batch", THREE, &["inject"][..]),
    ] {
        for (test, lines, refusal) in unclear() {
            let fake = Fake::new(
                &format!("stop-{batch}-{test}"),
                &batch_not_found(),
                &failing(&lines),
            );
            let resolution = fake.resolve(&spec(&variables), Instant::now() + PATIENT);

            assert_eq!(fake.runs(), [before, &["read"]].concat(), "{batch} {test}");
            let messages = messages(&resolution);
            let [first, rest @ ..] = messages.as_slice() else {
                panic!("{batch} {test}: no failure");
            };
            assert_eq!(rest.len(), 2, "{batch} {test}");
            assert!(first.starts_with("op read exited with"), "{first}");
            assert!(first.ends_with(lines[lines.len() - 1]), "{first}");
            for message in rest {
                assert_eq!(
                    *message,
                    format!(
                        "starmap did not run op for this secret, because an earlier run of op \
                         failed and printed: {refusal}"
                    ),
                    "{batch} {test}"
                );
            }
        }
    }
}

#[test]
fn an_unclear_refusal_of_a_batch_ends_the_reads_that_the_batch_left_out() {
    for (test, lines, _) in unclear() {
        let fake = Fake::new(&format!("stop-batch-{test}"), &failing(&lines), "{read}");
        let mut variables = THREE.to_vec();
        variables.extend(SPACED);
        let resolution = fake.resolve(&spec(&variables), Instant::now() + PATIENT);

        assert_eq!(fake.runs(), ["inject"], "{test}");
        assert_eq!(messages(&resolution).len(), 6, "{test}");
    }
}

#[test]
fn a_refusal_before_a_not_found_line_ends_the_reads_of_a_batch() {
    let fake = Fake::new(
        "stop-batch-refusal-then-not-found",
        &format!(
            "echo 'authorization prompt dismissed' >&2; {}",
            batch_not_found()
        ),
        "{read}",
    );
    let resolution = fake.resolve(&spec(&THREE), Instant::now() + PATIENT);

    assert_eq!(fake.runs(), ["inject"]);
    for message in messages(&resolution) {
        assert!(
            message.ends_with("printed: authorization prompt dismissed"),
            "{message}"
        );
    }
}

#[test]
fn a_whole_refusal_after_another_line_keeps_its_class_for_every_reference() {
    for (test, line, problem) in [
        ("denied", "authorization prompt dismissed", "Secret(Denied)"),
        (
            "locked",
            "You are not currently signed in.",
            "Secret(Locked)",
        ),
    ] {
        let fake = Fake::new(
            &format!("stop-whole-{test}"),
            "{inject}",
            &failing(&["op-wrapper: starting op", line]),
        );
        let resolution = fake.resolve(&spec(&SPACED), Instant::now() + PATIENT);

        assert_eq!(fake.runs(), ["read"], "{test}");
        let failed = failures(&resolution);
        assert_eq!(failed.len(), 3, "{failed:?}");
        assert!(
            failed.iter().all(|(_, shown)| shown == problem),
            "{failed:?}"
        );
    }
}

#[test]
fn an_ordinary_failure_leaves_the_other_references_to_be_read() {
    let fake = Fake::new(
        "stop-ordinary",
        "{inject}",
        r#"case "$4" in
*/alpha) echo '[ERROR] error initializing client: connection reset' >&2; exit 1 ;;
esac
{read}"#,
    );
    let resolution = fake.resolve(&spec(&SPACED), Instant::now() + PATIENT);

    assert_eq!(fake.runs(), ["read", "read", "read"]);
    let messages = messages(&resolution);
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(
        messages[0].ends_with("error initializing client: connection reset"),
        "{messages:?}"
    );
    assert_eq!(bound(&resolution, "SHELF_B"), fake.value("beta"));
    assert_eq!(bound(&resolution, "SHELF_C"), fake.value("gamma"));
}

#[test]
fn another_failure_on_a_name_that_holds_a_refusal_keeps_its_reason_and_ends_the_reads() {
    let variables = [
        ("SHELF_A", "op://Personal/prompt dismissed/alpha"),
        SPACED[1],
        SPACED[2],
    ];
    let fake = Fake::new(
        "stop-named-other",
        "{inject}",
        r#"echo "[ERROR] could not read secret '$4': connection reset" >&2; exit 1"#,
    );
    let resolution = fake.resolve(&spec(&variables), Instant::now() + PATIENT);

    assert_eq!(fake.runs(), ["read"]);
    let messages = messages(&resolution);
    assert_eq!(messages.len(), 3);
    for message in messages {
        assert!(
            message.ends_with("could not read secret '(a reference)': connection reset"),
            "{message}"
        );
    }
}

#[test]
fn a_missing_item_whose_name_holds_a_refusal_reads_as_not_found_and_ends_no_read() {
    // op's whole not-found sentence says which failure it is, so the words
    // in the name leave no doubt, in a batch and in an op read.
    let missing = r#"printf '%s\n' '[ERROR] "dismissed" isn'"'"'t an item in the "Personal" vault.' >&2; exit 1"#;
    let fake = Fake::new(
        "stop-named-missing",
        missing,
        &format!("case \"$4\" in\n*/dismissed/*) {missing} ;;\nesac\n{{read}}"),
    );
    let variables = [
        ("SHELF_A", "op://Personal/dismissed/alpha"),
        ("SHELF_B", "op://Personal/shelf/beta"),
        SPACED[2],
    ];
    let resolution = fake.resolve(&spec(&variables), Instant::now() + PATIENT);

    assert_eq!(fake.runs(), ["inject", "read", "read", "read"]);
    assert_eq!(
        failures(&resolution),
        [("SHELF_A".to_owned(), "Secret(NotFound)".to_owned())]
    );
    assert_eq!(bound(&resolution, "SHELF_B"), fake.value("beta"));
    assert_eq!(bound(&resolution, "SHELF_C"), fake.value("gamma"));
}
