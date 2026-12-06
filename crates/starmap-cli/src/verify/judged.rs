//! The judgement of an env file's values against a spec in a mode: what
//! [`starmap::check`] refuses, without each finding of a variable that
//! something else supplies when the program starts.

use std::collections::BTreeSet;

use starmap::{
    Bindings, Bound, Declaration, Empty, GroupName, Mode, Name, Problem, Source, Spec, Unset,
    Variable, Verdict,
};

use super::finding::{Files, Finding, Gap};
use super::outside::{Outside, holds_key};
use crate::dotenv::Entries;

/// How many declared variables get their value from each place. The four
/// counts add up to the number of declared variables.
#[derive(Debug, Default)]
pub(super) struct Origins {
    /// The env file sets the variable.
    pub(super) file: u64,
    /// Something else supplies the variable when the program starts.
    pub(super) supplied: u64,
    /// The variable takes its default.
    pub(super) default: u64,
    /// The variable stays unset.
    pub(super) unset: u64,
}

/// What verify says about an env file.
pub(super) struct Judgement {
    /// Each reason why the file does not satisfy the spec.
    pub(super) findings: Vec<Finding>,
    /// The names of the file that the spec does not hold.
    pub(super) outside: Outside,
}

/// An env file beside the spec and the mode that it is judged in.
pub(super) struct Judged<'a> {
    pub(super) spec: &'a Spec,
    /// What the file holds.
    pub(super) entries: &'a Entries,
    /// The values that the file gives the variables of the spec.
    pub(super) bindings: &'a Bindings,
    pub(super) mode: Mode,
    pub(super) files: &'a Files,
}

impl Judged<'_> {
    /// Returns each reason why the file does not satisfy the spec: the
    /// findings of the declared variables in the spec's order, then those
    /// of the members of families, and then the mode when the file decides
    /// `decided` and the caller named the other one. A member whose name can
    /// be part of a secret has its line among the names outside the spec in
    /// place of a finding.
    pub(super) fn judge(&self, decided: Mode) -> Judgement {
        let refused: Vec<starmap::Finding> =
            match starmap::check(self.spec, self.bindings, self.mode) {
                Verdict::Ready(_) => Vec::new(),
                Verdict::Refused(refusals) => refusals.iter().cloned().collect(),
            };
        let mut findings = Vec::new();
        for (name, variable) in self.spec.variables() {
            for secret in self.entries.secrets.iter().filter(|s| s.name == *name) {
                findings.push(Finding::secret(name, secret.line, self.files));
            }
            let own = self.own(name, variable, &refused);
            if own.is_some() {
                findings.extend(own);
            } else if !self.is_set(name, variable, &refused) {
                findings.extend(self.incomplete(name, variable, &refused));
            }
        }
        let mut unnamed = BTreeSet::new();
        for finding in &refused {
            let Some(Declaration::Member { family, key }) = self.spec.declared(&finding.name)
            else {
                continue;
            };
            if self.entries.sets_secret() && !holds_key(family, key) {
                unnamed.insert(finding.name.clone());
            } else if !(matches!(finding.problem, Problem::Missing { .. })
                && self.is_supplied(&finding.name, family.variable()))
            {
                let line = self.line(&finding.name, family.variable());
                findings.push(Finding::member(finding, key, line, self.files));
            }
        }
        if decided != self.mode {
            findings.extend(self.mode_differs(decided));
        }
        Judgement {
            findings,
            outside: Outside::new(self.entries, &unnamed),
        }
    }

    /// Returns the finding that the variable `name` has apart from its
    /// group, from the findings `refused` of the check. A variable that
    /// something else supplies has none.
    fn own(
        &self,
        name: &Name,
        variable: &Variable,
        refused: &[starmap::Finding],
    ) -> Option<Finding> {
        if self.is_supplied(name, variable) {
            return None;
        }
        let problem = own_problem(name, refused)?;
        Some(match (problem, variable.source()) {
            (Problem::Missing { .. }, Source::Secret { .. }) => Finding::unbound(name, self.files),
            _ => Finding::variable(name, problem, self.line(name, variable), self.files),
        })
    }

    /// Returns the finding of the unset variable `name` when another member
    /// of its group is set. [`starmap::check`] reports this too, but it
    /// does not know that a supplied member is set.
    fn incomplete(
        &self,
        name: &Name,
        variable: &Variable,
        refused: &[starmap::Finding],
    ) -> Option<Finding> {
        let group = self.spec.group_of(name)?;
        let set: Vec<Name> = group
            .variables()
            .iter()
            .filter(|member| {
                self.spec
                    .variable(member)
                    .is_some_and(|variable| self.is_set(member, variable, refused))
            })
            .cloned()
            .collect();
        if set.is_empty() {
            return None;
        }
        let in_file = set
            .iter()
            .filter(|member| self.is_in_file(member))
            .cloned()
            .collect();
        let secret = matches!(variable.source(), Source::Secret { .. });
        Some(Finding::incomplete(
            name,
            group.name(),
            set,
            in_file,
            secret,
            self.files,
        ))
    }

    /// Returns the finding of a file that decides the mode `decided`, which
    /// is not the one the caller named. There is none when the shell
    /// supplies the mode variable, because the file then decides nothing.
    fn mode_differs(&self, decided: Mode) -> Option<Finding> {
        let variable = self.spec.mode().map(|rule| rule.variable());
        let supplied = variable.is_some_and(|name| {
            self.spec
                .variable(name)
                .is_some_and(|variable| self.is_supplied(name, variable))
        });
        (!supplied).then(|| Finding::mode_differs(variable, decided, self.mode, self.files))
    }

    /// Whether the file leaves out the variable `name` and something else
    /// supplies it when the program starts: the bind of a secret, the host
    /// that generates or provides a value, a path bind, or the shell for a
    /// required inherited variable.
    fn is_supplied(&self, name: &Name, variable: &Variable) -> bool {
        self.bindings.get(name).is_none()
            && match variable.source() {
                Source::Secret { bind } => bind.is_some(),
                Source::Setting { bind } => bind.is_some(),
                Source::Generated { .. } | Source::Provided(_) => true,
                Source::Inherited => {
                    matches!(variable.unset().in_mode(self.mode), Unset::Required)
                }
                // A source that a later starmap adds supplies nothing until
                // this command learns it.
                _ => false,
            }
    }

    /// Whether a line of the file sets the variable `name`.
    fn is_in_file(&self, name: &Name) -> bool {
        self.bindings.get(name).is_some() || self.entries.secrets.iter().any(|s| s.name == *name)
    }

    /// Whether the variable `name` counts as set in its group: it is
    /// supplied, the file sets it as a secret, which has its own finding,
    /// or the file gives it a value that the check holds.
    fn is_set(&self, name: &Name, variable: &Variable, refused: &[starmap::Finding]) -> bool {
        self.is_supplied(name, variable)
            || (self.is_in_file(name)
                && !self.counts_as_unset(name, variable)
                && own_problem(name, refused).is_none())
    }

    /// Whether the type of the variable `name` reads its value in the file
    /// as unset, such as a relative path where the type takes an absolute
    /// one.
    fn counts_as_unset(&self, name: &Name, variable: &Variable) -> bool {
        match self.bindings.get(name) {
            Some(Bound::Plain(raw)) if !variable.presence() => {
                matches!(variable.value_type().parse(raw), Ok(None))
            }
            _ => false,
        }
    }

    /// Returns the number of the line whose value [`starmap::capture`]
    /// bound to `name`: the last one that is not empty, or the last one
    /// when an empty value is a value for `variable`.
    fn line(&self, name: &Name, variable: &Variable) -> Option<usize> {
        self.entries
            .values
            .iter()
            .rev()
            .find(|entry| {
                entry.name == *name && (variable.empty() == Empty::Value || !entry.value.is_empty())
            })
            .map(|entry| entry.line)
    }

    /// Counts where each declared variable of a file without findings gets
    /// its value.
    pub(super) fn origins(&self) -> Origins {
        let mut origins = Origins::default();
        for (name, variable) in self.spec.variables() {
            let count = if self.is_supplied(name, variable) {
                &mut origins.supplied
            } else if self.is_in_file(name) && !self.counts_as_unset(name, variable) {
                &mut origins.file
            } else if matches!(variable.unset().in_mode(self.mode), Unset::Default(_)) {
                &mut origins.default
            } else {
                &mut origins.unset
            };
            *count += 1;
        }
        origins
    }
}

/// Returns the problem that `refused` gives the variable `name` itself. Its
/// group and the mode are left out, because verify judges both.
fn own_problem<'f>(name: &Name, refused: &'f [starmap::Finding]) -> Option<&'f Problem> {
    refused
        .iter()
        .filter(|finding| finding.name == *name)
        .map(|finding| &finding.problem)
        .find(|problem| {
            !matches!(
                problem,
                Problem::GroupIncomplete { .. } | Problem::ModeMismatch { .. }
            )
        })
}

/// Returns what is wrong with a value that has `problem`, without the
/// value.
fn reason(problem: &Problem) -> String {
    match problem {
        Problem::Invalid(error) => error.to_string(),
        // The check of an env file's values gives no other problem to a
        // value, and one that a later starmap adds reads as a value that
        // does not fit, until this command learns it.
        _ => "the value does not fit the variable".to_owned(),
    }
}

impl Finding {
    /// Returns the finding of the declared variable `name`, which has
    /// `problem` and whose value is on `line`.
    fn variable(name: &Name, problem: &Problem, line: Option<usize>, files: &Files) -> Self {
        match problem {
            Problem::Missing { mode } => Self::missing(name, *mode, files),
            problem => Self::Invalid {
                name: name.clone(),
                problem: reason(problem),
                at: files.at(line),
                given: files.given.clone(),
            },
        }
    }

    /// Returns the finding of `finding`, which the check gives a member of
    /// a family with the key `key` whose value is on `line`.
    fn member(finding: &starmap::Finding, key: &str, line: Option<usize>, files: &Files) -> Self {
        let name = finding.name.clone();
        match &finding.problem {
            Problem::Missing { mode } => Self::missing(&name, *mode, files),
            Problem::UnlistedKey { family, keys } => Self::UnlistedKey {
                name,
                family: family.clone(),
                key: key.to_owned(),
                keys: keys.clone(),
                at: files.at(line),
                file: files.env.clone(),
                spec: files.spec.clone(),
            },
            problem => Self::InvalidMember {
                name,
                problem: reason(problem),
                at: files.at(line),
                file: files.env.clone(),
            },
        }
    }

    /// Returns the finding of `name`, which is required in `mode` and has
    /// no value.
    fn missing(name: &Name, mode: Mode, files: &Files) -> Self {
        Self::Missing {
            name: name.clone(),
            mode,
            file: files.env.clone(),
            spec: files.spec.clone(),
        }
    }

    /// Returns the finding of the secret or generated variable `name`,
    /// which `line` of the file sets.
    fn secret(name: &Name, line: usize, files: &Files) -> Self {
        Self::Secret {
            name: name.clone(),
            at: files.at(Some(line)),
            file: files.env.clone(),
            spec: files.spec.clone(),
        }
    }

    /// Returns the finding of the required secret `name`, which has no
    /// bind.
    fn unbound(name: &Name, files: &Files) -> Self {
        Self::Unbound {
            name: name.clone(),
            spec: files.spec.clone(),
        }
    }

    /// Returns the finding of `name`, an unset variable of `group` and a
    /// secret when `secret` is true, where the members `set` are set and
    /// the file sets `in_file` of them.
    fn incomplete(
        name: &Name,
        group: &GroupName,
        set: Vec<Name>,
        in_file: Vec<Name>,
        secret: bool,
        files: &Files,
    ) -> Self {
        let gap = Gap {
            name: name.clone(),
            secret,
            group: group.clone(),
            set,
            file: files.env.clone(),
            spec: files.spec.clone(),
        };
        if in_file.is_empty() {
            Self::IncompleteBesideSupplied { gap }
        } else {
            Self::Incomplete { gap, in_file }
        }
    }

    /// Returns the finding of a file that decides the mode `decided` where
    /// `--mode` names `named`. `variable` is the mode variable of a spec
    /// with a `[mode]` table.
    fn mode_differs(variable: Option<&Name>, decided: Mode, named: Mode, files: &Files) -> Self {
        let file = files.env.clone();
        let given = files.given.clone();
        match variable {
            Some(variable) => Self::ModeDiffers {
                variable: variable.clone(),
                decided,
                named,
                file,
                given,
            },
            None => Self::NoModeTable {
                decided,
                named,
                file,
                spec: files.spec.clone(),
                given,
            },
        }
    }
}
