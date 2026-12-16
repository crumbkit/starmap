//! The names of an env file that the spec does not hold. verify prints them
//! only when no line of the file sets a withheld variable or a member of a
//! withheld family.
//!
//! A withheld value that wraps onto more lines can have a line that reads as
//! `NAME=value`, where the name is part of the value. No rule tells such a
//! name from a misspelt variable, so a file that sets a withheld variable
//! has only the line number of every name that the spec does not hold, also
//! of those above the withheld line. Every secret and generated variable is
//! withheld.

use std::collections::BTreeSet;

use starmap::__private::escaped;
use starmap::{FamilyDeclaration, Name};

use super::finding::{Files, listed};
use crate::dotenv::Entries;

/// The names of an env file that the spec does not hold, as verify prints
/// them.
#[derive(Debug)]
pub(super) enum Outside {
    /// The file sets no withheld variable: each name that the spec does not
    /// declare, in the file's order.
    Named(Vec<String>),
    /// The file sets a withheld variable: the number of each line whose
    /// name is left out, in the file's order.
    Unnamed(Vec<usize>),
}

impl Outside {
    /// Returns what verify prints for the undeclared names of `entries` and
    /// for `members`, the refused members of families whose findings are
    /// left out because the spec does not hold their names. judged.rs
    /// leaves out such a finding only when the file sets a secret.
    pub(super) fn new(entries: &Entries, members: &BTreeSet<Name>) -> Self {
        let undeclared = entries.undeclared.iter();
        if !entries.sets_withheld() {
            return Self::Named(undeclared.map(|entry| entry.name.clone()).collect());
        }
        let members = entries
            .values
            .iter()
            .filter(|entry| members.contains(&entry.name));
        let mut lines: Vec<usize> = undeclared
            .map(|entry| entry.line)
            .chain(members.map(|entry| entry.line))
            .collect();
        lines.sort_unstable();
        Self::Unnamed(lines)
    }

    /// Returns the note that gives the names or the line numbers, or `None`
    /// when there are none.
    pub(super) fn note(&self, files: &Files) -> Option<String> {
        let (env, spec) = (escaped(&files.env), escaped(&files.spec));
        match self {
            Self::Named(names) if names.is_empty() => None,
            Self::Named(names) => Some(format!(
                "{env} sets {}, which {spec} does not declare.",
                names.join(", ")
            )),
            Self::Unnamed(lines) => match lines.as_slice() {
                [] => None,
                [line] => Some(format!(
                    "Line {line} of {env} holds a name that is not in {spec}. verify does not print it, because it can be part of a withheld value that the file sets."
                )),
                lines => Some(format!(
                    "Lines {} of {env} hold names that are not in {spec}. verify does not print them, because they can be part of a withheld value that the file sets.",
                    listed(lines)
                )),
            },
        }
    }

    /// Returns the names and the line numbers as the two lists of the JSON
    /// document, of which at least one is empty.
    pub(super) fn into_lists(self) -> (Vec<String>, Vec<usize>) {
        match self {
            Self::Named(names) => (names, Vec::new()),
            Self::Unnamed(lines) => (Vec::new(), lines),
        }
    }
}

/// Whether the spec lists `key` for `family`, so that the member's whole name
/// is in the spec. An open family takes any key and lists none.
pub(super) fn holds_key(family: &FamilyDeclaration, key: &str) -> bool {
    family
        .keys()
        .is_some_and(|keys| keys.iter().any(|listed| listed == key))
}
