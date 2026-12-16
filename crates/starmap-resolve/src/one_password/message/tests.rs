//! Tests of which error each line that `op` 2.42.0 can print reads as.
//! The lines follow the message formats in the `op` 2.42.0 binary, with
//! names chosen so that a name holds one of the phrases the classifier
//! looks for. The binary holds no `could not inject '<reference>': `; that
//! context stands for any text that `op` puts before an error.

use super::reported;

/// Returns the name of the error that `message`, printed by `op` after its
/// `[ERROR] <date> <time>` prefix, reads as, or `None` for a message that
/// reads as `op`'s own failure.
fn reads_as(message: &str) -> Option<String> {
    reported(&format!("[ERROR] 2026/12/15 10:00:00 {message}")).map(|error| format!("{error:?}"))
}

/// Asserts that each `(message, error)` pair reads as its error.
fn assert_reads(cases: &[(&str, Option<&str>)]) {
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|&(message, expected)| {
            let actual = reads_as(message);
            (actual.as_deref() != expected)
                .then(|| format!("{message}\n  expected {expected:?}, got {actual:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

const NOT_FOUND: Option<&str> = Some("NotFound");
const LOCKED: Option<&str> = Some("Locked");
const DENIED: Option<&str> = Some("Denied");
const OWN: Option<&str> = None;

#[test]
fn each_failure_op_prints_reads_as_its_error() {
    assert_reads(&[
        (
            "You are not currently signed in. Please run `op signin --help` for instructions",
            LOCKED,
        ),
        ("You are not currently signed in.", LOCKED),
        ("authorization prompt dismissed, please try again", DENIED),
        ("authorization prompt dismissed", DENIED),
        (
            "could not read secret 'op://Personal/shelf/token': authorization prompt dismissed, please try again",
            DENIED,
        ),
        (
            "could not read secret 'op://Personal/shelf/token': You are not currently signed in. Please run `op signin --help` for instructions",
            LOCKED,
        ),
        (
            "could not inject 'op://Personal/shelf/token': authorization prompt dismissed, please try again",
            DENIED,
        ),
        (
            r#"could not read secret 'op://Personal/shelf mirror/token': could not get item Personal/shelf mirror: "shelf mirror" isn't an item in the "Personal" vault. Specify the item with its UUID, name, or domain."#,
            NOT_FOUND,
        ),
        (
            r#""shelf" isn't an item. Specify the item with its UUID, name, or domain."#,
            NOT_FOUND,
        ),
        (
            r#""Nope" isn't a vault in this account. Specify the vault with its UUID or name."#,
            NOT_FOUND,
        ),
        (
            r#"could not read secret 'op://Nope/shelf/token': "Nope" isn't a vault in this account. specify the vault with its ID or name"#,
            NOT_FOUND,
        ),
        (
            "could not find field or file token on item shelf in vault Personal",
            NOT_FOUND,
        ),
        (
            "could not find field or file token in section api on item shelf in vault Personal",
            NOT_FOUND,
        ),
        (
            "could not read secret 'op://Personal/shelf/token': could not find field token",
            NOT_FOUND,
        ),
        ("something unexpected", OWN),
        (
            "could not read secret 'op://Personal/shelf/token': error initializing client: connection reset",
            OWN,
        ),
    ]);
}

#[test]
fn the_signed_out_sentence_that_names_an_account_reads_as_locked() {
    assert_reads(&[
        (
            "You are not currently signed in this account. Use 'eval $(op signin --account acme)' before running this command again.",
            LOCKED,
        ),
        (
            "could not read secret 'op://Personal/shelf/token': You are not currently signed in this account. Use 'eval $(op signin --account acme)' before running this command again.",
            LOCKED,
        ),
        (
            "error initializing client: You are not currently signed in this account. Use 'eval $(op signin --account acme)' before running this command again.",
            LOCKED,
        ),
    ]);
}

#[test]
fn a_missing_field_reads_as_not_found_after_a_quoted_reference() {
    assert_reads(&[
        (
            "could not read secret 'op://Personal/shelf/tokn': item 'Personal/shelf' does not have a field 'tokn'",
            NOT_FOUND,
        ),
        (
            "item 'Personal/shelf' does not have a field 'tokn'",
            NOT_FOUND,
        ),
        (
            "could not inject 'op://Personal/shelf/tokn': item 'Personal/shelf' does not have a field 'tokn'",
            NOT_FOUND,
        ),
    ]);
}

#[test]
fn a_missing_reference_whose_unquoted_name_holds_a_locked_or_denied_sentence_reads_as_not_found() {
    assert_reads(&[
        (
            "could not find field or file x: authorization prompt dismissed on item shelf in vault Personal",
            NOT_FOUND,
        ),
        (
            "could not find field or file token on item shelf in vault x: you are not currently signed in",
            NOT_FOUND,
        ),
        (
            "could not find field or file token in section x: you are not currently signed in on item shelf in vault Personal",
            NOT_FOUND,
        ),
        (
            "could not read secret 'op://x': authorization prompt dismissed, please try again/shelf/token': could not find field or file token on item shelf in vault x': authorization prompt dismissed, please try again",
            NOT_FOUND,
        ),
        (
            r#"could not get item Personal/a: authorization prompt dismissed: "a: authorization prompt dismissed" isn't an item in the "Personal" vault."#,
            NOT_FOUND,
        ),
        (
            r#"could not get item x: you are not currently signed in/shelf: "x: you are not currently signed in" isn't a vault in this account. Specify the vault with its UUID or name."#,
            NOT_FOUND,
        ),
        (
            "could not read secret 'op://Personal/shelf/x': authorization prompt dismissed, please try again': item 'Personal/shelf' does not have a field 'x': authorization prompt dismissed, please try again'",
            NOT_FOUND,
        ),
    ]);
}

#[test]
fn a_missing_item_whose_quoted_name_holds_a_double_quote_reads_as_not_found() {
    assert_reads(&[
        (
            r#"could not get item Personal/x"y: "x\"y" isn't an item in the "Personal" vault."#,
            NOT_FOUND,
        ),
        (
            r#"could not get item Personal/a": you are not currently signed in: "a\": you are not currently signed in" isn't an item in the "Personal" vault."#,
            NOT_FOUND,
        ),
        (
            r#"could not get item Personal/a\": "a\\\"" isn't an item in the "Personal" vault."#,
            NOT_FOUND,
        ),
        (
            r#""x\"y: authorization prompt dismissed" isn't a vault in this account. Specify the vault with its UUID or name."#,
            NOT_FOUND,
        ),
    ]);
}

#[test]
fn a_reference_named_after_a_failure_phrase_reads_as_its_true_failure() {
    let names = [
        "dismissed",
        "authorization prompt dismissed",
        "not currently signed in",
        "you are not currently signed in",
        "isn't an item",
        "isn't a vault",
        "does not have a field",
        "could not find field",
    ];
    let mut cases = Vec::new();
    for name in names {
        let in_item = format!("could not read secret 'op://Personal/{name}/token'");
        let in_vault = format!("could not read secret 'op://{name}/shelf/token'");
        let in_field = format!("could not read secret 'op://Personal/shelf/{name}'");
        let in_path = format!("could not get item Personal/{name}");
        for context in [&in_item, &in_vault, &in_field, &in_path] {
            cases.push((
                format!("{context}: error initializing client: connection reset"),
                OWN,
            ));
            cases.push((format!("{context}: the account was archived"), OWN));
            cases.push((
                format!("{context}: authorization prompt dismissed, please try again"),
                DENIED,
            ));
            cases.push((
                format!(
                    "{context}: You are not currently signed in. Please run `op signin --help` for instructions"
                ),
                LOCKED,
            ));
        }
        cases.push((
            format!(
                r#"could not get item Personal/{name}: "{name}" isn't an item in the "Personal" vault."#
            ),
            NOT_FOUND,
        ));
        cases.push((
            format!("item 'Personal/shelf' does not have a field '{name}'"),
            NOT_FOUND,
        ));
        cases.push((
            format!("could not find field or file {name} on item {name} in vault {name}"),
            NOT_FOUND,
        ));
    }
    let cases: Vec<(&str, Option<&str>)> = cases
        .iter()
        .map(|(message, error)| (message.as_str(), *error))
        .collect();
    assert_reads(&cases);
}
