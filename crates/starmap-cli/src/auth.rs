//! `starmap auth`, which configures a local `0600` 1Password Service Account
//! token file so `starmap run` (and tools built on `starmap-resolve`) can read
//! development secrets without repeated interactive unlock prompts.

use std::ffi::OsString;
use std::fmt;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use clap::{Args, Subcommand};
use crumbkit::{Document, DryRun, Failure, Prose, Yes};
use schemars::JsonSchema;
use serde::Serialize;
use zeroize::Zeroizing;

use crate::codes::{AUTH_IO, AUTH_OP_FAILED, AUTH_TOKEN_EMPTY};
use crate::files::{self, PrivateFileStatus};

mod op;
pub(crate) use op::op_resolver;

/// Default 1Password vault name created or reused by `starmap auth setup`.
const DEFAULT_VAULT: &str = "dev-secrets";

/// Default 1Password service account name created by `starmap auth setup`.
const DEFAULT_SERVICE_ACCOUNT: &str = "starmap-local";

/// Maximum bytes read from standard input for `--token-stdin`.
const STDIN_TOKEN_LIMIT: u64 = 16 * 1024;

/// The document that `starmap auth setup` prints.
pub(crate) const AUTH_SETUP: Document<Prose<AuthSetup>> = Document::new(
    "starmap",
    "auth-setup",
    1,
    "The configured 1Password service-account token file, vault and verification status.",
);

/// The document that `starmap auth status` prints.
pub(crate) const AUTH_STATUS: Document<Prose<AuthStatus>> = Document::new(
    "starmap",
    "auth-status",
    1,
    "The path, permissions and active source for 1Password authentication.",
);

/// The document that `starmap auth remove` prints.
pub(crate) const AUTH_REMOVE: Document<Prose<AuthRemoved>> = Document::new(
    "starmap",
    "auth-remove",
    1,
    "Whether the local 1Password service-account token file was removed.",
);

/// Subcommands under `starmap auth`.
#[derive(Debug, Subcommand)]
pub(crate) enum AuthCommand {
    /// Set up a 0600 1Password service-account token file for local secret reads.
    Setup(AuthSetupArgs),
    /// Report the path, permissions and active source for 1Password authentication.
    Status,
    /// Remove the local 1Password service-account token file.
    Remove(AuthRemoveArgs),
}

/// Arguments for `starmap auth remove`.
#[derive(Debug, Args)]
pub(crate) struct AuthRemoveArgs {
    /// Proceed without asking for confirmation.
    #[command(flatten)]
    pub(crate) yes: Yes,

    /// Print what remove would do without deleting the token file.
    #[command(flatten)]
    pub(crate) dry_run: DryRun,
}

/// Arguments for `starmap auth setup`.
#[derive(Debug, Args)]
pub(crate) struct AuthSetupArgs {
    /// Dedicated 1Password vault to create or reuse for read-only service-account access
    #[arg(long, default_value = DEFAULT_VAULT)]
    pub(crate) vault: String,

    /// Name of the 1Password service account to create
    #[arg(long, default_value = DEFAULT_SERVICE_ACCOUNT)]
    pub(crate) name: String,

    /// Read an existing service-account token from standard input instead of creating one via `op`
    #[arg(long)]
    pub(crate) token_stdin: bool,

    /// Write the token file without running `op vault list` to verify it first
    #[arg(long)]
    pub(crate) skip_verify: bool,

    /// Print what setup would do without creating a service account or writing the token file.
    #[command(flatten)]
    pub(crate) dry_run: DryRun,
}

/// Result of `starmap auth setup`.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct AuthSetup {
    /// Path where the 0600 token file is stored.
    path: String,
    /// Vault granted read-only access, if setup created or reused one.
    vault: Option<String>,
    /// Service account name created, if setup created one via `op`.
    service_account: Option<String>,
    /// Whether setup created the vault.
    created_vault: bool,
    /// Whether the token was verified against `op vault list`.
    verified: bool,
    /// Whether this was a dry run.
    dry_run: bool,
}

impl fmt::Display for AuthSetup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.dry_run {
            return write!(
                f,
                "dry run: would write 0600 1Password service-account token to {}",
                self.path
            );
        }
        write!(
            f,
            "Saved 1Password service-account token (mode 0600) to {}.",
            self.path
        )?;
        if let Some(vault) = &self.vault {
            let verb = if self.created_vault {
                "Created"
            } else {
                "Reused"
            };
            write!(f, "\n{verb} read-only vault {vault}.")?;
        }
        if self.verified {
            write!(f, "\nVerified token with `op vault list`.")?;
        }
        Ok(())
    }
}

/// Result of `starmap auth status`.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct AuthStatus {
    /// Path where the local token file is read from.
    path: String,
    /// Whether a token file exists at `path`.
    file_exists: bool,
    /// Whether the token file is a regular file with owner-only (`0600`) permissions.
    permissions_ok: bool,
    /// Whether `OP_SERVICE_ACCOUNT_TOKEN` is set in the current environment.
    env_token_set: bool,
    /// Which authentication source `starmap run` will use: `env`, `token_file`, or `interactive`.
    active_source: &'static str,
}

impl fmt::Display for AuthStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = if !self.file_exists {
            "missing"
        } else if self.permissions_ok {
            "present (0600)"
        } else {
            "present (unsafe permissions; run chmod 600)"
        };
        write!(
            f,
            "Active 1Password source: {}\nToken file: {} ({state})\nOP_SERVICE_ACCOUNT_TOKEN env: {}",
            self.active_source,
            self.path,
            if self.env_token_set { "set" } else { "unset" }
        )
    }
}

/// Result of `starmap auth remove`.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct AuthRemoved {
    /// Path of the local token file.
    path: String,
    /// Whether an existing token file was removed.
    removed: bool,
}

impl fmt::Display for AuthRemoved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.removed {
            write!(
                f,
                "Removed 1Password service-account token file {}.",
                self.path
            )
        } else {
            write!(
                f,
                "No 1Password service-account token file existed at {}.",
                self.path
            )
        }
    }
}

/// Failures returned by `starmap auth`.
#[derive(Debug, Failure)]
pub(crate) enum AuthFailure {
    /// Failed to resolve or access the token file path.
    #[failure(code = AUTH_IO, hint = "set XDG_CONFIG_HOME or HOME and check permissions on the starmap config directory")]
    Io(String),
    /// Standard input or `op` produced an empty token.
    #[failure(code = AUTH_TOKEN_EMPTY, hint = "pass a non-empty 1Password service-account token on standard input or run `starmap auth setup` without --token-stdin")]
    EmptyToken,
    /// An `op` CLI command failed.
    #[failure(code = AUTH_OP_FAILED, hint = "install the 1Password CLI (`op`), sign in (`op signin`), and retry `starmap auth setup`")]
    OpFailed(String),
}

impl fmt::Display for AuthFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(message) => write!(f, "{message}"),
            Self::EmptyToken => write!(f, "1Password service-account token is empty"),
            Self::OpFailed(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for AuthFailure {}

/// Returns the default token file path derived from `vars`
/// (`$XDG_CONFIG_HOME/starmap/op-service-account-token` or
/// `$HOME/.config/starmap/op-service-account-token`).
pub(crate) fn token_file_path(vars: &[(OsString, OsString)]) -> Option<PathBuf> {
    if let Some(xdg) = env_path(vars, "XDG_CONFIG_HOME") {
        return Some(xdg.join("starmap").join("op-service-account-token"));
    }
    env_path(vars, "HOME").map(|home| home.join(".config/starmap/op-service-account-token"))
}

/// Returns every `OP_SESSION_*` variable name present in `vars`.
pub(crate) fn op_session_vars(vars: &[(OsString, OsString)]) -> Vec<String> {
    vars.iter()
        .filter_map(|(name, _)| name.to_str())
        .filter(|name| name.starts_with("OP_SESSION_"))
        .map(str::to_owned)
        .collect()
}

/// Reports whether `OP_SERVICE_ACCOUNT_TOKEN` is set to a non-empty value in `vars`.
pub(crate) fn env_token_is_set(vars: &[(OsString, OsString)]) -> bool {
    vars.iter()
        .any(|(name, value)| name == "OP_SERVICE_ACCOUNT_TOKEN" && !value.is_empty())
}

/// Runs `starmap auth setup`.
pub(crate) fn setup(
    args: &AuthSetupArgs,
    vars: &[(OsString, OsString)],
    dry_run: bool,
) -> Result<Prose<AuthSetup>, AuthFailure> {
    let path = require_token_path(vars)?;
    if dry_run {
        return Ok(Prose::new(AuthSetup {
            path: path.display().to_string(),
            vault: (!args.token_stdin).then(|| args.vault.clone()),
            service_account: (!args.token_stdin).then(|| args.name.clone()),
            created_vault: false,
            verified: false,
            dry_run: true,
        }));
    }
    let strip = op_session_vars(vars);
    let op_bin = Path::new("op");
    let (token, created_vault, vault, service_account) = if args.token_stdin {
        (read_token_from_stdin()?, false, None, None)
    } else {
        let (tok, made_vault) =
            op::create_service_account(op_bin, &args.vault, &args.name, &strip)?;
        (
            tok,
            made_vault,
            Some(args.vault.clone()),
            Some(args.name.clone()),
        )
    };
    let verified = if args.skip_verify {
        false
    } else {
        op::verify_token(op_bin, &token, &strip)?;
        true
    };
    let content = Zeroizing::new(format!("{}\n", token.as_str()));
    files::write_private(&path, content.as_bytes()).map_err(|error| {
        AuthFailure::Io(format!(
            "could not write token file {}: {error}",
            path.display()
        ))
    })?;
    Ok(Prose::new(AuthSetup {
        path: path.display().to_string(),
        vault,
        service_account,
        created_vault,
        verified,
        dry_run: false,
    }))
}

/// Runs `starmap auth status`.
pub(crate) fn status(vars: &[(OsString, OsString)]) -> Result<Prose<AuthStatus>, AuthFailure> {
    let path = require_token_path(vars)?;
    let file_status = files::private_file_status(&path).map_err(|error| {
        AuthFailure::Io(format!(
            "could not inspect token file {}: {error}",
            path.display()
        ))
    })?;
    let (file_exists, permissions_ok) = match file_status {
        PrivateFileStatus::Missing => (false, false),
        PrivateFileStatus::Private => (true, true),
        PrivateFileStatus::Loose(_) | PrivateFileStatus::NotRegularFile => (true, false),
    };
    let env_token_set = env_token_is_set(vars);
    let active_source = if env_token_set {
        "env"
    } else if file_exists && permissions_ok {
        "token_file"
    } else {
        "interactive"
    };
    Ok(Prose::new(AuthStatus {
        path: path.display().to_string(),
        file_exists,
        permissions_ok,
        env_token_set,
        active_source,
    }))
}

/// Runs `starmap auth remove`.
pub(crate) fn remove(
    vars: &[(OsString, OsString)],
    dry_run: bool,
) -> Result<Prose<AuthRemoved>, AuthFailure> {
    let path = require_token_path(vars)?;
    let removed = if dry_run {
        files::exists(&path)
    } else {
        files::remove_if_exists(&path).map_err(|error| {
            AuthFailure::Io(format!(
                "could not remove token file {}: {error}",
                path.display()
            ))
        })?
    };
    Ok(Prose::new(AuthRemoved {
        path: path.display().to_string(),
        removed,
    }))
}

/// Resolves the token file path or fails when neither `XDG_CONFIG_HOME` nor
/// `HOME` is set.
fn require_token_path(vars: &[(OsString, OsString)]) -> Result<PathBuf, AuthFailure> {
    token_file_path(vars).ok_or_else(|| {
        AuthFailure::Io("neither XDG_CONFIG_HOME nor HOME is set in the environment".to_owned())
    })
}

/// Returns the non-empty path value of `key` in `vars`.
fn env_path(vars: &[(OsString, OsString)], key: &str) -> Option<PathBuf> {
    vars.iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| PathBuf::from(value))
        .filter(|path| !path.as_os_str().is_empty())
}

/// Reads a trimmed token from standard input, capped at [`STDIN_TOKEN_LIMIT`].
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: auth setup --token-stdin reads the token from standard input"
)]
fn read_token_from_stdin() -> Result<Zeroizing<String>, AuthFailure> {
    let mut raw = Zeroizing::new(String::new());
    io::stdin()
        .take(STDIN_TOKEN_LIMIT)
        .read_to_string(&mut raw)
        .map_err(|error| AuthFailure::Io(format!("could not read token from stdin: {error}")))?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AuthFailure::EmptyToken);
    }
    Ok(Zeroizing::new(trimmed.to_owned()))
}
