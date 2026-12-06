//! The reasons why an env file does not satisfy a spec. No variant holds a
//! value of the file, so no text or JSON field can print one. A name can be
//! part of a value too, and [`Judged`](super::judged::Judged) makes no
//! finding for a name that can be part of a declared secret.

use std::fmt;

use crumbkit::{Failure, Recovery};
use starmap::{GroupName, Mode, Name};

use crate::cli::SpecFile;
use crate::codes::{
    DOTENV_MODE_DIFFERS, DOTENV_SECRET, FAMILY_UNLISTED_KEY, GROUP_INCOMPLETE, SECRET_UNBOUND,
    VARIABLE_INVALID, VARIABLE_MISSING,
};

/// The files that a finding names.
#[derive(Debug, Clone)]
pub(super) struct Files {
    /// The env file, as the caller gave it.
    pub(super) env: String,
    /// The file that declares the variables.
    pub(super) spec: String,
    /// The file that the caller gave as `--spec`, which is a pointer when
    /// it is not `spec`.
    pub(super) given: String,
}

impl Files {
    /// Returns the place of a line of the env file, such as
    /// `.env.staging:4`, or the file without a line.
    pub(super) fn at(&self, line: Option<usize>) -> String {
        match line {
            Some(line) => format!("{}:{line}", self.env),
            None => self.env.clone(),
        }
    }
}

/// A reason why an env file does not satisfy a spec.
#[derive(Debug, Failure)]
pub(crate) enum Finding {
    /// A required variable has no value.
    #[failure(
        code = VARIABLE_MISSING,
        hint = "set {name} in {file}",
        field(key = name.as_str()),
        field(at = file.as_str()),
    )]
    Missing {
        /// The variable, or the member of a family.
        name: Name,
        /// The mode the check ran in.
        mode: Mode,
        /// The env file.
        file: String,
        /// The file that declares the variable.
        spec: String,
    },
    /// The value of a declared variable does not fit its type.
    #[failure(
        code = VARIABLE_INVALID,
        recovery = Recovery::Run(SpecFile::call(&["explain"], given).value("names", name.as_str())),
        field(key = name.as_str()),
        field(at = at.as_str()),
    )]
    Invalid {
        /// The variable.
        name: Name,
        /// What is wrong with the value, without the value.
        problem: String,
        /// The env file and the line.
        at: String,
        /// The file that the caller gave as `--spec`.
        given: String,
    },
    /// The value of a member of a family does not fit the family's type.
    /// `starmap explain` takes no member's name, so the next step is a hint.
    #[failure(
        code = VARIABLE_INVALID,
        hint = "correct {name} in {file}",
        field(key = name.as_str()),
        field(at = at.as_str()),
    )]
    InvalidMember {
        /// The member.
        name: Name,
        /// What is wrong with the value, without the value.
        problem: String,
        /// The env file and the line.
        at: String,
        /// The env file.
        file: String,
    },
    /// A variable's name is the prefix of a listed family and a key that
    /// the family does not list.
    #[failure(
        code = FAMILY_UNLISTED_KEY,
        hint = "remove {name} from {file}",
        alternative = Recovery::Hint(format!("add {key} to keys in [families.{family}] in {spec}")),
        field(key = name.as_str()),
        field(at = at.as_str()),
    )]
    UnlistedKey {
        /// The variable.
        name: Name,
        /// The family's prefix.
        family: Name,
        /// The variable's key, the part of its name after the prefix.
        key: String,
        /// The keys the family lists.
        keys: Vec<String>,
        /// The env file and the line.
        at: String,
        /// The env file.
        file: String,
        /// The file that declares the family.
        spec: String,
    },
    /// The file sets a secret or generated variable.
    #[failure(
        code = DOTENV_SECRET,
        hint = "remove {name} from {file}",
        field(key = name.as_str()),
        field(at = at.as_str()),
    )]
    Secret {
        /// The variable.
        name: Name,
        /// The env file and the line.
        at: String,
        /// The env file.
        file: String,
        /// The file that declares the variable.
        spec: String,
    },
    /// A required secret has no bind.
    #[failure(
        code = SECRET_UNBOUND,
        recovery = Recovery::Hint(give_bind(name, spec)),
        field(key = name.as_str()),
    )]
    Unbound {
        /// The variable.
        name: Name,
        /// The file that declares the variable.
        spec: String,
    },
    /// A variable is unset, and the file sets another member of its group.
    #[failure(
        code = GROUP_INCOMPLETE,
        recovery = Recovery::Hint(gap.next_step()),
        alternative = Recovery::Hint(format!("remove {} from {}", listed(in_file), gap.file)),
        field(key = gap.name.as_str()),
        field(at = gap.file.as_str()),
    )]
    Incomplete {
        /// The unset variable and its group.
        gap: Gap,
        /// The members of the group that the file sets, at least one.
        in_file: Vec<Name>,
    },
    /// A variable is unset, and every member of its group that is set is
    /// supplied when the program starts, so the file holds nothing to
    /// remove.
    #[failure(
        code = GROUP_INCOMPLETE,
        recovery = Recovery::Hint(gap.next_step()),
        field(key = gap.name.as_str()),
        field(at = gap.file.as_str()),
    )]
    IncompleteBesideSupplied {
        /// The unset variable and its group.
        gap: Gap,
    },
    /// The file decides another mode than `--mode` names.
    #[failure(
        code = DOTENV_MODE_DIFFERS,
        hint = "set {variable} in {file} to a value that selects {named} mode",
        alternative = Recovery::Run(again(file, given, *decided)),
        field(key = variable.as_str()),
        field(at = file.as_str()),
    )]
    ModeDiffers {
        /// The mode variable.
        variable: Name,
        /// The mode that the file decides.
        decided: Mode,
        /// The mode that `--mode` names.
        named: Mode,
        /// The env file.
        file: String,
        /// The file that the caller gave as `--spec`.
        given: String,
    },
    /// The spec has no `[mode]` table, and `--mode` names production.
    #[failure(
        code = DOTENV_MODE_DIFFERS,
        recovery = Recovery::Run(again(file, given, *decided)),
        field(at = file.as_str()),
    )]
    NoModeTable {
        /// The mode that the spec always decides.
        decided: Mode,
        /// The mode that `--mode` names.
        named: Mode,
        /// The env file.
        file: String,
        /// The file that declares the variables.
        spec: String,
        /// The file that the caller gave as `--spec`.
        given: String,
    },
}

/// A variable that its partly set group needs.
#[derive(Debug)]
pub(crate) struct Gap {
    /// The variable.
    pub(super) name: Name,
    /// Whether the variable is a secret, which an env file never gives.
    pub(super) secret: bool,
    /// The variable's group.
    pub(super) group: GroupName,
    /// The members of the group that are set.
    pub(super) set: Vec<Name>,
    /// The env file.
    pub(super) file: String,
    /// The file that declares the variable.
    pub(super) spec: String,
}

impl Gap {
    /// Returns the hint that gives the variable a value.
    fn next_step(&self) -> String {
        if self.secret {
            give_bind(&self.name, &self.spec)
        } else {
            format!("set {} in {}", self.name, self.file)
        }
    }
}

/// Returns the hint that gives the secret `name` a bind in the file `spec`.
fn give_bind(name: &Name, spec: &str) -> String {
    format!("give {name} a bind in {spec}, such as {{ one-password = \"op://vault/item/field\" }}")
}

/// Returns the call that checks the env file `file` for `mode`, with the
/// spec that the caller gave.
fn again(file: &str, given: &str, mode: Mode) -> crumbkit::Call {
    SpecFile::call(&["verify"], given)
        .value("env_file", file)
        .value("mode", mode.to_string())
}

/// Returns `texts` as `A`, `A and B`, or `A, B and C`.
pub(super) fn listed<T: fmt::Display>(texts: &[T]) -> String {
    let texts: Vec<String> = texts.iter().map(ToString::to_string).collect();
    match texts.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing {
                name,
                mode,
                file,
                spec,
            } => write!(
                formatter,
                "{file} gives {name} no value, and {spec} requires it in {mode} mode"
            ),
            Self::Invalid {
                name, problem, at, ..
            } => write!(formatter, "{at} sets {name}, and {problem}"),
            Self::InvalidMember { name, problem, .. } => write!(formatter, "{name}: {problem}"),
            Self::UnlistedKey {
                name, family, keys, ..
            } => {
                let noun = if keys.len() == 1 { "key" } else { "keys" };
                write!(
                    formatter,
                    "{name} is set, and the family {family} lists only the {noun} {}",
                    listed(keys)
                )
            }
            Self::Secret { name, at, spec, .. } => write!(
                formatter,
                "{at} sets {name}, which {spec} declares as a secret"
            ),
            Self::Unbound { name, .. } => write!(
                formatter,
                "{name} is a required secret with no bind, so no env file can supply it"
            ),
            Self::Incomplete { gap, .. } | Self::IncompleteBesideSupplied { gap } => {
                let verb = if gap.set.len() == 1 { "is" } else { "are" };
                write!(
                    formatter,
                    "{} leaves {} unset, and the group {} needs it because {} {verb} set",
                    gap.file,
                    gap.name,
                    gap.group,
                    listed(&gap.set)
                )
            }
            Self::ModeDiffers {
                decided,
                named,
                file,
                ..
            } => write!(
                formatter,
                "{file} decides {decided} mode, and --mode names {named}"
            ),
            Self::NoModeTable {
                decided,
                named,
                spec,
                ..
            } => write!(
                formatter,
                "{spec} has no [mode] table, so it always decides {decided} mode, and --mode names {named}"
            ),
        }
    }
}

impl std::error::Error for Finding {}
