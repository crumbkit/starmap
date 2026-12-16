use std::collections::BTreeSet;

use crumbkit::Spelling;
use starmap::SpecProblemKind;

use super::{Listed, UNLISTED, listed};
use crate::codes;

/// Every kind of spec problem that the starmap library declares.
/// `SpecProblemKind` is `#[non_exhaustive]`, so the compiler cannot check
/// this list; the test of the declared codes below catches a kind it lacks
/// once `codes` declares that kind's code.
const KINDS: [SpecProblemKind; 26] = [
    SpecProblemKind::TooLarge,
    SpecProblemKind::Syntax,
    SpecProblemKind::UnknownField,
    SpecProblemKind::MissingField,
    SpecProblemKind::BadValue,
    SpecProblemKind::BadName,
    SpecProblemKind::Guess,
    SpecProblemKind::BadDefault,
    SpecProblemKind::BadRange,
    SpecProblemKind::BadPattern,
    SpecProblemKind::EmptyEnumeration,
    SpecProblemKind::ShownSecret,
    SpecProblemKind::WithheldType,
    SpecProblemKind::WithheldDefault,
    SpecProblemKind::BindMismatch,
    SpecProblemKind::BadBytes,
    SpecProblemKind::UnknownPlaceholder,
    SpecProblemKind::ModeUndeclared,
    SpecProblemKind::ModeSource,
    SpecProblemKind::PointerDeclares,
    SpecProblemKind::PointerChain,
    SpecProblemKind::BadPath,
    SpecProblemKind::EnumerationUndeclared,
    SpecProblemKind::GroupUndeclared,
    SpecProblemKind::BadGroup,
    SpecProblemKind::BadFamily,
];

#[test]
fn every_problem_kind_is_listed_with_its_own_code_spelled_as_the_library_spells_it() {
    let mut spellings = BTreeSet::new();
    for kind in KINDS {
        let Some(listed) = listed(kind) else {
            panic!("{kind:?} falls through to the unlisted arm");
        };
        let spelling = Spelling::COLONS.spell(listed.code);
        assert_eq!(spelling, kind.code(), "{kind:?}");
        assert!(!listed.hint.is_empty(), "{kind:?}");
        assert!(spellings.insert(spelling), "{kind:?} shares its code");
    }
}

#[test]
fn every_spec_problem_code_the_command_declares_is_the_code_of_a_problem_kind() {
    // These codes report a file that cannot be found, read or written,
    // which no problem kind describes.
    let file_codes = [
        codes::SPEC_NOT_FOUND,
        codes::SPEC_UNREADABLE,
        codes::SPEC_EXISTS,
        codes::SPEC_UNWRITABLE,
    ];
    let declared: BTreeSet<String> = codes::ALL
        .iter()
        .filter(|code| !file_codes.contains(code))
        .map(|code| Spelling::COLONS.spell(*code))
        .filter(|spelling| spelling.starts_with("starmap::spec::"))
        .collect();
    let kinds: BTreeSet<String> = KINDS.iter().map(|kind| kind.code().to_owned()).collect();
    assert_eq!(declared, kinds);
}

#[test]
fn a_kind_the_command_does_not_list_reports_as_a_syntax_problem() {
    assert_eq!(
        UNLISTED,
        Listed {
            code: codes::SPEC_SYNTAX,
            hint: "fix the line the failure points at",
        }
    );
}
