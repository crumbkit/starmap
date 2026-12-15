//! The `one-password` feature: a [`Resolver`] that reads 1Password
//! references with the 1Password CLI, all of a resolution's references
//! with one `op inject` where it can, and each other one with `op read`.

use std::collections::HashMap;
use std::fmt;
use std::io;
use std::mem;
use std::path::PathBuf;
use std::process::ExitStatus;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::{self, ThreadId};
use std::time::Instant;

use starmap::{Secret, SecretRef};
use zeroize::Zeroizing;

use crate::process::{self, OUTPUT_LIMIT, OpRun};
use crate::{Lookup, Resolver, SecretError};

mod batch;
#[cfg(test)]
mod tests;

use batch::{Template, batchable};

/// A [`Resolver`] that reads a secret variable's `op://` reference with the
/// 1Password CLI. It leaves every other lookup, such as a generated value,
/// to another resolver.
///
/// [`Resolver::prepare`] reads every reference that a template can hold
/// with one `op inject`, so one 1Password prompt covers them, and keeps
/// each value until [`Resolver::resolve`] takes it or
/// [`Resolver::finish`] drops it. `resolve` reads any other reference with
/// its own `op read`.
///
/// What `prepare` readies belongs to the thread that called it, so
/// resolutions that share one `OnePassword` on several threads each keep
/// their own values.
///
/// ```no_run
/// use std::path::PathBuf;
/// use std::time::{Duration, Instant};
///
/// use starmap_resolve::{Context, OnePassword, Places, resolve};
///
/// # let spec = starmap::Spec::parse("")?;
/// # let caller = starmap::Bindings::new();
/// let one_password = OnePassword::new(PathBuf::from("op"));
/// let deadline = Instant::now() + Duration::from_secs(30);
/// let context = Context::new(Places::new(PathBuf::from(".")), &caller, deadline)
///     .resolver(&one_password);
/// let resolution = resolve(&spec, starmap::Mode::Local, &context);
/// # Ok::<(), starmap::SpecError>(())
/// ```
pub struct OnePassword {
    program: PathBuf,
    prepared: Mutex<HashMap<ThreadId, Prepared>>,
}

/// What [`OnePassword::prepare`] readied for the lookups of one
/// resolution.
#[derive(Default)]
struct Prepared {
    /// The entries of each reference, one for each lookup that names it.
    entries: HashMap<String, Vec<Entry>>,
    /// The failure that ends every read still to come, once `op` reported
    /// that 1Password is locked, that the person dismissed its prompt, or
    /// that the deadline passed. A further run would only show the person
    /// another prompt.
    stopped: Option<Stop>,
}

impl Prepared {
    /// Adds `entry` for one lookup of `reference`.
    fn add(&mut self, reference: &str, entry: Entry) {
        self.entries
            .entry(reference.to_owned())
            .or_default()
            .push(entry);
    }
}

/// What a prepared lookup returns.
enum Entry {
    /// The value that `op inject` printed.
    Value(Secret),
    /// The reference is read with its own `op read`, unless the
    /// preparation has stopped.
    Read,
    /// The batch failed in a way that another run would not mend, such as
    /// output over its limit, and this message says how. It names no value.
    Failed(String),
}

/// A failure that ends the reads of a preparation. It names the three
/// variants of [`SecretError`] that end a preparation, and exists because
/// `SecretError` is neither `Copy` nor `Clone`, since `Program` holds an
/// `io::Error`, while each read still to come returns the same failure.
#[derive(Debug, Clone, Copy)]
enum Stop {
    Locked,
    Denied,
    Deadline,
}

impl Stop {
    /// Returns the stop that `error` brings, if any.
    fn of(error: &SecretError) -> Option<Self> {
        match error {
            SecretError::Locked => Some(Self::Locked),
            SecretError::Denied => Some(Self::Denied),
            SecretError::Deadline => Some(Self::Deadline),
            _ => None,
        }
    }

    fn error(self) -> SecretError {
        match self {
            Self::Locked => SecretError::Locked,
            Self::Denied => SecretError::Denied,
            Self::Deadline => SecretError::Deadline,
        }
    }
}

impl fmt::Debug for OnePassword {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OnePassword")
            .field("program", &self.program)
            .finish_non_exhaustive()
    }
}

impl OnePassword {
    /// Returns a resolver that runs `program` as the 1Password CLI. A bare
    /// name such as `op` is found on the `PATH` of the process that runs
    /// starmap, and the host trusts whoever installed the program it names.
    #[must_use]
    pub fn new(program: PathBuf) -> Self {
        Self {
            program,
            prepared: Mutex::default(),
        }
    }

    /// Returns what [`Resolver::prepare`] readied on each thread. A thread
    /// that panicked while it held the lock leaves entries that are still
    /// whole, so the lock is taken anyway.
    fn prepared(&self) -> MutexGuard<'_, HashMap<ThreadId, Prepared>> {
        self.prepared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads every reference of `batch` with one `op inject` by
    /// `deadline`, and returns an entry for each, in order, and the stop
    /// that the run brought, if any.
    ///
    /// A batch that `op` reports as not found, or that could not start
    /// `op` at all, leaves each reference to its own `op read`, which names
    /// the reference that failed. A locked store, a dismissed prompt or the
    /// deadline stops every read. Any other failure is final for each
    /// reference of the batch, and its message holds the last line `op`
    /// printed on standard error, because a retry could show the person
    /// another prompt. So are output over the limit and output that does
    /// not split into one value for each reference.
    fn inject(&self, batch: &[&str], deadline: Instant) -> (Vec<Entry>, Option<Stop>) {
        let Ok(template) = Template::new(batch) else {
            // Without random markers there is no template, and nothing
            // was asked of 1Password yet.
            return (batch.iter().map(|_| Entry::Read).collect(), None);
        };
        let run = process::op_inject(
            &self.program,
            template.text().to_owned(),
            batch.len(),
            deadline,
        );
        outcome(&template, batch.len(), run)
    }

    /// Reads `reference` with its own `op read` by `deadline`.
    fn read(&self, reference: &str, deadline: Instant) -> Result<Secret, SecretError> {
        match process::op_read(&self.program, reference, deadline).map_err(SecretError::Program)? {
            OpRun::Printed(bytes) => text(bytes, "op read"),
            OpRun::Failed { status, message } => Err(failure("op read", status, &message)),
            OpRun::TooLong => Err(invalid(format!(
                "op read printed more than {} KiB",
                OUTPUT_LIMIT / 1024
            ))),
            OpRun::Deadline => Err(SecretError::Deadline),
            OpRun::NotStarted(error) => Err(SecretError::Program(error)),
        }
    }
}

impl Resolver for OnePassword {
    /// Reads every [`SecretRef::OnePassword`] reference of `lookups` that a
    /// template can hold with one `op inject` by `deadline`, and leaves
    /// each other one to its own `op read`. One reference alone is left to
    /// `op read`. It replaces whatever an earlier `prepare` readied.
    fn prepare(&self, lookups: &[Lookup<'_>], deadline: Instant) {
        let mut prepared = Prepared::default();
        let mut batch = Vec::new();
        for lookup in lookups {
            if let Lookup::Reference {
                reference: SecretRef::OnePassword(reference),
                ..
            } = lookup
            {
                let reference = reference.as_str();
                if batchable(reference) {
                    batch.push(reference);
                } else {
                    prepared.add(reference, Entry::Read);
                }
            }
        }
        match batch.as_slice() {
            [] => {}
            [reference] => prepared.add(reference, Entry::Read),
            _ => {
                let (entries, stopped) = self.inject(&batch, deadline);
                for (reference, entry) in batch.iter().zip(entries) {
                    prepared.add(reference, entry);
                }
                prepared.stopped = stopped;
            }
        }
        self.prepared().insert(thread::current().id(), prepared);
    }

    /// Drops every value that `prepare` readied on this thread and
    /// `resolve` did not take, which zeroes it, and forgets a stop.
    fn finish(&self) {
        self.prepared().remove(&thread::current().id());
    }

    /// Returns the value that [`Resolver::prepare`] readied for a
    /// [`SecretRef::OnePassword`] reference, or reads it with `op read` by
    /// `deadline` and returns what `op` printed, unchanged.
    ///
    /// # Errors
    ///
    /// Returns [`SecretError::Unsupported`] for any other lookup,
    /// [`SecretError::Locked`] when `op` is signed out,
    /// [`SecretError::NotFound`] when the reference names no vault, item or
    /// field, [`SecretError::Denied`] when the person dismissed the
    /// 1Password prompt, [`SecretError::Deadline`] when `op` has not
    /// finished by `deadline`, and [`SecretError::Program`] for any other
    /// failure, such as output that is not UTF-8 or is over 64 KiB. Once a
    /// prepared reference is locked, denied or past the deadline, every
    /// other prepared reference returns the same error without running
    /// `op` again.
    fn resolve(&self, lookup: Lookup<'_>, deadline: Instant) -> Result<Secret, SecretError> {
        let Lookup::Reference {
            reference: SecretRef::OnePassword(reference),
            ..
        } = lookup
        else {
            return Err(SecretError::Unsupported);
        };
        if Instant::now() >= deadline {
            return Err(SecretError::Deadline);
        }
        let reference = reference.as_str();
        let thread = thread::current().id();
        let (entry, stopped) = match self.prepared().get_mut(&thread) {
            Some(prepared) => (
                prepared.entries.get_mut(reference).and_then(Vec::pop),
                prepared.stopped,
            ),
            None => (None, None),
        };
        match entry {
            Some(Entry::Value(secret)) => Ok(secret),
            Some(Entry::Failed(message)) => Err(invalid(message)),
            Some(Entry::Read) => {
                if let Some(stop) = stopped {
                    return Err(stop.error());
                }
                let read = self.read(reference, deadline);
                if let Some(stop) = read.as_ref().err().and_then(Stop::of)
                    && let Some(prepared) = self.prepared().get_mut(&thread)
                {
                    prepared.stopped = Some(stop);
                }
                read
            }
            None => self.read(reference, deadline),
        }
    }
}

/// Returns an entry for each of `count` references, in order, and the stop
/// that the run brought, from `run`, the run of `op inject` with
/// `template`, as [`OnePassword::inject`] describes. Only a run that could
/// not start `op` leaves each reference to its own `op read`, because no
/// prompt was shown. Any other error of the run, such as a failed wait, is
/// final for every reference.
fn outcome(
    template: &Template,
    count: usize,
    run: io::Result<OpRun>,
) -> (Vec<Entry>, Option<Stop>) {
    let each = |entry: &dyn Fn() -> Entry| (0..count).map(|_| entry()).collect();
    match run {
        // op did not start, so each op read reports the same error
        // against its own variable.
        Ok(OpRun::NotStarted(_)) => (each(&|| Entry::Read), None),
        Err(error) => (
            each(&|| Entry::Failed(format!("op inject failed after it started: {error}"))),
            None,
        ),
        Ok(OpRun::Printed(output)) => match template.split(&output) {
            Some(values) => {
                let entries = values
                    .into_iter()
                    .map(
                        |value| match text(Zeroizing::new(value.to_vec()), "op inject") {
                            Ok(secret) => Entry::Value(secret),
                            Err(_) => {
                                Entry::Failed("op inject printed text that is not UTF-8".to_owned())
                            }
                        },
                    )
                    .collect();
                (entries, None)
            }
            None => (
                each(&|| {
                    Entry::Failed(
                        "op inject printed output that does not hold each of its markers \
                         once and in order"
                            .to_owned(),
                    )
                }),
                None,
            ),
        },
        Ok(OpRun::Failed { status, message }) => match failure("op inject", status, &message) {
            SecretError::NotFound => (each(&|| Entry::Read), None),
            SecretError::Program(error) => (each(&|| Entry::Failed(error.to_string())), None),
            error => (each(&|| Entry::Read), Stop::of(&error)),
        },
        Ok(OpRun::TooLong) => (
            each(&|| {
                Entry::Failed(format!(
                    "op inject printed more than {} KiB for each reference",
                    OUTPUT_LIMIT / 1024
                ))
            }),
            None,
        ),
        Ok(OpRun::Deadline) => (each(&|| Entry::Read), Some(Stop::Deadline)),
    }
}

/// Returns the secret that `bytes`, which `command` printed, hold as text.
/// Bytes that are not UTF-8 are zeroed before they are dropped.
fn text(mut bytes: Zeroizing<Vec<u8>>, command: &str) -> Result<Secret, SecretError> {
    match String::from_utf8(mem::take(&mut *bytes)) {
        Ok(text) => Ok(Secret::new(text)),
        Err(error) => {
            drop(Zeroizing::new(error.into_bytes()));
            Err(invalid(format!("{command} printed text that is not UTF-8")))
        }
    }
}

/// Returns the error that `command`, a run of `op`, reported with `status`
/// and `message`.
///
/// The error is chosen from the last line of `message` by [`reported`].
/// A line that it does not recognise reads as [`SecretError::Program`] with
/// the line itself, so the person still sees what `op` said.
fn failure(command: &str, status: ExitStatus, message: &str) -> SecretError {
    let last = message
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty());
    last.and_then(reported).unwrap_or_else(|| {
        SecretError::Program(io::Error::other(format!(
            "{command} exited with {status}: {}",
            last.map_or_else(|| "it printed no message".to_owned(), without_references)
        )))
    })
}

/// Returns the error that `line`, the last line `op` printed, reports, or
/// `None` when the line reports none of them.
///
/// `op` exits with 1 for every failure and offers no error code, so the
/// error is chosen from the words of its English message. Those words are
/// read only after [`without_names`] has taken out each vault, item and
/// field name, so a reference named after a phrase, such as an item named
/// "dismissed", cannot change the error. A locked store and a dismissed
/// prompt are each recognised by a sentence that starts the line or
/// follows a `: `. A message that 1Password rewords reads as `None`. A
/// machine-readable error from `op` would replace these word lists
/// (BASE-37).
fn reported(line: &str) -> Option<SecretError> {
    let shape = without_names(line).to_lowercase();
    let starts = |phrase: &str| {
        shape.starts_with(phrase) || shape.split(": ").any(|part| part.starts_with(phrase))
    };
    let holds = |phrases: &[&str]| phrases.iter().any(|phrase| shape.contains(phrase));
    if starts("you are not currently signed in") {
        Some(SecretError::Locked)
    } else if starts("authorization prompt dismissed") {
        Some(SecretError::Denied)
    } else if holds(&[
        "isn't an item",
        "isn't a vault",
        "does not have a field",
        "could not find field",
    ]) {
        Some(SecretError::NotFound)
    } else {
        None
    }
}

/// Returns `line`, a line `op` printed, with its `[ERROR] <date> <time>`
/// prefix and every name it holds taken out.
///
/// `op` names a vault, item or field in three ways: inside a reference
/// (`'op://…'`), which [`without_references`] replaces; in double quotes
/// in its not-found sentences (`"shelf mirror" isn't an item in the
/// "Personal" vault`); and unquoted after `could not get item `, up to the
/// next `: `. A name that `op` writes in any other way is missed.
fn without_names(line: &str) -> String {
    let line = without_references(without_prefix(line));
    let line = match line.split_once("could not get item ") {
        Some((before, after)) => {
            let rest = after.split_once(": ").map_or("", |(_, rest)| rest);
            format!("{before}could not get item : {rest}")
        }
        None => line,
    };
    line.split('"').step_by(2).collect()
}

/// Returns `line` without the `[ERROR]` tag and the date and time that `op`
/// puts before each of its messages.
fn without_prefix(line: &str) -> &str {
    let Some(rest) = line.strip_prefix("[ERROR]") else {
        return line;
    };
    let rest = rest.trim_start();
    let stamp = |word: &str, separator: char| {
        !word.is_empty() && word.chars().all(|c| c.is_ascii_digit() || c == separator)
    };
    let mut words = rest.splitn(3, ' ');
    match (words.next(), words.next(), words.next()) {
        (Some(date), Some(time), Some(message)) if stamp(date, '/') && stamp(time, ':') => message,
        _ => rest,
    }
}

/// Returns `line` with each 1Password reference replaced by `(a
/// reference)`, because `op` names the reference it failed on, and a
/// reference names a vault, an item and a field.
///
/// `op` quotes a reference, as in `could not read secret 'op://…': …`, and
/// a reference may hold spaces and its own quote character, as a vault
/// named `Acme's vault` does. A reference that a quote opens therefore runs
/// to the last quote of the same kind that is followed by `:` or ends the
/// line, which may also drop part of the reason. A reference that no such
/// quote closes, or that no quote opens, runs to the end of the line. A
/// reference that `op` names without the `op://` prefix is missed. A
/// machine-readable error from `op` would replace this scan.
fn without_references(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some((before, after)) = rest.split_once("op://") {
        out.push_str(before);
        out.push_str("(a reference)");
        let end = before
            .chars()
            .next_back()
            .filter(|quote| ['\'', '"', '`'].contains(quote))
            .and_then(|quote| closing(after, quote))
            .unwrap_or(after.len());
        rest = after.get(end..).unwrap_or_default();
    }
    out.push_str(rest);
    out
}

/// Returns the offset in `text` of the last `quote` that is followed by
/// `:` or ends `text`.
fn closing(text: &str, quote: char) -> Option<usize> {
    text.rmatch_indices(quote).map(|(at, _)| at).find(|at| {
        let next = text.get(at + quote.len_utf8()..).unwrap_or_default();
        next.is_empty() || next.starts_with(':')
    })
}

/// Returns a [`SecretError::Program`] for output that `op` should not have
/// printed.
fn invalid(message: String) -> SecretError {
    SecretError::Program(io::Error::new(io::ErrorKind::InvalidData, message))
}
