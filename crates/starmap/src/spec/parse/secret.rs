//! The parser's reading of a secret's `one-password` reference. A reference
//! names a vault, an item and a field, so a problem with one names the
//! field, its line and what is wrong, and never quotes the reference. The
//! parser keeps the span of each reference it reads, which
//! [`SpecError::reference_spans`](crate::SpecError::reference_spans)
//! returns, so a caller that prints an excerpt of the file can mask it.

use std::ops::Range;

use super::{Field, Kind, Parser};
use crate::OnePasswordRef;

impl Parser {
    /// Returns the text of the reference field `field` and keeps its span,
    /// or reports it when it is not text or still ends in the `?` that
    /// `starmap init` wrote.
    pub(super) fn reference_text<'a>(&mut self, field: &Field<'a>) -> Option<&'a str> {
        let text = self.string(field)?;
        self.references.push(field.span());
        if text.ends_with('?') {
            let message = format!(
                "`{}` {} still ends in the ? that starmap init wrote",
                field.path,
                self.on_line(field.span())
            );
            self.report(field.span(), Kind::Guess, message);
            return None;
        }
        Some(text)
    }

    /// Returns the reference that `text`, the value of `field`, holds, or
    /// reports what is wrong with it.
    pub(super) fn one_password(&mut self, field: &Field<'_>, text: &str) -> Option<OnePasswordRef> {
        match text.parse::<OnePasswordRef>() {
            Ok(reference) => Some(reference),
            Err(error) => {
                let message = format!(
                    "`{}` {} does not fit, because {error}",
                    field.path,
                    self.on_line(field.span())
                );
                self.report(field.span(), Kind::BadValue, message);
                None
            }
        }
    }

    /// Returns where `span` starts, such as `on line 7`, counting lines
    /// from 1.
    fn on_line(&self, span: Range<usize>) -> String {
        let line = self
            .line_starts
            .partition_point(|start| *start <= span.start)
            .max(1);
        format!("on line {line}")
    }
}

/// Returns the offset of the first byte of each line of `text`.
pub(super) fn line_starts(text: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect()
}
