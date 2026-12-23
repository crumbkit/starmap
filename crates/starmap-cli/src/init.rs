//! `starmap init`, which writes a spec with a guess for each variable that
//! the application's source reads.

use std::borrow::Cow;
use std::fmt;
use std::io;
use std::path::Path;

use crumbkit::schemars::{Schema, SchemaGenerator};
use crumbkit::serde::Serializer;
use crumbkit::{Document, Lines, Listing, Row, Shown, Step};
use schemars::JsonSchema;
use serde::Serialize;
use starmap::__private::escaped;
use starmap::Name;

use crate::cli::{InitArgs, SpecFile};
use crate::clippy;
use crate::files;
use crate::scan::{self, Dirs};
use crate::spec::{self, Located, SpecFailure};

#[cfg(test)]
mod tests;

/// The document that `starmap init` prints.
pub(crate) const INIT: Document<Listing<Guess>> = Document::new(
    "starmap",
    "init",
    1,
    "Each variable that src reads, with the guesses that init writes to the spec.",
)
.when_empty("init lists no variables");

/// The variables that the shell and the XDG base directories set, which
/// init guesses are inherited. Every name that starts with `XDG_` is
/// inherited too.
const INHERITED: &[&str] = &["HOME", "PATH", "LANG", "TZ"];

/// The words of a name, between underscores, that make init guess a
/// withheld secret.
const SECRET_WORDS: &[&str] = &["TOKEN", "SECRET", "KEY", "PASSWORD"];

/// The endings of a name that make init guess a type, in the order init
/// tries them.
const TYPE_ENDINGS: &[(&str, &str)] = &[
    ("_PORT", "port"),
    ("_URL", "url"),
    ("_DIR", "path"),
    ("_PATH", "path"),
    ("_FILE", "path"),
    ("_HOME", "path"),
];

/// The first lines of the file that init writes.
const HEADER: &str = "\
# starmap init wrote this file from the variables that the source reads.
# Each value that ends in ? is a guess. Confirm or correct each one, delete
# its ?, and write each purpose. starmap check refuses the file until then.
";

/// One variable that src reads, with the guess for each field that init
/// writes. Each guess ends in `?`, as it does in the file.
#[derive(Debug, Serialize, JsonSchema, Row)]
pub(crate) struct Guess {
    /// The variable's name.
    #[row(column, uncut)]
    name: String,
    /// The guessed type, such as port?.
    #[serde(rename = "type")]
    #[row(column)]
    ty: String,
    /// The guessed unset rule: required? for a setting, and optional? otherwise.
    #[row(column)]
    unset: String,
    /// The guessed show: withheld? for a secret, and shown? otherwise.
    #[row(long)]
    show: String,
    /// The guessed source: setting?, secret? or inherited?.
    #[row(column)]
    source: String,
    /// The places in src that read the variable, such as src/serve.rs:22.
    #[row(column)]
    read_at: Places,
}

/// The places that read a variable. The text separates them with spaces,
/// and the JSON is a list.
#[derive(Debug)]
pub(crate) struct Places(Vec<String>);

impl fmt::Display for Places {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0.join(" "))
    }
}

impl Shown for Places {
    fn json<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }

    fn schema(generator: &mut SchemaGenerator) -> Schema {
        Vec::<String>::json_schema(generator)
    }
}

crumbkit::shown!(Places);

/// Scans the src directory beside the spec path that `--spec` names, and
/// writes a spec there with a guess for each variable that src reads. When
/// `--spec` names a pointer, init scans the pointer's source directories
/// and writes the file that the pointer names. A dry run prints the same
/// guesses and writes nothing.
///
/// init also adds the entries of [`clippy::BANNED`] to each clippy.toml
/// that Clippy reads for a crate whose `.rs` file the scan read, as
/// [`clippy::open`] finds them. `json` says whether the listing prints as
/// JSON, as [`next`] describes.
///
/// # Errors
///
/// Returns a [`crumbkit::Error`] when a file that declares variables is at the
/// spec path already, when the spec cannot be written, when src cannot
/// be scanned, and when a clippy.toml cannot be read, parsed or written.
pub(crate) fn init(
    args: &InitArgs,
    dry_run: bool,
    json: bool,
) -> Result<Listing<Guess>, crumbkit::Error> {
    let path = &args.spec;
    let given = path.display().to_string();
    let located = locate(path)?;
    let file = located.file.display().to_string();
    let exists = || SpecFailure::Exists {
        file: file.clone(),
        pointer: located.pointer.clone(),
    };
    if files::exists(&located.file) {
        return Err(exists().into());
    }
    let scanned = scan::scan_all(&located.src)?;
    // init refuses a clippy.toml that it cannot edit before it writes the
    // spec, so a refused run writes nothing.
    let bans: Vec<clippy::Ban> = clippy::open(path, &scanned.rust)
        .into_iter()
        .collect::<Result<_, _>>()?;
    let banned = clippy::sentences(&bans, dry_run);
    let guesses: Vec<Guess> = scanned
        .reads
        .into_iter()
        .map(|(name, places)| guess(name, places))
        .collect();
    let count = guesses.len();
    let noun = if count == 1 { "variable" } else { "variables" };
    let src = Dirs(&located.src);
    let reads = src.verb("reads", "read");
    let listing = if dry_run {
        Listing::new(guesses, count)
            .note(Lines::new(
                std::iter::once(format!(
                    "{src} {reads} {count} {noun}, and init wrote nothing."
                ))
                .chain(banned),
            ))
            .step(next("Write the file.", &["init"], &given, json))
    } else {
        files::write_new(&located.file, &spec_text(&guesses)).map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                exists()
            } else {
                SpecFailure::Unwritable {
                    file: file.clone(),
                    error,
                }
            }
        })?;
        for ban in bans {
            ban.write(path)?;
        }
        Listing::new(guesses, count)
            .note(Lines::new(
                std::iter::once(format!(
                    "Wrote {} with {count} {noun} that {src} {reads}. Each value marked ? is a guess.",
                    escaped(&file)
                ))
                .chain(banned),
            ))
            .step(next(
                "Check the file, which check refuses until each guess is confirmed and its ? deleted.",
                &["check"],
                &given,
                json,
            ))
    };
    Ok(listing.described(noun))
}

/// Returns the next step `sentence`, which the command at `path` carries out
/// on the spec `given`. No shell reads an escaped path back, so the text of
/// a step leaves the command out when `given` holds a control or invisible
/// character. The JSON document always holds it.
fn next(sentence: &str, path: &'static [&'static str], given: &str, json: bool) -> Step {
    let step = Step::new(sentence);
    if json || matches!(escaped(given), Cow::Borrowed(_)) {
        step.call(SpecFile::call(path, given))
    } else {
        step
    }
}

/// Adds the entries of [`clippy::BANNED`] as [`init`] does, for an
/// application whose spec exists. It reads the file that `--spec` names
/// only to find the source directories, scans them, and leaves the spec
/// as it is. A dry run reports the same entries and writes nothing. The
/// listing has no variable, and its note says what init did to each
/// clippy.toml.
///
/// # Errors
///
/// Returns a [`crumbkit::Error`] when the file that `--spec` names cannot be
/// read, when src cannot be scanned, and when a clippy.toml cannot be
/// read, parsed or written.
pub(crate) fn ban(args: &InitArgs, dry_run: bool) -> Result<Listing<Guess>, crumbkit::Error> {
    let located = spec::locate(&args.spec)?;
    let bans: Vec<clippy::Ban> = clippy::open(&args.spec, &scan::scan_all(&located.src)?.rust)
        .into_iter()
        .collect::<Result<_, _>>()?;
    let banned = clippy::sentences(&bans, dry_run);
    if !dry_run {
        for ban in bans {
            ban.write(&args.spec)?;
        }
    }
    Ok(Listing::new(Vec::new(), 0).note(Lines::new(banned)))
}

/// Returns where init writes the spec that `path` names. A file that
/// exists and is not a pointer is a spec already, so init refuses it,
/// whether or not it parses, and `starmap check` reports its problems.
fn locate(path: &Path) -> Result<Located, SpecFailure> {
    let exists = |pointer| SpecFailure::Exists {
        file: path.display().to_string(),
        pointer,
    };
    if !files::exists(path) {
        return spec::locate(path);
    }
    match spec::locate(path) {
        Ok(located) if located.pointer.is_some() => Ok(located),
        Ok(_) | Err(_) => Err(exists(None)),
    }
}

/// Returns the guesses for the variable `name`, which src reads at
/// `places`. The name decides each guess, by the rules that
/// `INHERITED`, `SECRET_WORDS` and `TYPE_ENDINGS` state. The rules compare
/// the name in upper case, so `shelf_port` gets the guesses of `SHELF_PORT`.
fn guess(name: Name, places: Vec<String>) -> Guess {
    let text = name.as_str();
    let upper = text.to_ascii_uppercase();
    let inherited = INHERITED.contains(&upper.as_str()) || upper.starts_with("XDG_");
    let secret = !inherited && upper.split('_').any(|word| SECRET_WORDS.contains(&word));
    let ty = TYPE_ENDINGS
        .iter()
        .find(|(ending, _)| !secret && upper.ends_with(ending))
        .map_or("string", |(_, ty)| ty);
    let (unset, show, source) = if secret {
        ("optional", "withheld", "secret")
    } else if inherited {
        ("optional", "shown", "inherited")
    } else {
        ("required", "shown", "setting")
    };
    Guess {
        name: text.to_owned(),
        ty: format!("{ty}?"),
        unset: format!("{unset}?"),
        show: format!("{show}?"),
        source: format!("{source}?"),
        read_at: Places(places),
    }
}

/// Returns the text of the spec that holds `guesses`: one table for each
/// variable, with a comment that names the places that read it and a
/// purpose of `?`.
fn spec_text(guesses: &[Guess]) -> String {
    let mut text = HEADER.to_owned();
    for guess in guesses {
        // A name holds only ASCII letters, digits and underscores, so
        // it needs no quotes. A file name may hold a line break, so the
        // comment escapes it.
        let places = guess.read_at.0.join(", ");
        text.push_str(&format!(
            "\n[variables.{}]\n# Read at {}.\npurpose = \"?\"\ntype = \"{}\"\nunset = \"{}\"\nshow = \"{}\"\nsource = \"{}\"\n",
            guess.name,
            places.escape_debug(),
            guess.ty,
            guess.unset,
            guess.show,
            guess.source,
        ));
    }
    text
}
