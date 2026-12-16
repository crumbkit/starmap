//! Which error a line that `op` printed reports, and whether what it
//! printed may say that the person refused or is signed out.
//!
//! `op` exits with 1 for every failure and offers no error code: with `op`
//! 2.42.0, `--format json` and `OP_FORMAT=json` still print the same plain
//! `[ERROR] <date> <time> <message>` line. The error is therefore read from
//! the shape of op's English sentences. A machine-readable error from `op`
//! would replace this module (BASE-37).

use crate::SecretError;

/// Returns the error that `line`, the last line `op` printed, reports, or
/// `None` when the line reports none of them.
///
/// `op` wraps an error in its context with `: `, as in `could not read
/// secret '<reference>': <error>`, so the error is looked for in the
/// message and in each text that follows a `: ` in it. A text reads as an
/// error only when it has the shape of one of op's whole sentences: a
/// not-found sentence from its start, and the locked and dismissed
/// sentences from their start to the end of the line. A vault, item or
/// field name can hold a `: `, so a text can start inside a name. A
/// not-found sentence anywhere in the line therefore decides the error, and
/// only a line without one can read as locked or denied. A name that more of
/// op's text follows cannot make the line read as locked or denied.
///
/// Some of op's 2.42.0 sentences end with a bare name and are not among the
/// not-found sentences, such as `could not find item <item> in vault
/// <vault>`. In such a sentence, a name that ends with `: ` and the whole
/// locked or dismissed sentence, such as a vault named `x: authorization
/// prompt dismissed`, reads as locked or denied. A message that 1Password
/// rewords reads as `None`.
pub(super) fn reported(line: &str) -> Option<SecretError> {
    let message = without_prefix(line.trim()).to_lowercase();
    let mut found = None;
    for text in texts(&message) {
        match shape(text) {
            Some(Shape::NotFound) => return Some(SecretError::NotFound),
            Some(other) => {
                found.get_or_insert(other);
            }
            None => {}
        }
    }
    found.map(|shape| match shape {
        Shape::NotFound => SecretError::NotFound,
        Shape::Locked => SecretError::Locked,
        Shape::Denied => SecretError::Denied,
    })
}

/// The words, lowercased, that [`refusal`] looks for. Each is a part of a
/// sentence that `op` 2.42.0 holds for a dismissed prompt or an account
/// that is signed out, or of a likely rewording of one.
const REFUSAL_WORDS: [&str; 4] = ["dismiss", "signed in", "signed out", "sign in"];

/// Returns the first line of `message`, all that `op` printed, that may
/// say that the person dismissed the prompt or is signed out.
///
/// It decides only whether `op` runs again, and [`reported`] decides which
/// error a person reads. It therefore errs towards finding a refusal: any
/// line that holds one of [`REFUSAL_WORDS`] counts, also when a vault, item
/// or field name holds them. A line that [`reported`] reads as not found
/// does not count, because op's own sentence says what failed there.
pub(super) fn refusal(message: &str) -> Option<&str> {
    message.lines().map(str::trim).find(|line| {
        let lowercase = line.to_lowercase();
        REFUSAL_WORDS.iter().any(|words| lowercase.contains(words))
            && !matches!(reported(line), Some(SecretError::NotFound))
    })
}

/// The error that one of op's sentences reports.
#[derive(Clone, Copy)]
enum Shape {
    NotFound,
    Locked,
    Denied,
}

/// Returns `message` and each text that follows a `: ` in it.
fn texts(message: &str) -> impl Iterator<Item = &str> {
    std::iter::once(message).chain(
        message
            .match_indices(": ")
            .filter_map(|(at, separator)| message.get(at + separator.len()..)),
    )
}

/// Returns the error that `text`, lowercased, reports when it has the shape
/// of one of op's sentences.
fn shape(text: &str) -> Option<Shape> {
    if not_found(text) {
        Some(Shape::NotFound)
    } else if locked(text) {
        Some(Shape::Locked)
    } else if denied(text) {
        Some(Shape::Denied)
    } else {
        None
    }
}

/// Returns whether `text` starts one of op's not-found sentences:
///
/// - `"<item>" isn't an item.` or `"<item>" isn't an item in …`, with the
///   name quoted as Go's `%q` quotes it;
/// - `"<vault>" isn't a vault in this account.`;
/// - `item '<vault>/<item>' does not have a field '<field>'`, to the end of
///   the line;
/// - `could not find field …`, which also starts `could not find field or
///   file <field> on item <item> in vault <vault>`.
fn not_found(text: &str) -> bool {
    if let Some(rest) = after_quoted(text) {
        return [
            " isn't an item.",
            " isn't an item in ",
            " isn't a vault in this account.",
        ]
        .iter()
        .any(|sentence| rest.starts_with(sentence));
    }
    text.starts_with("could not find field ")
        || (text.starts_with("item '")
            && text.ends_with('\'')
            && text.contains("' does not have a field '"))
}

/// Returns whether `text` is the whole of op's sentence for a signed-out
/// account.
fn locked(text: &str) -> bool {
    let text = text.strip_suffix('.').unwrap_or(text);
    text == "you are not currently signed in"
        || text == "you are not currently signed in. please run `op signin --help` for instructions"
        || text
            .strip_prefix(
                "you are not currently signed in this account. use 'eval $(op signin --account ",
            )
            .and_then(|rest| rest.strip_suffix(")' before running this command again"))
            .is_some()
}

/// Returns whether `text` is the whole of op's sentence for a dismissed
/// prompt.
fn denied(text: &str) -> bool {
    let text = text.strip_suffix('.').unwrap_or(text);
    text == "authorization prompt dismissed"
        || text == "authorization prompt dismissed, please try again"
}

/// Returns the text after the string that opens `text`, when `text` opens
/// with a double-quoted string as Go's `%q` writes one, in which `\"` and
/// `\\` stand for a quote and a backslash.
fn after_quoted(text: &str) -> Option<&str> {
    let inner = text.strip_prefix('"')?;
    let mut escaped = false;
    for (at, character) in inner.char_indices() {
        match character {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => return inner.get(at + 1..),
            _ => {}
        }
    }
    None
}

/// Returns `line` without the `[ERROR]` tag and the date and time that `op`
/// puts before each of its messages.
fn without_prefix(line: &str) -> &str {
    let Some(rest) = line.strip_prefix("[ERROR]") else {
        return line;
    };
    let rest = rest.trim_start();
    let stamp = |word: &str, separator: char| {
        !word.is_empty() && word.chars().all(|c| c.is_ascii_digit() || c == separator)
    };
    let mut words = rest.splitn(3, ' ');
    match (words.next(), words.next(), words.next()) {
        (Some(date), Some(time), Some(message)) if stamp(date, '/') && stamp(time, ':') => message,
        _ => rest,
    }
}

#[cfg(test)]
mod tests;
