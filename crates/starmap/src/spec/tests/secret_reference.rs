//! Tests for the problems of a secret's `one-password` reference. A
//! reference names a vault, an item and a field, so a problem names the
//! field, its line and what is wrong, and never quotes the reference.

use super::{name, one, secret, spec};
use crate::{SecretRef, Source, Spec, SpecProblemKind};

/// The dotted path of the reference in a spec that [`secret`] builds.
const FIELD: &str = "`variables.SHELF_X.bind.one-password`";

/// The line of the bind in a spec that [`secret`] builds.
const LINE: &str = "on line 7";

/// Each malformed reference as TOML text, a name of a vault or item it
/// holds, and the words of the problem its message names.
const MALFORMED: [(&str, &str, &str); 5] = [
    (
        "\"acme-vault/harness-client/password\"",
        "harness-client",
        "does not start with op://",
    ),
    (
        "\"op://acme-vault/harness-client\"",
        "harness-client",
        "has 2 parts after op://",
    ),
    (
        "\"op://acme-vault/harness-client/login/extra/password\"",
        "harness-client",
        "has 5 parts after op://",
    ),
    (
        "\"op://acme-vault//password\"",
        "acme-vault",
        "has an empty part",
    ),
    (
        "\"op://acme-vault/harness\\tclient/password\"",
        "acme-vault",
        "has a control character",
    ),
];

/// Returns the one problem of `text`, which does not parse, as its kind
/// and its message.
fn problem(text: &str) -> (SpecProblemKind, String) {
    let error = Spec::parse(text).unwrap_err();
    let [problem] = error.problems() else {
        panic!("expected one problem, found {error}");
    };
    (problem.kind(), problem.to_string())
}

/// Returns the reference of the bind of `SHELF_X` in `text`, a valid spec.
fn reference(text: &str) -> String {
    let parsed = spec(text);
    let Some(Source::Secret { bind: Some(bind) }) = parsed
        .variable(&name("SHELF_X"))
        .map(crate::Variable::source)
    else {
        panic!("SHELF_X has no bind");
    };
    let SecretRef::OnePassword(reference) = bind.reference();
    reference.as_str().to_owned()
}

#[test]
fn a_malformed_reference_names_its_field_line_and_problem_without_quoting_it() {
    for (value, part, says) in MALFORMED {
        let text = secret(&format!("{{ one-password = {value} }}"));

        let (kind, message) = problem(&text);

        assert_eq!(kind, SpecProblemKind::BadValue, "{message}");
        assert!(!message.contains(part), "{message}");
        assert!(message.contains(FIELD), "{message}");
        assert!(message.contains(LINE), "{message}");
        assert!(message.contains(says), "{message}");
    }
}

#[test]
fn a_well_formed_reference_of_three_or_four_parts_parses() {
    for value in [
        "op://acme-vault/harness-client/password",
        "op://acme-vault/harness-client/login/password",
        "op://acme vault/harness client/pass word",
    ] {
        let text = secret(&format!("{{ one-password = \"{value}\" }}"));

        assert_eq!(reference(&text), value);
    }
}

#[test]
fn a_reference_that_ends_in_a_guess_mark_names_its_field_and_line_without_quoting_it() {
    let text = secret("{ one-password = \"op://acme-vault/harness-client/password?\" }");

    let (kind, message) = problem(&text);

    assert_eq!(kind, SpecProblemKind::Guess, "{message}");
    assert!(!message.contains("harness-client"), "{message}");
    assert!(message.contains(FIELD), "{message}");
    assert!(message.contains(LINE), "{message}");
    assert!(message.contains("starmap init"), "{message}");
}

#[test]
fn a_path_bind_that_ends_in_a_guess_mark_still_quotes_its_template() {
    let text = one(
        "purpose = \"A file.\"\ntype = \"path\"\nunset = \"optional\"\nshow = \"shown\"\n\
         source = \"setting\"\nbind = { path = \"{workspace}/books.db?\" }",
    );

    let (kind, message) = problem(&text);

    assert_eq!(kind, SpecProblemKind::Guess, "{message}");
    assert!(message.contains("{workspace}/books.db?"), "{message}");
}

#[test]
fn a_setting_with_a_well_formed_reference_names_the_mismatch_without_quoting_it() {
    let text = one(
        "purpose = \"A token.\"\ntype = \"string\"\nunset = \"required\"\nshow = \"withheld\"\n\
         source = \"setting\"\nbind = { one-password = \"op://acme-vault/harness-client/password\" }",
    );

    let (kind, message) = problem(&text);

    assert_eq!(kind, SpecProblemKind::BindMismatch, "{message}");
    assert!(!message.contains("harness-client"), "{message}");
}

#[test]
fn a_spec_error_lists_the_span_of_each_secret_reference_it_read() {
    let malformed = "op://acme-vault/harness-client";
    let valid = "op://acme-vault/harness-client/password";
    let text = format!(
        "{}\n[variables.SHELF_Y]\npurpose = \"A token.\"\ntype = \"string\"\n\
         unset = \"required\"\nshow = \"withheld\"\nsource = \"secret\"\n\
         bind = {{ one-password = \"{valid}\", cache = \"no\" }}\n",
        secret(&format!("{{ one-password = \"{malformed}\" }}"))
    );

    let error = Spec::parse(&text).unwrap_err();

    let quoted: Vec<&str> = error
        .reference_spans()
        .iter()
        .map(|span| &text[span.clone()])
        .collect();
    assert_eq!(quoted, [format!("\"{malformed}\""), format!("\"{valid}\"")]);
}

#[test]
fn a_spec_error_without_a_secret_bind_lists_no_reference_span() {
    let text = one(
        "purpose = \"A file.\"\ntype = \"path\"\nunset = \"optional\"\nshow = \"shown\"\n\
         source = \"settting\"\nbind = { path = \"{workspace}/books.db\" }",
    );

    let error = Spec::parse(&text).unwrap_err();

    assert!(error.reference_spans().is_empty());
}

/// Returns the text of each reference span of `text`, which does not parse.
fn spans(text: &str) -> Vec<String> {
    Spec::parse(text)
        .unwrap_err()
        .reference_spans()
        .iter()
        .map(|span| text[span.clone()].to_owned())
        .collect()
}

#[test]
fn a_bind_that_is_not_a_table_lists_its_value_as_a_reference_span() {
    let text = secret("\"op://acme-vault/harness-client/password\"");

    assert_eq!(
        spans(&text),
        ["\"op://acme-vault/harness-client/password\""]
    );
}

#[test]
fn a_bind_that_names_two_kinds_lists_its_one_password_value_as_a_reference_span() {
    let text =
        secret("{ one-password = \"op://acme-vault/harness-client/password\", path = \"x\" }");

    assert_eq!(
        spans(&text),
        ["\"op://acme-vault/harness-client/password\""]
    );
}

#[test]
fn a_one_password_value_that_is_not_text_is_listed_as_a_reference_span() {
    let text = secret("{ one-password = [\"op://acme-vault/harness-client/password\"] }");

    assert_eq!(
        spans(&text),
        ["[\"op://acme-vault/harness-client/password\"]"]
    );
}

#[test]
fn a_bind_that_names_two_kinds_without_one_password_lists_no_reference_span() {
    let text = one(
        "purpose = \"A file.\"\ntype = \"path\"\nunset = \"optional\"\nshow = \"shown\"\n\
         source = \"setting\"\nbind = { path = \"{workspace}/books.db\", provided = \"a/b\" }",
    );

    assert!(spans(&text).is_empty());
}
