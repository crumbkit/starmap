//! The summary line of `starmap diff` and the order of its rows: removed
//! variables first, then changed ones, then added ones, because a removed or
//! changed variable can break a running application.

use std::fmt;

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
