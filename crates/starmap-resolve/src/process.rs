//! The one module of starmap-resolve that starts a process (PROC-1). Its
//! operations are [`op_read`], which reads one secret with the 1Password
//! CLI, and [`op_inject`], which reads several with one run of it. Each
//! operation runs its program with `crumbkit_process::run`, which starts it
//! in a process group of its own, stops the whole group and reaps the
//! program (ADR-0004).

use std::io;
use std::path::Path;
use std::process::{Command, ExitStatus};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crumbkit_process::{Cancel, Capture, Input, Outcome, RunError, RunOptions, Scope, Status};
use zeroize::Zeroizing;

use crate::lock::lock;

#[cfg(test)]
mod tests;

/// The most bytes of standard output that `op read` may print, and that
/// each reference of an `op inject` template adds to its limit. A longer
/// output is refused, because no secret that starmap reads is that long.
pub(crate) const OUTPUT_LIMIT: usize = 64 * 1024;

/// The most bytes of standard error that the operation keeps: the last
/// ones that the program printed.
const ERROR_LIMIT: usize = 16 * 1024;

/// How a run of `op` ended.
pub(crate) enum OpRun {
    /// `op` could not be started, such as a program that does not exist,
    /// so nothing was asked of 1Password.
    NotStarted(io::Error),
    /// `op` exited with success and printed these bytes.
    Printed(Zeroizing<Vec<u8>>),
    /// `op` exited with `status` and printed `message` on standard error.
    Failed { status: ExitStatus, message: String },
    /// `op` printed more than its output limit, and the operation stopped
    /// it.
    TooLong,
    /// The deadline passed before `op` exited, and the operation stopped
    /// it.
    Deadline,
}

/// Optional service-account authentication override applied only to a child
/// `op` process.
#[derive(Default)]
pub(crate) struct OpAuth<'a> {
    /// Service-account token to inject as `OP_SERVICE_ACCOUNT_TOKEN`.
    pub(crate) token: Option<&'a str>,
    /// `OP_SESSION_*` variable names from the caller environment to remove
    /// when `token` is set so `op` does not conflict with interactive sessions.
    pub(crate) strip_vars: &'a [String],
}

/// Applies `auth` to a child `op` command. When `auth.token` is `None`, the
/// inherited environment is left untouched.
fn apply_auth(command: &mut Command, auth: &OpAuth<'_>) {
    if let Some(token) = auth.token {
        command.env("OP_SERVICE_ACCOUNT_TOKEN", token);
        command.env_remove("OP_ACCOUNT");
        for var in auth.strip_vars {
            command.env_remove(var);
        }
    }
}

/// Runs `op read` for `reference` and returns how it ended. It states the
/// five items of PROC-2, and [`op_inject`] differs from it only where its
/// own list says.
///
/// - Program: `program`, the path the host passed to
///   [`crate::OnePassword::new`]. The host chooses the program and trusts
///   whoever installed it. A bare name such as `op` is found on the `PATH`
///   of the process that runs starmap.
/// - Arguments: `read`, `--no-newline`, `--` and `reference`, each a
///   separate value. No shell parses them, and `--` ends the options, so
///   the reference is never read as one.
/// - Environment: the child inherits the whole environment of the process
///   that runs starmap, and the operation sets and removes no variable.
///   `op` finds its account, session and settings through variables such
///   as `HOME`, `XDG_CONFIG_HOME`, `OP_ACCOUNT` and
///   `OP_SERVICE_ACCOUNT_TOKEN`, and which of them it needs depends on how
///   the person signs in.
/// - Streams and deadline: standard input is the null device, so `op`
///   cannot wait for typed input. Standard output is kept up to
///   [`OUTPUT_LIMIT`] bytes, and one byte more stops `op`. Standard error
///   keeps its last [`ERROR_LIMIT`] bytes. `deadline` is the resolution's
///   deadline, and it also covers any 1Password prompt that `op` shows.
/// - End: `op` runs in a process group of its own. On the deadline or on
///   output over the limit the operation kills the group, so a process
///   that `op` started stops too, and reaps `op`. After `op` exits by
///   itself, the operation kills what is left of the group and reads the
///   pipes for at most about two seconds more (`crumbkit_process`'s
///   `REAP_GRACE` and `DRAIN_GRACE`), so a descendant that holds a pipe
///   open cannot hold the operation until the deadline. A process that
///   left the group, such as one that called `setsid`, survives. `op read`
///   writes no file, so a stopped run leaves nothing behind.
///
/// # Errors
///
/// Returns the error of following `op` once it started, such as a reader
/// thread that cannot start. `op` is stopped and reaped first. A program
/// that cannot be started, such as one that does not exist, is
/// [`OpRun::NotStarted`].
pub(crate) fn op_read(
    program: &Path,
    reference: &str,
    auth: &OpAuth<'_>,
    deadline: Instant,
) -> io::Result<OpRun> {
    let mut command = read_command(program, reference);
    apply_auth(&mut command, auth);
    run(command, Input::Null, OUTPUT_LIMIT, deadline)
}

/// Runs `op inject` with `template` on its standard input and returns how
/// it ended. `op` prints the template with each `{{ op://… }}` reference
/// replaced by its value. It states the items of PROC-2 where they differ
/// from [`op_read`].
///
/// - Arguments: `inject` alone. `op` reads the template from standard
///   input and prints to standard output, so it writes no file.
/// - Streams: standard input holds `template`, which a thread of the run
///   writes and then closes, so `op` cannot wait for typed input. The
///   thread stops early when `op` closes its input. The template holds
///   references and boundary markers, and no value, and the run clears its
///   copy when it drops. Standard output is kept up to `references` times
///   [`OUTPUT_LIMIT`] plus the template's length, which fits a full value
///   for every reference. The buffer holds that limit from the start, and
///   reserving it does not touch the pages until `op` writes to them.
///
/// # Errors
///
/// Returns the errors of [`op_read`].
pub(crate) fn op_inject(
    program: &Path,
    template: String,
    references: usize,
    auth: &OpAuth<'_>,
    deadline: Instant,
) -> io::Result<OpRun> {
    let limit = OUTPUT_LIMIT
        .saturating_mul(references)
        .saturating_add(template.len());
    let mut command = inject_command(program);
    apply_auth(&mut command, auth);
    run(
        command,
        Input::Bytes(Zeroizing::new(template.into_bytes())),
        limit,
        deadline,
    )
}

/// The standard output that a run keeps, which its copy function fills.
type Kept = Arc<Mutex<Zeroizing<Vec<u8>>>>;

/// Returns the settings of each operation's run and the buffer that keeps
/// its standard output: `input` on standard input, at most `limit` bytes
/// of standard output, the last [`ERROR_LIMIT`] bytes of standard error,
/// `deadline`, and the program in a process group of its own.
///
/// RUST-10: standard output reaches [`stdout_copy`] through an 8 KiB
/// buffer on the stack of `crumbkit_process`'s reader thread, which that
/// crate never clears, so the last chunk of a secret that `op` printed can
/// stay in freed stack memory until the memory is reused. This module
/// clears the buffer it owns and cannot reach that one. A capture in
/// crumbkit-process that clears its chunk buffer replaces this note.
fn options(input: Input, limit: usize, deadline: Instant) -> (RunOptions, Kept) {
    let kept: Kept = Arc::new(Mutex::new(Zeroizing::new(Vec::with_capacity(
        limit.saturating_add(1),
    ))));
    let cancel = Cancel::new();
    let options = RunOptions::new()
        .stdin(input)
        .stdout(Capture::discard())
        .stderr(Capture::tail(ERROR_LIMIT))
        .deadline(deadline)
        .cancel(&cancel)
        .scope(Scope::Group)
        .stdout_copy(stdout_copy(Arc::clone(&kept), limit, cancel));
    (options, kept)
}

/// Returns the function that keeps each chunk of standard output in `kept`
/// up to one byte over `limit`, and calls `cancel` once it holds more than
/// `limit`, which stops the run. `kept` holds `limit` plus one byte from
/// the start, so it never reallocates and leaves no copy of a secret
/// behind.
fn stdout_copy(kept: Kept, limit: usize, cancel: Cancel) -> impl Fn(&[u8]) + Send + Sync {
    move |chunk| {
        let mut bytes = lock(&kept);
        let room = limit.saturating_add(1).saturating_sub(bytes.len());
        bytes.extend_from_slice(chunk.get(..room).unwrap_or(chunk));
        if bytes.len() > limit {
            cancel.cancel();
        }
    }
}

/// Runs `command` with `input` on its standard input, keeps up to `limit`
/// bytes of its standard output, and stops it as [`op_read`] describes.
fn run(command: Command, input: Input, limit: usize, deadline: Instant) -> io::Result<OpRun> {
    let (options, kept) = options(input, limit, deadline);
    let finished = match crumbkit_process::run(command, &options) {
        Ok(finished) => finished,
        Err(RunError::Start(error)) => return Ok(OpRun::NotStarted(error)),
        Err(RunError::Run(error)) => return Err(error),
        Err(error) => return Err(io::Error::other(error)),
    };
    let output = std::mem::take(&mut *lock(&kept));
    Ok(match finished.outcome() {
        Outcome::TimedOut => OpRun::Deadline,
        // op may exit before the run sees the cancel, so the length
        // decides, and every stop that the cancel caused has it.
        _ if output.len() > limit => OpRun::TooLong,
        Outcome::Ended(Status::Code(0)) => OpRun::Printed(output),
        Outcome::Ended(status) => OpRun::Failed {
            status: status.exit_status(),
            message: String::from_utf8_lossy(finished.stderr().bytes()).into_owned(),
        },
        // The cancel is this module's own and fires only over the limit.
        outcome => {
            return Err(io::Error::other(format!(
                "the run stopped the program for a reason this module never gives: {outcome:?}"
            )));
        }
    })
}

/// Returns the command of `op read` for `reference`, which [`op_read`]
/// starts. The run sets its standard streams.
fn read_command(program: &Path, reference: &str) -> Command {
    #[expect(
        clippy::disallowed_methods,
        reason = "PROC-1: op_read is an operation that starts op"
    )]
    let mut command = Command::new(program);
    command.args(["read", "--no-newline", "--", reference]);
    command
}

/// Returns the command of `op inject`, which [`op_inject`] starts. The run
/// sets its standard streams.
fn inject_command(program: &Path) -> Command {
    #[expect(
        clippy::disallowed_methods,
        reason = "PROC-1: op_inject is an operation that starts op"
    )]
    let mut command = Command::new(program);
    command.arg("inject");
    command
}
