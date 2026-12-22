//! End-to-end tests of how `starmap check` reports a `starmap.toml` that it
//! cannot read or parse. Each test runs the built binary with a cleared
//! environment and a state directory of its own.

#![cfg(test)]
#![expect(
    clippy::disallowed_methods,
    reason = "BASE-5: these tests use the file system, the clock or sockets themselves, as the rule lets a test do"
)]

use std::fs;
use std::path::Path;

use serde_json::Value;
use snapbox::cmd::{Command, OutputAssert};
use snapbox::file;
use starmap::Spec;

/// The directory that holds a `starmap.toml` fixture for each kind of spec
/// problem, relative to this package.
const SPEC_FIXTURES: &str = "../starmap/tests/spec";

/// Runs the built `starmap` binary with `args` in `dir`, with a cleared
/// environment and its state under `state`.
fn starmap(dir: impl AsRef<Path>, state: &Path, args: &[&str]) -> OutputAssert {
    Command::new(env!("CARGO_BIN_EXE_starmap"))
        .args(args)
        .current_dir(dir)
        .env_clear()
        .env("XDG_STATE_HOME", state)
        .assert()
}

/// Returns the code of the failure document that `output` holds.
fn code(output: &[u8]) -> String {
    let document: Value = serde_json::from_slice(output).unwrap();
    document["code"].as_str().unwrap().to_owned()
}

#[test]
fn a_file_with_two_guesses_prints_one_failure_that_counts_them_and_points_at_the_first() {
    let state = tempfile::tempdir().unwrap();
    starmap(
        SPEC_FIXTURES,
        state.path(),
        &["check", "--spec", "guess.toml"],
    )
    .code(1)
    .stdout_eq("")
    .stderr_eq(file!["golden/check-guess.stderr"]);
}

#[test]
fn a_file_with_one_problem_states_it_on_the_error_line_and_labels_it_here() {
    let state = tempfile::tempdir().unwrap();
    starmap(
        SPEC_FIXTURES,
        state.path(),
        &["check", "--spec", "bad_default.toml"],
    )
    .code(1)
    .stdout_eq("")
    .stderr_eq(file!["golden/check-bad-default.stderr"]);
}

#[test]
fn a_file_with_two_guesses_lists_both_problems_in_json() {
    let state = tempfile::tempdir().unwrap();
    starmap(
        SPEC_FIXTURES,
        state.path(),
        &["check", "--spec", "guess.toml", "--json"],
    )
    .code(1)
    .stdout_eq(file!["golden/check-guess-json.json"]);
}

#[test]
fn a_file_over_256_kib_fails_as_too_large_without_being_parsed() {
    let dir = tempfile::tempdir().unwrap();
    let mut text = "#".repeat(Spec::MAX_BYTES);
    text.push_str("\n[variables.NOT TOML");
    fs::write(dir.path().join("starmap.toml"), text).unwrap();
    let run = starmap(dir.path(), dir.path(), &["check", "--json"]).code(1);
    let json = &run.get_output().stdout;
    assert_eq!(code(json), "starmap::spec::too_large");
    assert!(
        json.len() < 1000,
        "the JSON failure has {} bytes",
        json.len()
    );
    // A parsed file would carry an excerpt of its text, so a short failure
    // shows that the file was refused before parsing.
    let run = starmap(dir.path(), dir.path(), &["check"]).code(1);
    let stderr = &run.get_output().stderr;
    assert!(stderr.len() < 500, "the failure has {} bytes", stderr.len());
}

#[test]
fn a_file_of_exactly_256_kib_is_read_and_parsed() {
    let dir = tempfile::tempdir().unwrap();
    let mut text = "#".repeat(Spec::MAX_BYTES - 1);
    text.push('\n');
    fs::write(dir.path().join("starmap.toml"), text).unwrap();
    starmap(dir.path(), dir.path(), &["check"])
        .success()
        .stdout_eq("starmap.toml declares 0 variables, and src reads none of them.\n");
}

#[test]
fn a_file_that_is_not_utf8_fails_as_a_syntax_problem() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("starmap.toml"), b"purpose = \"\xff\"\n").unwrap();
    let run = starmap(dir.path(), dir.path(), &["check", "--json"]).code(1);
    assert_eq!(code(&run.get_output().stdout), "starmap::spec::syntax");
}

#[test]
fn a_checkout_without_starmap_toml_fails_as_not_found() {
    let dir = tempfile::tempdir().unwrap();
    starmap(dir.path(), dir.path(), &["check"])
        .code(1)
        .stderr_eq(file!["golden/check-not-found.stderr"]);
}

#[test]
fn a_withheld_default_is_never_printed_in_the_failure_or_its_json() {
    let state = tempfile::tempdir().unwrap();
    let text = starmap(
        SPEC_FIXTURES,
        state.path(),
        &["check", "--spec", "withheld_default.toml"],
    )
    .code(1);
    let output = text.get_output();
    let both = [output.stdout.as_slice(), output.stderr.as_slice()].concat();
    let both = String::from_utf8_lossy(&both);
    assert!(both.contains("starmap::spec::withheld_default"), "{both}");
    assert!(!both.contains("shelf-signing-key"), "{both}");

    let json = starmap(
        SPEC_FIXTURES,
        state.path(),
        &["check", "--spec", "withheld_default.toml", "--json"],
    )
    .code(1);
    let json = String::from_utf8_lossy(&json.get_output().stdout).into_owned();
    assert!(json.contains("starmap::spec::withheld_default"), "{json}");
    assert!(!json.contains("shelf-signing-key"), "{json}");
}

/// Runs `check` on `spec` in a temporary directory and returns its stderr
/// and its `--json` stdout, which must both fail without `secret`.
fn refuses_without_printing(spec: &str, secret: &str) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("starmap.toml"), spec).unwrap();
    let text = starmap(dir.path(), dir.path(), &["check"]).code(1);
    let stderr = String::from_utf8_lossy(&text.get_output().stderr).into_owned();
    assert!(!stderr.contains(secret), "{stderr}");
    let json = starmap(dir.path(), dir.path(), &["check", "--json"]).code(1);
    let stdout = String::from_utf8_lossy(&json.get_output().stdout).into_owned();
    assert!(!stdout.contains(secret), "{stdout}");
}

#[test]
fn a_withheld_default_beside_a_local_rule_is_never_printed() {
    refuses_without_printing(
        "[variables.SHELF_KEY]\npurpose = \"The key.\"\ntype = \"string\"\n\
         unset = { local = \"required\", default = \"hunter2\" }\n\
         show = \"withheld\"\nsource = \"setting\"\n",
        "hunter2",
    );
}

#[test]
fn a_withheld_default_after_another_problem_is_never_printed() {
    refuses_without_printing(
        "[variables.SHELF_A]\npurpose = \"A port.\"\ntype = \"port\"\n\
         unset = { default = \"99999\" }\nshow = \"shown\"\nsource = \"setting\"\n\n\
         [variables.SHELF_KEY]\npurpose = \"The key.\"\ntype = \"string\"\n\
         unset = { default = \"hunter2\" }\nshow = \"withheld\"\nsource = \"setting\"\n",
        "hunter2",
    );
}

/// Returns a `starmap.toml` whose secret `SHELF_TOKEN` has the bind
/// `bind`, and whose setting `SHELF_PORT` has the source `source`.
fn with_secret_bind(bind: &str, source: &str) -> String {
    format!(
        "[variables.SHELF_TOKEN]\npurpose = \"The token.\"\ntype = \"string\"\n\
         unset = \"required\"\nshow = \"withheld\"\nsource = \"secret\"\nbind = {bind}\n\n\
         [variables.SHELF_PORT]\npurpose = \"The port.\"\ntype = \"port\"\n\
         unset = \"required\"\nshow = \"shown\"\nsource = {source}\n"
    )
}

#[test]
fn a_malformed_secret_reference_is_never_printed_in_the_failure_or_its_json() {
    for bind in [
        "{ one-password = \"op://acme-vault/harness-client\" }",
        "{ one-password = \"op://acme-vault/harness-client/password?\" }",
    ] {
        refuses_without_printing(&with_secret_bind(bind, "\"setting\""), "harness-client");
    }
}

#[test]
fn a_secret_reference_beside_another_problem_is_never_printed() {
    refuses_without_printing(
        &with_secret_bind(
            "{ one-password = \"op://acme-vault/harness-client/password\", cache = \"no\" }",
            "\"setting\"",
        ),
        "harness-client",
    );
    let dir = tempfile::tempdir().unwrap();
    let spec = with_secret_bind(
        "{ one-password = \"op://acme-vault/harness-client/password\", cache = \"no\" }",
        "\"setting\"",
    );
    fs::write(dir.path().join("starmap.toml"), spec).unwrap();
    let text = starmap(dir.path(), dir.path(), &["check"]).code(1);
    let stderr = String::from_utf8_lossy(&text.get_output().stderr).into_owned();
    assert!(stderr.contains("cache = \"no\""), "{stderr}");
}

#[test]
fn a_problem_near_a_secret_reference_still_prints_its_excerpt() {
    let dir = tempfile::tempdir().unwrap();
    let spec = with_secret_bind(
        "{ one-password = \"op://acme-vault/harness-client/password\" }",
        "\"settting\"",
    );
    fs::write(dir.path().join("starmap.toml"), spec).unwrap();
    let text = starmap(dir.path(), dir.path(), &["check"]).code(1);
    let stderr = String::from_utf8_lossy(&text.get_output().stderr).into_owned();
    assert!(stderr.contains("source = \"settting\""), "{stderr}");
}

/// Runs `check` on `spec` in a temporary directory and asserts that
/// neither its stderr nor its `--json` stdout holds `secret`, and that its
/// stderr still prints the excerpt line `kept`.
fn masks_and_keeps(spec: &str, secret: &str, kept: &str) {
    refuses_without_printing(spec, secret);
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("starmap.toml"), spec).unwrap();
    let text = starmap(dir.path(), dir.path(), &["check"]).code(1);
    let stderr = String::from_utf8_lossy(&text.get_output().stderr).into_owned();
    assert!(stderr.contains(kept), "{stderr}");
}

#[test]
fn a_bind_that_is_not_a_table_is_never_printed() {
    masks_and_keeps(
        &with_secret_bind("\"op://acme-vault/harness-client/password\"", "\"setting\""),
        "harness-client",
        "source = \"secret\"",
    );
}

#[test]
fn a_bind_that_names_two_kinds_is_never_printed() {
    masks_and_keeps(
        &with_secret_bind(
            "{ one-password = \"op://acme-vault/harness-client/password\", path = \"x\" }",
            "\"setting\"",
        ),
        "harness-client",
        "source = \"secret\"",
    );
}

#[test]
fn a_one_password_value_that_is_not_text_is_never_printed() {
    masks_and_keeps(
        &with_secret_bind(
            "{ one-password = [\"op://acme-vault/harness-client/password\"] }",
            "\"setting\"",
        ),
        "harness-client",
        "source = \"secret\"",
    );
}

#[test]
fn a_syntax_error_on_a_reference_s_line_does_not_print_the_reference() {
    masks_and_keeps(
        &with_secret_bind(
            "{ one-password = \"op://acme-vault\\qharness-client/password\" }",
            "\"setting\"",
        ),
        "harness-client",
        "source = \"secret\"",
    );
}

#[test]
fn a_syntax_error_beside_a_reference_s_line_does_not_print_the_reference() {
    // The bind lacks its closing brace, and the next line starts a table,
    // so the error is labelled on the line after the reference.
    let spec = with_secret_bind(
        "{ one-password = \"op://acme-vault/harness-client/password\"",
        "\"setting\"",
    )
    .replace("\n\n[variables.SHELF_PORT]", "\n[variables.SHELF_PORT]");
    masks_and_keeps(&spec, "harness-client", "[variables.SHELF_PORT]");
}

#[test]
fn a_syntax_error_away_from_any_reference_still_prints_its_line() {
    let spec = with_secret_bind(
        "{ one-password = \"op://acme-vault/harness-client/password\" }",
        "\"setting\"",
    )
    .replace("purpose = \"The port.\"", "purpose = \"The port.");
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("starmap.toml"), spec).unwrap();
    let text = starmap(dir.path(), dir.path(), &["check"]).code(1);
    let stderr = String::from_utf8_lossy(&text.get_output().stderr).into_owned();
    assert!(stderr.contains("purpose = \"The port."), "{stderr}");
    assert!(!stderr.contains("harness-client"), "{stderr}");
}

#[test]
fn a_masked_reference_over_several_lines_keeps_the_line_numbers_of_later_problems() {
    let spec = with_secret_bind(
        "{ one-password = \"\"\"\nop://acme-vault/harness-client\n\"\"\" }",
        "\"settting\"",
    );
    let line = spec
        .lines()
        .position(|line| line == "source = \"settting\"")
        .unwrap()
        + 1;
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("starmap.toml"), &spec).unwrap();
    let json = starmap(dir.path(), dir.path(), &["check", "--json"]).code(1);
    let document: Value = serde_json::from_slice(&json.get_output().stdout).unwrap();
    let lines: Vec<u64> = document["labels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|label| label["line"].as_u64().unwrap())
        .collect();
    let line = u64::try_from(line).unwrap();
    assert!(lines.contains(&line), "{lines:?} lacks {line}: {document}");
    assert!(
        !document.to_string().contains("harness-client"),
        "{document}"
    );
}

#[test]
fn a_literal_reference_that_holds_an_apostrophe_is_never_printed() {
    masks_and_keeps(
        &with_secret_bind(
            "{ one-password = 'op://Acme's vault/harness-client/password' }",
            "\"setting\"",
        ),
        "harness-client",
        "source = \"secret\"",
    );
}

#[test]
fn a_basic_reference_that_holds_an_escaped_quote_is_never_printed() {
    masks_and_keeps(
        &with_secret_bind(
            "{ one-password = \"op://Ops \\\"blue\\\" vault/harness-client/password\\q\" }",
            "\"setting\"",
        ),
        "harness-client",
        "source = \"secret\"",
    );
}

#[test]
fn a_multi_line_literal_reference_beside_a_syntax_error_is_never_printed() {
    let spec = with_secret_bind(
        "{ one-password = '''op://Acme's vault/harness-client/password'''",
        "\"setting\"",
    )
    .replace("\n\n[variables.SHELF_PORT]", "\n[variables.SHELF_PORT]");
    refuses_without_printing(&spec, "harness-client");
}

#[test]
fn a_multi_line_string_without_a_reference_still_prints_the_excerpt() {
    let spec = with_secret_bind(
        "{ one-password = \"op://acme-vault/harness-client/password\" }",
        "\"setting\"",
    )
    .replace(
        "purpose = \"The port.\"",
        "purpose = '''The port.'''\ntype = ",
    );
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("starmap.toml"), spec).unwrap();
    let text = starmap(dir.path(), dir.path(), &["check"]).code(1);
    let stderr = String::from_utf8_lossy(&text.get_output().stderr).into_owned();
    assert!(stderr.contains("purpose = '''The port.'''"), "{stderr}");
    assert!(!stderr.contains("harness-client"), "{stderr}");
}
