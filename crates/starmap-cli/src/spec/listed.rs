//! How the command reports each kind of spec problem: its failure code and
//! the next step it gives.

use crumbkit::Code;
use starmap::SpecProblemKind;

use crate::codes;

#[cfg(test)]
mod tests;

/// How the command reports a spec problem of one kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Listed {
    /// The failure's code, which spells as [`SpecProblemKind::code`].
    code: Code<'static>,
    /// The next step the failure gives.
    hint: &'static str,
}

/// How the command reports a kind that [`listed`] does not name. The CLI
/// and the starmap library ship at one version (ADR-0003), so only a
/// library built ahead of this command can produce such a kind.
const UNLISTED: Listed = Listed {
    code: codes::SPEC_SYNTAX,
    hint: "fix the line the failure points at",
};

/// Returns the code of a spec problem of `kind`.
pub(super) fn code(kind: SpecProblemKind) -> Code<'static> {
    listed(kind).unwrap_or(UNLISTED).code
}

/// Returns the next step for a spec problem of `kind`.
pub(super) fn hint(kind: SpecProblemKind) -> &'static str {
    listed(kind).unwrap_or(UNLISTED).hint
}

/// Returns how the command reports a spec problem of `kind`, or `None`
/// for a kind this release does not name.
fn listed(kind: SpecProblemKind) -> Option<Listed> {
    let (code, hint) = match kind {
        SpecProblemKind::TooLarge => (
            codes::SPEC_TOO_LARGE,
            "remove the variables the application does not read, so the file is at most 256 KiB",
        ),
        SpecProblemKind::Syntax => (codes::SPEC_SYNTAX, "fix the line the failure points at"),
        SpecProblemKind::UnknownField => (
            codes::SPEC_UNKNOWN_FIELD,
            "use one of the fields the failure lists",
        ),
        SpecProblemKind::MissingField => {
            (codes::SPEC_MISSING_FIELD, "add the field the failure names")
        }
        SpecProblemKind::BadValue => (
            codes::SPEC_BAD_VALUE,
            "set a value the field takes, as the failure lists",
        ),
        SpecProblemKind::BadName => (
            codes::SPEC_BAD_NAME,
            "rename the variable with ASCII letters, digits and underscores",
        ),
        SpecProblemKind::Guess => (
            codes::SPEC_GUESS,
            "confirm or correct each guess and delete its ?",
        ),
        SpecProblemKind::BadDefault => (codes::SPEC_BAD_DEFAULT, "set a default the type accepts"),
        SpecProblemKind::BadRange => (codes::SPEC_BAD_RANGE, "swap or correct the bounds"),
        SpecProblemKind::BadPattern => (
            codes::SPEC_BAD_PATTERN,
            "write a pattern of at most 1024 bytes in the syntax of the Rust regex crate",
        ),
        SpecProblemKind::EmptyEnumeration => (
            codes::SPEC_EMPTY_ENUMERATION,
            "list at least one value, and each value once",
        ),
        SpecProblemKind::ShownSecret => (codes::SPEC_SHOWN_SECRET, "set show = \"withheld\""),
        SpecProblemKind::WithheldType => (codes::SPEC_WITHHELD_TYPE, "set type = \"string\""),
        SpecProblemKind::WithheldDefault => (
            codes::SPEC_WITHHELD_DEFAULT,
            "remove the default: set a secret to unset = \"required\" with a 1Password bind or no bind so that starmap asks for it at a terminal, drop it from a generated variable because starmap creates the value, and give a withheld setting its value in the shell",
        ),
        SpecProblemKind::BindMismatch => (
            codes::SPEC_BIND_MISMATCH,
            "change the source or the bind, as the failure lists",
        ),
        SpecProblemKind::BadBytes => (
            codes::SPEC_BAD_BYTES,
            "set bytes from 16 to 1024 on a generated string variable, give a bytes type a length from 1 to 1024, and give a generated variable's bytes type a length from 16 to 1024 and leave out bytes",
        ),
        SpecProblemKind::UnknownPlaceholder => (
            codes::SPEC_UNKNOWN_PLACEHOLDER,
            "use {workspace}, {checkout} or {home}",
        ),
        SpecProblemKind::ModeUndeclared => {
            (codes::SPEC_MODE_UNDECLARED, "declare the mode variable")
        }
        SpecProblemKind::ModeSource => {
            (codes::SPEC_MODE_SOURCE, "make the mode variable a setting")
        }
        SpecProblemKind::PointerDeclares => (
            codes::SPEC_POINTER_DECLARES,
            "move the declarations to the file that spec names, or remove spec, src and dotenv",
        ),
        SpecProblemKind::PointerChain => (
            codes::SPEC_POINTER_CHAIN,
            "point spec at the file that declares the variables",
        ),
        SpecProblemKind::BadPath => (
            codes::SPEC_BAD_PATH,
            "write the path without the character, and rename the file or directory when its name holds it",
        ),
        SpecProblemKind::EnumerationUndeclared => (
            codes::SPEC_ENUMERATION_UNDECLARED,
            "declare the enumeration in an [enumerations.<name>] table, or correct the name",
        ),
        SpecProblemKind::GroupUndeclared => (
            codes::SPEC_GROUP_UNDECLARED,
            "declare the variable, or remove it from the group's variables",
        ),
        SpecProblemKind::BadGroup => (
            codes::SPEC_BAD_GROUP,
            "list at least two variables in each group, each once and in one group only, and none with a default, a generated value or a family",
        ),
        SpecProblemKind::BadFamily => (
            codes::SPEC_BAD_FAMILY,
            "give the family no default, list its keys before it is required, make it a setting without a bind or inherited, and give no other variable or family one of its member names",
        ),
        // SpecProblemKind is non_exhaustive, so this arm is required, and a
        // kind that a newer library adds reaches it and reports as UNLISTED.
        // No lint fires on a wildcard that a non_exhaustive enum from
        // another crate requires, so the arm carries no #[expect]; the
        // tests in spec/listed/tests.rs check that every known kind is listed.
        _ => return None,
    };
    Some(Listed { code, hint })
}
