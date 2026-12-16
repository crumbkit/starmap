//! `starmap verify`, which checks that an env file gives an application
//! what its spec requires in a mode.
//!
//! The values come from the env file alone. [`starmap::check`] judges them,
//! and verify then leaves out each finding of a variable that something
//! else supplies when the program starts. It prints names and line numbers
//! from the file and no value: it never reads the quote of a finding, which
//! holds a shown value, or the mode's note, which holds the value of the
//! mode variable. When the file sets a withheld variable, verify prints no
//! name that only the file holds, because the name can be part of the
//! withheld value.

use std::fmt;
use std::io;

use crumbkit::{Document, Failure, Prose};
use schemars::JsonSchema;
use serde::Serialize;
use starmap::__private::escaped;
use starmap::Mode;

use crate::check::ModeWord;
use crate::cli::VerifyArgs;
use crate::codes::DOTENV_UNREADABLE;
use crate::dotenv::{self, DotEnvFailure, Entry};
use crate::spec;

mod finding;
mod judged;
mod outside;

use finding::{Files, Finding};
use judged::{Judged, Judgement, Origins};

/// The document that `starmap verify` prints.
pub(crate) const VERIFY: Document<Prose<Verified, Finding>> = Document::new(
    "starmap",
    "verify",
    1,
    "An env file checked against a spec: both paths, the spec's digest and number of variables, the mode, and the names that the spec does not declare or the numbers of the lines that hold them.",
);

/// An env file that was checked against a spec.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Verified {
    /// The path of the env file, as the caller gave it.
    file: String,
    /// The path of the file that declares the variables: the file the caller gave, or the file its pointer names.
    spec: String,
    /// The SHA-256 digest of the spec's canonical form, as `sha256:<hex>`.
    digest: String,
    /// The mode the file was checked for: the one that `--mode` names, or the one that the file decides.
    mode: ModeWord,
    /// How many variables the spec declares.
    variables: u64,
    /// The names that the env file sets and the spec does not declare, which are no failure. Empty when the file sets a withheld variable or a member of a withheld family.
    undeclared: Vec<String>,
    /// The numbers of the lines whose names are left out, because each can be part of a withheld value that the file sets: each line that sets a name the spec does not declare, and, when the file sets a secret or a generated variable, each line that sets a refused member of a family whose key the spec does not list. Empty when the file sets no withheld variable.
    unnamed: Vec<usize>,
    /// Where each declared variable gets its value, when the file satisfies
    /// the spec.
    #[serde(skip)]
    origins: Option<Origins>,
}

/// Prints one sentence that says whether the file satisfies the spec, and
/// a second that counts where the variables come from when it does. A path
/// shows its control and invisible characters escaped, and the JSON document
/// holds it as it is.
impl fmt::Display for Verified {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            file,
            spec,
            variables,
            ..
        } = self;
        let (file, spec) = (escaped(file), escaped(spec));
        let mode = match self.mode {
            ModeWord::Local => Mode::Local,
            ModeWord::Production => Mode::Production,
        };
        let Some(origins) = &self.origins else {
            return write!(formatter, "{file} does not satisfy {spec} in {mode} mode.");
        };
        let one_or = |count, one, many| if count == 1 { one } else { many };
        write!(
            formatter,
            "{file} satisfies {spec} in {mode} mode. Of {variables} declared {}, the file sets {}, {} {} supplied when the program starts, {} {} and {} {} unset.",
            one_or(*variables, "variable", "variables"),
            origins.file,
            origins.supplied,
            one_or(origins.supplied, "is", "are"),
            origins.default,
            one_or(origins.default, "takes its default", "take their defaults"),
            origins.unset,
            one_or(origins.unset, "stays", "stay"),
        )
    }
}

/// An env file that `starmap verify` cannot check.
#[derive(Debug, Failure)]
pub(crate) enum EnvFileFailure {
    /// The file is missing, cannot be read, is too large or is not text.
    #[failure(
        code = DOTENV_UNREADABLE,
        hint = "give --env-file a readable text file of at most 256 KiB",
        field(at = file.as_str()),
    )]
    Unreadable {
        /// The file, as the caller gave it.
        file: String,
        /// Why it cannot be read.
        error: io::Error,
    },
    /// A line does not follow the `.env` format.
    #[failure(forward)]
    Line(DotEnvFailure),
}

impl fmt::Display for EnvFileFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable { file, .. } => write!(formatter, "{file} cannot be read"),
            Self::Line(failure) => failure.fmt(formatter),
        }
    }
}

impl std::error::Error for EnvFileFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unreadable { error, .. } => Some(error),
            Self::Line(failure) => failure.source(),
        }
    }
}

impl From<DotEnvFailure> for EnvFileFailure {
    fn from(failure: DotEnvFailure) -> Self {
        match failure {
            DotEnvFailure::Unreadable { file, error } => Self::Unreadable { file, error },
            failure => Self::Line(failure),
        }
    }
}

/// Reads the spec that `--spec` names, through its pointer when it holds
/// one, and the env file that `--env-file` names, and checks the file's
/// values in the mode that `--mode` names, or else in the mode that they
/// decide. The note names each variable of the file that the spec does not
/// declare, or gives only the line numbers when the file sets a withheld
/// variable.
///
/// # Errors
///
/// Returns a [`crumbkit::Error`] when the spec or the env file cannot be
/// read or parsed. Each reason why the file does not satisfy the spec is a
/// failure of the result.
pub(crate) fn verify(args: &VerifyArgs) -> Result<Prose<Verified, Finding>, crumbkit::Error> {
    let spec::Opened { spec, located } = spec::open(&args.file.spec)?;
    let entries = dotenv::entries(&args.env_file, &spec).map_err(EnvFileFailure::from)?;
    let files = Files {
        env: args.env_file.display().to_string(),
        spec: located.file.display().to_string(),
        given: args.file.spec.display().to_string(),
    };
    let bindings = starmap::capture(&spec, entries.values.iter().map(Entry::pair));
    let decided = starmap::mode(&spec, &bindings);
    let judged = Judged {
        spec: &spec,
        entries: &entries,
        bindings: &bindings,
        mode: args.mode.unwrap_or(decided),
        files: &files,
    };
    let Judgement { findings, outside } = judged.judge(decided);
    let note = outside.note(&files);
    let (undeclared, unnamed) = outside.into_lists();
    let verified = Verified {
        file: files.env.clone(),
        spec: files.spec.clone(),
        digest: spec.digest().to_string(),
        mode: judged.mode.into(),
        variables: u64::try_from(spec.variables().count()).unwrap_or(u64::MAX),
        undeclared,
        unnamed,
        origins: findings.is_empty().then(|| judged.origins()),
    };
    let prose = Prose::with_failures(verified, findings);
    Ok(match note {
        Some(note) => prose.note(note),
        None => prose,
    })
}
