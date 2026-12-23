//! The characters that a terminal acts on or does not show: which of them a
//! pointer's paths may hold, and how the `starmap` command's text shows
//! them.

use std::borrow::Cow;
use std::cmp::Ordering;

#[cfg(test)]
mod tests;

/// The zero-width non-joiner and the zero-width joiner. Persian and several
/// Indic scripts need them to spell a word, and an emoji such as a family
/// holds a joiner, so a file name can hold either on purpose.
const JOINERS: [char; 2] = ['\u{200c}', '\u{200d}'];

/// Returns the first character of `path` that a pointer's `spec` or `src`
/// does not take: a character that [`escaped`] escapes, other than
/// [`JOINERS`].
pub(crate) fn refused_in_path(path: &str) -> Option<char> {
    path.chars()
        .find(|&character| is_escaped(character) && !JOINERS.contains(&character))
}

/// Returns `text` with each control character, each format character and
/// the line and paragraph separators in their `char::escape_default` form,
/// such as `\n`, `\u{1b}` or `\u{200d}`, so the text stays on one line and
/// shows every character it holds. Text without any of them is borrowed
/// unchanged. It is the form that crumbkit gives a table cell.
#[must_use]
pub fn escaped(text: &str) -> Cow<'_, str> {
    if !text.chars().any(is_escaped) {
        return Cow::Borrowed(text);
    }
    let mut shown = String::with_capacity(text.len() + 1);
    for character in text.chars() {
        if is_escaped(character) {
            shown.extend(character.escape_default());
        } else {
            shown.push(character);
        }
    }
    Cow::Owned(shown)
}

/// Returns whether [`escaped`] escapes `character`.
fn is_escaped(character: char) -> bool {
    character.is_control() || matches!(character, '\u{2028}' | '\u{2029}') || is_format(character)
}

/// Returns whether `character` is in Unicode general category Cf, a format
/// character.
fn is_format(character: char) -> bool {
    let point = u32::from(character);
    FORMAT
        .binary_search_by(|&(first, last)| {
            if last < point {
                Ordering::Less
            } else if first > point {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        })
        .is_ok()
}

/// The code-point ranges of general category Cf in Unicode 16.0, sorted,
/// with the first and last code point of each range.
///
/// BASE-37: the standard library has no test for general category Cf.
/// crumbkit has exported the same escape as `crumbkit::escaped` since
/// 0.6.11, but the starmap crate does not depend on crumbkit, so this table
/// repeats crumbkit's. A format character that a later Unicode version adds
/// is not escaped until the table lists it.
const FORMAT: &[(u32, u32)] = &[
    (0x00AD, 0x00AD),
    (0x0600, 0x0605),
    (0x061C, 0x061C),
    (0x06DD, 0x06DD),
    (0x070F, 0x070F),
    (0x0890, 0x0891),
    (0x08E2, 0x08E2),
    (0x180E, 0x180E),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x2064),
    (0x2066, 0x206F),
    (0xFEFF, 0xFEFF),
    (0xFFF9, 0xFFFB),
    (0x110BD, 0x110BD),
    (0x110CD, 0x110CD),
    (0x13430, 0x1343F),
    (0x1BCA0, 0x1BCA3),
    (0x1D173, 0x1D17A),
    (0xE0001, 0xE0001),
    (0xE0020, 0xE007F),
];
