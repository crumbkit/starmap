//! The failure codes of the `starmap` command. Each code has the form
//! `starmap::<area>::<name>`, where the area is a noun from starmap's
//! domain (CLI-3).

use crumbkit::Code;

/// No file is at the spec path.
pub const SPEC_NOT_FOUND: Code<'static> = Code::from_spelling("starmap::spec::not_found");
/// The spec file exists and cannot be read, such as a directory.
pub const SPEC_UNREADABLE: Code<'static> = Code::from_spelling("starmap::spec::unreadable");
/// `init` finds a file at the spec path already.
pub const SPEC_EXISTS: Code<'static> = Code::from_spelling("starmap::spec::exists");
/// `init` cannot create or write the spec file.
pub const SPEC_UNWRITABLE: Code<'static> = Code::from_spelling("starmap::spec::unwritable");
/// The spec file is over 256 KiB.
pub const SPEC_TOO_LARGE: Code<'static> = Code::from_spelling("starmap::spec::too_large");
/// The spec file is not valid TOML, or not UTF-8 text.
pub const SPEC_SYNTAX: Code<'static> = Code::from_spelling("starmap::spec::syntax");
/// A table holds a key that starmap does not know.
pub const SPEC_UNKNOWN_FIELD: Code<'static> = Code::from_spelling("starmap::spec::unknown_field");
/// A table lacks a key it needs.
pub const SPEC_MISSING_FIELD: Code<'static> = Code::from_spelling("starmap::spec::missing_field");
/// A value has the wrong TOML type or is not one its key takes.
pub const SPEC_BAD_VALUE: Code<'static> = Code::from_spelling("starmap::spec::bad_value");
/// A variable name is not ASCII letters, digits and underscores.
pub const SPEC_BAD_NAME: Code<'static> = Code::from_spelling("starmap::spec::bad_name");
/// A value still ends in the `?` that `starmap init` wrote.
pub const SPEC_GUESS: Code<'static> = Code::from_spelling("starmap::spec::guess");
/// A default does not fit the variable's type.
pub const SPEC_BAD_DEFAULT: Code<'static> = Code::from_spelling("starmap::spec::bad_default");
/// An integer's minimum is above its maximum.
pub const SPEC_BAD_RANGE: Code<'static> = Code::from_spelling("starmap::spec::bad_range");
/// A string's pattern is over 1024 bytes or does not compile.
pub const SPEC_BAD_PATTERN: Code<'static> = Code::from_spelling("starmap::spec::bad_pattern");
/// An enumeration or a url type's scheme list has no values, or repeats one.
pub const SPEC_EMPTY_ENUMERATION: Code<'static> =
    Code::from_spelling("starmap::spec::empty_enumeration");
/// A secret or generated variable is shown.
pub const SPEC_SHOWN_SECRET: Code<'static> = Code::from_spelling("starmap::spec::shown_secret");
/// A withheld variable has a type other than string, with or without a
/// pattern.
pub const SPEC_WITHHELD_TYPE: Code<'static> = Code::from_spelling("starmap::spec::withheld_type");
/// A withheld variable has a default.
pub const SPEC_WITHHELD_DEFAULT: Code<'static> =
    Code::from_spelling("starmap::spec::withheld_default");
/// A bind does not fit the variable's source.
pub const SPEC_BIND_MISMATCH: Code<'static> = Code::from_spelling("starmap::spec::bind_mismatch");
/// `bytes` lies outside 16 to 1024, or is on a variable that is not
/// generated.
pub const SPEC_BAD_BYTES: Code<'static> = Code::from_spelling("starmap::spec::bad_bytes");
/// A path template names an unknown placeholder.
pub const SPEC_UNKNOWN_PLACEHOLDER: Code<'static> =
    Code::from_spelling("starmap::spec::unknown_placeholder");
/// `[mode]` names a variable the file does not declare.
pub const SPEC_MODE_UNDECLARED: Code<'static> =
    Code::from_spelling("starmap::spec::mode_undeclared");
/// The mode variable is not a setting or inherited variable.
pub const SPEC_MODE_SOURCE: Code<'static> = Code::from_spelling("starmap::spec::mode_source");
/// A file points to another file with `spec` and declares variables too.
pub const SPEC_POINTER_DECLARES: Code<'static> =
    Code::from_spelling("starmap::spec::pointer_declares");
/// A pointer names a file that is a pointer too.
pub const SPEC_POINTER_CHAIN: Code<'static> = Code::from_spelling("starmap::spec::pointer_chain");
/// A pointer's `spec` or an entry of its `src` holds a control or invisible
/// character.
pub const SPEC_BAD_PATH: Code<'static> = Code::from_spelling("starmap::spec::bad_path");
/// A variable's type names an enumeration the file does not declare.
pub const SPEC_ENUMERATION_UNDECLARED: Code =
    Code::from_spelling("starmap::spec::enumeration_undeclared");
/// A group lists a variable the file does not declare.
pub const SPEC_GROUP_UNDECLARED: Code<'static> =
    Code::from_spelling("starmap::spec::group_undeclared");
/// A group lists fewer than two variables, repeats one, shares one with
/// another group, or lists one with a default or a generated value.
pub const SPEC_BAD_GROUP: Code<'static> = Code::from_spelling("starmap::spec::bad_group");
/// A family has a default, is open and required, lists no keys, repeats or
/// overlong keys, has a source that needs a bind per member, or shares a
/// member with a variable or another family.
pub const SPEC_BAD_FAMILY: Code<'static> = Code::from_spelling("starmap::spec::bad_family");
/// `explain` names a variable that the spec does not declare.
pub const VARIABLE_UNKNOWN: Code<'static> = Code::from_spelling("starmap::variable::unknown");
/// `check` finds source code that reads a variable the spec does not
/// declare.
pub const VARIABLE_UNDECLARED: Code<'static> = Code::from_spelling("starmap::variable::undeclared");
/// `check` finds source code that builds a variable's name with `format!`
/// from a prefix that the spec declares no family for.
pub const FAMILY_UNDECLARED: Code<'static> = Code::from_spelling("starmap::family::undeclared");
/// A file or directory under `src` cannot be read as Rust source.
pub const SOURCE_UNREADABLE: Code<'static> = Code::from_spelling("starmap::source::unreadable");
/// `check` finds that the application's clippy.toml does not disallow a
/// method of the standard library that reads the environment.
pub const CLIPPY_UNBANNED: Code<'static> = Code::from_spelling("starmap::clippy::unbanned");
/// The application's clippy.toml cannot be read, is over 256 KiB, is not
/// UTF-8 text or valid TOML, or its `disallowed-methods` is not an array.
pub const CLIPPY_INVALID: Code<'static> = Code::from_spelling("starmap::clippy::invalid");
/// `init` cannot create or write the application's clippy.toml.
pub const CLIPPY_UNWRITABLE: Code<'static> = Code::from_spelling("starmap::clippy::unwritable");
/// `diff` runs in a directory that is not in a git repository.
pub const REVISION_NO_REPOSITORY: Code<'static> =
    Code::from_spelling("starmap::revision::no_repository");
/// `diff` names a revision that names no commit.
pub const REVISION_NOT_FOUND: Code<'static> = Code::from_spelling("starmap::revision::not_found");
/// git cannot start, or cannot read the revision that `diff` names.
pub const REVISION_UNREADABLE: Code<'static> = Code::from_spelling("starmap::revision::unreadable");

/// An env file sets a secret or generated variable, which only a bind
/// supplies.
pub const DOTENV_SECRET: Code<'static> = Code::from_spelling("starmap::dotenv::secret");
/// An env file holds a line that the `.env` format does not allow.
pub const DOTENV_SYNTAX: Code<'static> = Code::from_spelling("starmap::dotenv::syntax");
/// An env file cannot be read, is over 256 KiB or is not UTF-8 text. A
/// missing `.env` is no failure of `run`, and a missing file that `verify`
/// is given is one.
pub const DOTENV_UNREADABLE: Code<'static> = Code::from_spelling("starmap::dotenv::unreadable");
/// The env file that `verify` checks decides another mode than `--mode`
/// names.
pub const DOTENV_MODE_DIFFERS: Code<'static> = Code::from_spelling("starmap::dotenv::mode_differs");
/// `--set` gives a value to a secret or generated variable.
pub const VARIABLE_SECRET: Code<'static> = Code::from_spelling("starmap::variable::secret");
/// A required variable has no value in the mode of the check.
pub const VARIABLE_MISSING: Code<'static> = Code::from_spelling("starmap::variable::missing");
/// A variable's value does not fit its type.
pub const VARIABLE_INVALID: Code<'static> = Code::from_spelling("starmap::variable::invalid");
/// A variable is unset, and other members of its group are set.
pub const GROUP_INCOMPLETE: Code<'static> = Code::from_spelling("starmap::group::incomplete");
/// A variable's name is the prefix of a listed family and a key that the
/// family does not list.
pub const FAMILY_UNLISTED_KEY: Code<'static> = Code::from_spelling("starmap::family::unlisted_key");
/// No provider of a provided variable's kind is present, and nothing else
/// gives it a value.
pub const BIND_NO_PROVIDER: Code<'static> = Code::from_spelling("starmap::bind::no_provider");
/// A path bind names a place that `run` has no directory for.
pub const BIND_NO_PLACE: Code<'static> = Code::from_spelling("starmap::bind::no_place");
/// A required secret has no bind. `run` reports it when the shell and the
/// Keychain hold no value either and no person can type one, and `verify`
/// reports it always, because an env file never gives a secret.
pub const SECRET_UNBOUND: Code<'static> = Code::from_spelling("starmap::secret::unbound");
/// A secret store could not return a secret: it is locked, has no such
/// item, was refused, is missing on this platform, failed, or did not
/// answer in time. The message names which.
pub const SECRET_UNREADABLE: Code<'static> = Code::from_spelling("starmap::secret::unreadable");
/// `auth` could not locate, inspect, write or remove the local token file.
pub const AUTH_IO: Code<'static> = Code::from_spelling("starmap::auth::io");
/// `auth setup` received an empty 1Password service-account token.
pub const AUTH_TOKEN_EMPTY: Code<'static> = Code::from_spelling("starmap::auth::token_empty");
/// `auth setup` failed while running the 1Password CLI (`op`).
pub const AUTH_OP_FAILED: Code<'static> = Code::from_spelling("starmap::auth::op_failed");

/// Every code above.
pub const ALL: &[Code<'static>] = &[
    SPEC_NOT_FOUND,
    SPEC_UNREADABLE,
    SPEC_EXISTS,
    SPEC_UNWRITABLE,
    SPEC_TOO_LARGE,
    SPEC_SYNTAX,
    SPEC_UNKNOWN_FIELD,
    SPEC_MISSING_FIELD,
    SPEC_BAD_VALUE,
    SPEC_BAD_NAME,
    SPEC_GUESS,
    SPEC_BAD_DEFAULT,
    SPEC_BAD_RANGE,
    SPEC_BAD_PATTERN,
    SPEC_EMPTY_ENUMERATION,
    SPEC_SHOWN_SECRET,
    SPEC_WITHHELD_TYPE,
    SPEC_WITHHELD_DEFAULT,
    SPEC_BIND_MISMATCH,
    SPEC_BAD_BYTES,
    SPEC_UNKNOWN_PLACEHOLDER,
    SPEC_MODE_UNDECLARED,
    SPEC_MODE_SOURCE,
    SPEC_POINTER_DECLARES,
    SPEC_POINTER_CHAIN,
    SPEC_BAD_PATH,
    SPEC_ENUMERATION_UNDECLARED,
    SPEC_GROUP_UNDECLARED,
    SPEC_BAD_GROUP,
    SPEC_BAD_FAMILY,
    VARIABLE_UNKNOWN,
    VARIABLE_UNDECLARED,
    FAMILY_UNDECLARED,
    SOURCE_UNREADABLE,
    CLIPPY_UNBANNED,
    CLIPPY_INVALID,
    CLIPPY_UNWRITABLE,
    REVISION_NO_REPOSITORY,
    REVISION_NOT_FOUND,
    REVISION_UNREADABLE,
    DOTENV_SECRET,
    DOTENV_SYNTAX,
    DOTENV_UNREADABLE,
    DOTENV_MODE_DIFFERS,
    VARIABLE_SECRET,
    VARIABLE_MISSING,
    VARIABLE_INVALID,
    GROUP_INCOMPLETE,
    FAMILY_UNLISTED_KEY,
    BIND_NO_PROVIDER,
    BIND_NO_PLACE,
    SECRET_UNBOUND,
    SECRET_UNREADABLE,
    AUTH_IO,
    AUTH_TOKEN_EMPTY,
    AUTH_OP_FAILED,
];
