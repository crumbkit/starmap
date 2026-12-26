//! Reading the `.env` file beside the spec, which `starmap run` takes
//! setting, inherited and provided values from, and the env file that
//! `starmap verify` checks. It is the only module that opens an env file,
//! and apps never read the file themselves.
//!
//! starmap reads a small part of the `.env` format: `NAME=value` lines, an
//! optional `export ` before the name, values in single or double quotes,
//! blank lines and `#` comments. It never expands anything, so every `$`
//! is literal and the process environment is never read. Any other line,
//! such as a value over several lines or an escape in double quotes, is
//! refused.
//!
//! An empty value, such as `NAME=` or `NAME=""`, counts as unset, because
//! `starmap::capture` binds nothing for it. It therefore does not hide a
//! value that the process environment or `--set` gives the same variable.
//! An empty value does set a variable that the spec declares with
//! `presence = true` or `empty = "value"`, so for such a variable an empty
//! value in `.env` is a value, and an empty value in the process
//! environment or `--set` replaces a value from `.env`.

use std::ffi::OsString;
use std::fmt;
use std::io;
use std::path::Path;

use crumbkit::{Failure, Recovery};
use starmap::{Name, Show, Source, Spec};
use zeroize::Zeroizing;

use crate::codes::{DOTENV_SECRET, DOTENV_SYNTAX, DOTENV_UNREADABLE};
use crate::files;

#[cfg(test)]
mod tests;

/// The most bytes that starmap reads of a `.env` file (BASE-34).
pub(crate) const MAX_BYTES: usize = 256 * 1024;

/// The values that `.env` gives the variables of a spec.
#[derive(Debug, Default)]
pub(crate) struct DotEnv {
    /// Each value of a declared variable that `.env` may give, in the
    /// file's order.
    pub(crate) values: Vec<(OsString, OsString)>,
    /// Each name in the file that the spec does not declare.
    pub(crate) undeclared: Vec<String>,
}

/// What an env file holds, as [`entries`] reads it against a spec. It
/// refuses no secret, so the caller decides about one.
#[derive(Debug, Default)]
pub(crate) struct Entries {
    /// Each value of a declared variable that an env file may give, in the
    /// file's order.
    pub(crate) values: Vec<Entry>,
    /// Each line that sets a variable with a secret or generated source, in
    /// the file's order, without its value.
    pub(crate) secrets: Vec<SecretLine>,
    /// Each line whose name the spec does not declare, in the file's order,
    /// without its value.
    pub(crate) undeclared: Vec<UndeclaredLine>,
    /// The number of each line that sets a variable or a member of a family
    /// that the spec declares with `show = "withheld"`, in the file's order.
    /// Every secret and generated variable is withheld, so its line is here
    /// too.
    pub(crate) withheld: Vec<usize>,
}

impl Entries {
    /// Whether a line of the file sets a secret or generated variable. A
    /// name that the spec does not hold can then be part of that secret.
    pub(crate) fn sets_secret(&self) -> bool {
        !self.secrets.is_empty()
    }

    /// Whether a line of the file sets a withheld variable or a member of a
    /// withheld family, also with an empty value. A name that the spec does
    /// not hold can then be part of that value.
    pub(crate) fn sets_withheld(&self) -> bool {
        !self.withheld.is_empty()
    }
}

/// One line of an env file that gives a declared variable a value.
#[derive(Debug)]
pub(crate) struct Entry {
    /// The variable, or the member of a family.
    pub(crate) name: Name,
    /// The value, whose bytes are zeroed when the entry is dropped.
    pub(crate) value: Zeroizing<String>,
    /// The number of the line, counted from 1.
    pub(crate) line: usize,
}

/// One line of an env file that sets a secret or generated variable.
#[derive(Debug)]
pub(crate) struct SecretLine {
    /// The variable.
    pub(crate) name: Name,
    /// The number of the line, counted from 1.
    pub(crate) line: usize,
}

/// One line of an env file whose name the spec does not declare.
#[derive(Debug)]
pub(crate) struct UndeclaredLine {
    /// The name, which is part of a value when a value wraps onto this line.
    pub(crate) name: String,
    /// The number of the line, counted from 1.
    pub(crate) line: usize,
}

/// An env file that starmap refuses.
#[derive(Debug, Failure)]
pub(crate) enum DotEnvFailure {
    /// The file cannot be read, is over [`MAX_BYTES`] or is not UTF-8 text.
    #[failure(
        code = DOTENV_UNREADABLE,
        hint = "make {file} a readable text file of at most 256 KiB",
        alternative = Recovery::Hint(format!("remove {file}")),
        field(at = file.as_str()),
    )]
    Unreadable {
        /// The file, as a path beside the spec.
        file: String,
        /// Why it cannot be read.
        error: io::Error,
    },
    /// A line does not follow the `.env` format.
    #[failure(
        code = DOTENV_SYNTAX,
        hint = "write the line as NAME=value on one line, and put a value that holds spaces, # or quotes in single quotes, without escapes",
        field(at = at.as_str()),
    )]
    Syntax {
        /// The file and the line, such as `.env:4`.
        at: String,
    },
    /// The file sets a secret or generated variable, which only its bind,
    /// the shell or the Keychain supplies.
    #[failure(
        code = DOTENV_SECRET,
        hint = "remove {name} from {file}, and give it a bind in starmap.toml, such as {{ one-password = \"op://vault/item/field\" }}",
        alternative = Recovery::Hint(format!(
            "remove {name} from {file}, and starmap asks for it at a terminal and saves it to the Keychain"
        )),
        field(key = name.as_str()),
        field(at = file.as_str()),
    )]
    Secret {
        /// The variable.
        name: Name,
        /// The file, as a path beside the spec.
        file: String,
    },
}

impl fmt::Display for DotEnvFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable { file, .. } => write!(formatter, "{file} cannot be read"),
            Self::Syntax { at } => write!(formatter, "{at} is not a line of the .env format"),
            Self::Secret { name, file } => write!(
                formatter,
                "{file} sets {name}, which starmap.toml declares as a secret"
            ),
        }
    }
}

impl std::error::Error for DotEnvFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unreadable { error, .. } => Some(error),
            Self::Syntax { .. } | Self::Secret { .. } => None,
        }
    }
}

/// Reads `file`, the `.env` file beside the spec, and returns the values it
/// gives the variables of `spec`. A missing file gives no values. The
/// file's bytes and the value of each refused secret are zeroed once read.
///
/// # Errors
///
/// Returns every variable of `spec` with a secret or generated source that
/// the file sets, or the one failure of a file that cannot be read or
/// parsed.
pub(crate) fn read(file: &Path, spec: &Spec) -> Result<DotEnv, Vec<DotEnvFailure>> {
    let entries = match entries(file, spec) {
        Ok(entries) => entries,
        Err(DotEnvFailure::Unreadable { error, .. }) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(DotEnv::default());
        }
        Err(failure) => return Err(vec![failure]),
    };
    if entries.sets_secret() {
        let file = file.display().to_string();
        let refused = entries.secrets.into_iter();
        Err(refused
            .map(|SecretLine { name, .. }| DotEnvFailure::Secret {
                name,
                file: file.clone(),
            })
            .collect())
    } else {
        let undeclared = entries.undeclared.into_iter();
        Ok(DotEnv {
            values: entries.values.iter().map(Entry::pair).collect(),
            undeclared: undeclared.map(|entry| entry.name).collect(),
        })
    }
}

impl Entry {
    /// Returns the variable and its value as [`starmap::capture`] takes
    /// them.
    pub(crate) fn pair(&self) -> (OsString, OsString) {
        (
            OsString::from(self.name.as_str()),
            OsString::from(self.value.as_str()),
        )
    }
}

/// Reads the env file `file` and returns what it holds for `spec`. The
/// file's bytes and the value of each secret are zeroed once read.
///
/// # Errors
///
/// Returns [`DotEnvFailure::Unreadable`] for a file that is missing, cannot
/// be read, is over [`MAX_BYTES`] or is not UTF-8 text, and
/// [`DotEnvFailure::Syntax`] for the first line that does not follow the
/// `.env` format.
pub(crate) fn entries(file: &Path, spec: &Spec) -> Result<Entries, DotEnvFailure> {
    let shown = file.display().to_string();
    let bytes = match files::read_capped(file, MAX_BYTES) {
        Ok(bytes) => Zeroizing::new(bytes),
        Err(error) if error.kind() == io::ErrorKind::FileTooLarge => {
            let error = io::Error::other("the file is over 256 KiB");
            return Err(DotEnvFailure::Unreadable { file: shown, error });
        }
        Err(error) => return Err(DotEnvFailure::Unreadable { file: shown, error }),
    };
    let Ok(text) = std::str::from_utf8(&bytes) else {
        let error = io::Error::other("the file is not UTF-8 text");
        return Err(DotEnvFailure::Unreadable { file: shown, error });
    };
    let mut entries = Entries::default();
    for (index, text) in text.lines().enumerate() {
        let line = index + 1;
        let Some((key, value)) = entry(text).map_err(|()| DotEnvFailure::Syntax {
            at: format!("{shown}:{line}"),
        })?
        else {
            continue;
        };
        // A member of a family is declared by its family, whose source is
        // never a secret.
        let declared = key.parse::<Name>().ok().and_then(|name| {
            let variable = spec.declared(&name)?.variable();
            let secret = matches!(
                variable.source(),
                Source::Secret { .. } | Source::Generated { .. }
            );
            let withheld = variable.show() == Show::Withheld;
            Some((name, secret, withheld))
        });
        if let Some((_, _, true)) = declared {
            entries.withheld.push(line);
        }
        match declared.map(|(name, secret, _)| (name, secret)) {
            None => entries.undeclared.push(UndeclaredLine {
                name: key.to_owned(),
                line,
            }),
            Some((name, true)) => entries.secrets.push(SecretLine { name, line }),
            Some((name, false)) => entries.values.push(Entry {
                name,
                value: Zeroizing::new(value.to_owned()),
                line,
            }),
        }
    }
    Ok(entries)
}

/// Returns the name and value of one line of `.env`, or `None` for a
/// blank line or a comment. The value is the text between its quotes, or
/// the unquoted text before a `#` that follows whitespace, with
/// whitespace trimmed.
///
/// # Errors
///
/// Returns `Err` for a line that is not in the format starmap reads.
fn entry(line: &str) -> Result<Option<(&str, &str)>, ()> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return Ok(None);
    }
    let line = line.strip_prefix("export ").unwrap_or(line);
    let (key, raw) = line.split_once('=').ok_or(())?;
    let key = key.trim();
    let named = key
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !named {
        return Err(());
    }
    let raw = raw.trim();
    let quoted = ['\'', '"']
        .into_iter()
        .find_map(|quote| raw.strip_prefix(quote).map(|inner| (quote, inner)));
    let value = match quoted {
        Some((quote, inner)) => {
            let (value, rest) = inner.split_once(quote).ok_or(())?;
            let rest = rest.trim_start();
            if (quote == '"' && value.contains('\\')) || !(rest.is_empty() || rest.starts_with('#'))
            {
                return Err(());
            }
            value
        }
        None => {
            let comment = raw.char_indices().find(|&(at, c)| {
                c == '#'
                    && raw
                        .get(..at)
                        .is_some_and(|before| before.ends_with(char::is_whitespace))
            });
            let value = comment
                .and_then(|(at, _)| raw.get(..at))
                .unwrap_or(raw)
                .trim_end();
            if value.contains(['\'', '"']) {
                return Err(());
            }
            value
        }
    };
    Ok(Some((key, value)))
}
