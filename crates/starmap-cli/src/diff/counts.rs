//! The summary line of `starmap diff` and the order of its rows: removed
//! variables first, then changed ones, then added ones, because a removed or
//! changed variable can break a running application.

use std::fmt;

use crumbkit::{Listing, Page};
use schemars::JsonSchema;
use serde::Serialize;

use super::{Change, Kind};

/// How many changes of each kind diff found: removed and added variables,
/// and changed fields. The text prints it as the line above the table,
/// which names the two specs that diff compared.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Counts {
    /// The variables that the revision declares and the working tree does not.
    removed: usize,
    /// The fields that differ between the two specs, one for each changed field of a variable.
    changed: usize,
    /// The variables that the working tree declares and the revision does not.
    added: usize,
    /// The start of the text line, such as `Compared starmap.toml with main
    /// (1a2b3c4)`.
    #[serde(skip)]
    #[schemars(skip)]
    compared: String,
}

impl Counts {
    /// Counts `changes` by kind, for the comparison that `compared` names.
    pub(crate) fn of(changes: &[Change], compared: String) -> Self {
        let count = |kind| {
            changes
                .iter()
                .filter(|change| change.change == kind)
                .count()
        };
        Self {
            removed: count(Kind::Removed),
            changed: count(Kind::Changed),
            added: count(Kind::Added),
            compared,
        }
    }
}

impl fmt::Display for Counts {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}: {} removed, {} changed, {} added",
            self.compared, self.removed, self.changed, self.added
        )
    }
}

/// Puts `changes`, which are in name order, in the order that diff prints:
/// removed, then changed, then added, each kind still in name order.
pub(crate) fn order(changes: &mut [Change]) {
    changes.sort_by_key(|change| match change.change {
        Kind::Removed => 0,
        Kind::Changed => 1,
        Kind::Added => 2,
    });
}

/// The most changes that the text of diff prints when the caller typed
/// neither `--limit` nor `--all`, so the summary line, the header, the rows
/// and the count line fit one screen of 22 rows.
const TEXT_ROWS: usize = 18;

/// The default of diff's `--limit`, so that `--json` holds every change of
/// any spec a person keeps, and says with `total` and `truncated` when a
/// larger diff leaves changes out.
pub(crate) const PAGE: usize = 1000;

/// Returns the listing of `changes` that diff prints. `--json`, and text
/// with a typed `--limit` or `--all`, take the page that the flags ask for.
/// Text with neither flag shows the first [`TEXT_ROWS`] changes out of
/// every change, so its count line counts them all. `Page` does not tell a
/// typed `--limit 1000` from its default, so that limit counts as no flag.
pub(crate) fn listing(changes: Vec<Change>, page: &Page<PAGE>, json: bool) -> Listing<Change> {
    if json || page.limit() != Some(PAGE) || changes.len() <= TEXT_ROWS {
        return page.first_of(changes);
    }
    let total = changes.len();
    let mut shown = changes;
    shown.truncate(TEXT_ROWS);
    Listing::new(shown, total)
}
