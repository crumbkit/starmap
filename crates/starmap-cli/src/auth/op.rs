//! Runs 1Password CLI (`op`) subcommands for `starmap auth` through
//! `crumbkit_process::run` with deadlines and process-group cleanup (PROC-1).

use std::io;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use crumbkit_process::{Capture, Input, Outcome, RunError, RunOptions, Scope, Status};
use zeroize::Zeroizing;

use super::AuthFailure;

/// Deadline for each `op` invocation during `starmap auth setup`.
const OP_DEADLINE: Duration = Duration::from_secs(60);

/// Maximum stdout size captured from `op` commands (tokens and vault JSON).
const STDOUT_LIMIT: usize = 64 * 1024;

/// Maximum stderr tail captured from `op` commands.
const STDERR_LIMIT: usize = 16 * 1024;

/// Outcome of an `op` invocation.
pub(super) struct OpOutput {
    /// Whether `op` exited with code 0.
    pub(super) success: bool,
    /// Captured stdout, zeroized on drop so service-account tokens are wiped.
    pub(super) stdout: Zeroizing<String>,
    /// Captured stderr tail for error reporting.
    pub(super) stderr: String,
}

/// Runs `program` with `args`, optionally overriding auth with `token` (and
/// stripping `OP_ACCOUNT` plus any `strip_vars` when `token` is `Some`).
pub(super) fn run_op(
    program: &Path,
    args: &[&str],
    token: Option<&str>,
    strip_vars: &[String],
) -> io::Result<OpOutput> {
    #[expect(
        clippy::disallowed_methods,
        reason = "PROC-1: auth::op runs op subcommands through crumbkit_process::run"
    )]
    let mut command = Command::new(program);
    command.args(args);
    if let Some(token) = token {
        command.env("OP_SERVICE_ACCOUNT_TOKEN", token);
        command.env_remove("OP_ACCOUNT");
        for var in strip_vars {
            command.env_remove(var);
        }
    }
    let deadline = crumbkit_clock::now() + OP_DEADLINE;
    let options = RunOptions::new()
        .stdin(Input::Null)
        .stdout(Capture::tail(STDOUT_LIMIT))
        .stderr(Capture::tail(STDERR_LIMIT))
        .deadline(deadline)
        .scope(Scope::Group);
    let finished = match crumbkit_process::run(command, &options) {
        Ok(finished) => finished,
        Err(RunError::Start(error)) | Err(RunError::Run(error)) => return Err(error),
        Err(error) => return Err(io::Error::other(error)),
    };
    let stdout_bytes = Zeroizing::new(finished.stdout().bytes().to_vec());
    let stdout = Zeroizing::new(String::from_utf8_lossy(&stdout_bytes).into_owned());
    let stderr = String::from_utf8_lossy(finished.stderr().bytes())
        .trim()
        .to_owned();
    let success = matches!(finished.outcome(), Outcome::Ended(Status::Code(0)));
    Ok(OpOutput {
        success,
        stdout,
        stderr,
    })
}

/// Checks `op whoami`, creates `vault` if missing, and creates a read-only
/// service account named `sa_name` scoped to `vault:read_items`.
pub(super) fn create_service_account(
    op_bin: &Path,
    vault: &str,
    sa_name: &str,
    strip: &[String],
) -> Result<(Zeroizing<String>, bool), AuthFailure> {
    let who = run_op(op_bin, &["whoami"], None, strip)
        .map_err(|error| AuthFailure::OpFailed(format!("could not run `op whoami`: {error}")))?;
    if !who.success {
        return Err(AuthFailure::OpFailed(format!(
            "`op whoami` failed: {}",
            who.stderr
        )));
    }
    let vault_get = run_op(op_bin, &["vault", "get", vault], None, strip)
        .map_err(|error| AuthFailure::OpFailed(format!("could not run `op vault get`: {error}")))?;
    let created_vault = if vault_get.success {
        false
    } else {
        let created =
            run_op(op_bin, &["vault", "create", vault], None, strip).map_err(|error| {
                AuthFailure::OpFailed(format!("could not run `op vault create`: {error}"))
            })?;
        if !created.success {
            return Err(AuthFailure::OpFailed(format!(
                "`op vault create {vault}` failed: {}",
                created.stderr
            )));
        }
        true
    };
    let grant = format!("{vault}:read_items");
    let created_sa = run_op(
        op_bin,
        &[
            "service-account",
            "create",
            sa_name,
            "--vault",
            &grant,
            "--raw",
        ],
        None,
        strip,
    )
    .map_err(|error| {
        AuthFailure::OpFailed(format!(
            "could not run `op service-account create`: {error}"
        ))
    })?;
    if !created_sa.success {
        return Err(AuthFailure::OpFailed(format!(
            "`op service-account create` failed: {}",
            created_sa.stderr
        )));
    }
    let trimmed = created_sa.stdout.trim();
    if trimmed.is_empty() {
        return Err(AuthFailure::EmptyToken);
    }
    Ok((Zeroizing::new(trimmed.to_owned()), created_vault))
}

/// Verifies `token` works by running `op vault list --format=json` with
/// `OP_SERVICE_ACCOUNT_TOKEN` set and interactive session variables stripped.
pub(super) fn verify_token(
    op_bin: &Path,
    token: &str,
    strip: &[String],
) -> Result<(), AuthFailure> {
    let check = run_op(
        op_bin,
        &["vault", "list", "--format=json"],
        Some(token),
        strip,
    )
    .map_err(|error| AuthFailure::OpFailed(format!("could not verify token with `op`: {error}")))?;
    if !check.success {
        return Err(AuthFailure::OpFailed(format!(
            "1Password rejected the service-account token: {}",
            check.stderr
        )));
    }
    Ok(())
}

/// Builds an [`OnePassword`] resolver configured with the local 0600
/// service-account token file when `OP_SERVICE_ACCOUNT_TOKEN` is unset.
pub(crate) fn op_resolver(
    vars: &[(std::ffi::OsString, std::ffi::OsString)],
) -> starmap_resolve::OnePassword {
    let mut one_password = starmap_resolve::OnePassword::new(std::path::PathBuf::from("op"));
    if !super::env_token_is_set(vars)
        && let Some(token_path) = super::token_file_path(vars)
    {
        one_password = one_password
            .with_token_file(token_path)
            .with_stripped_session_vars(super::op_session_vars(vars));
    }
    one_password
}
