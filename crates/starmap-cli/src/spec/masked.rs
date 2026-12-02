//! The masking of secret references in the text of a `starmap.toml` that
//! does not parse, so the excerpt that `starmap check` prints under a
//! problem, in text and in JSON, never shows a reference.

use std::ops::Range;

#[cfg(test)]
mod tests;

/// Returns `text` with each byte of each span in `spans` replaced by `*`,
/// and then each run that starts at `op://` replaced the same way up to
/// the quote that opened it, or to the end of its line when no quote did.
/// Line breaks are kept, so every problem's span and line still point at
/// the same text.
///
/// `spans` come from the parser, which finds each value of a bind that may
/// hold a reference, such as one without the `op://` prefix. The scan for
/// `op://` catches a reference that the parser never reached, such as one
/// beside a TOML syntax error. A reference outside a bind without the
/// prefix, after a syntax error, is missed.
///
/// Returns `None` when a span does not lie on character boundaries of
/// `text`, so the caller prints no excerpt rather than an unmasked one.
pub(super) fn masked(text: String, spans: &[Range<usize>]) -> Option<String> {
    let mut bytes = text.into_bytes();
    for span in spans {
        mask(&mut bytes, span.clone())?;
    }
    let mut from = 0;
    while let Some(start) = find(&bytes, b"op://", from) {
        let quote = start
            .checked_sub(1)
            .and_then(|before| bytes.get(before))
            .copied()
            .filter(|byte| matches!(byte, b'"' | b'\'' | b'`'));
        let line_end = find(&bytes, b"\n", start).unwrap_or(bytes.len());
        let end = quote
            .and_then(|quote| find(&bytes, &[quote], start))
            .filter(|end| *end < line_end)
            .unwrap_or(line_end);
        mask(&mut bytes, start..end)?;
        from = end;
    }
    String::from_utf8(bytes).ok()
}

/// Replaces each byte of `bytes` in `span` other than a line break with
/// `*`, or returns `None` when `span` does not lie on character
/// boundaries of the text `bytes` holds.
fn mask(bytes: &mut [u8], span: Range<usize>) -> Option<()> {
    let text = std::str::from_utf8(bytes).ok()?;
    if !text.is_char_boundary(span.start) || !text.is_char_boundary(span.end) {
        return None;
    }
    for byte in bytes.get_mut(span)? {
        if !matches!(byte, b'\n' | b'\r') {
            *byte = b'*';
        }
    }
    Some(())
}

/// Returns the offset of the first `needle` in `bytes` at or after
/// `from`.
fn find(bytes: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    bytes
        .get(from..)?
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|at| at + from)
}
