//! Reads a private 1Password Service Account token file (`0600` on Unix)
//! without reading environment variables directly (BASE-6).

use std::io;
use std::path::{Path, PathBuf};
use std::time::Instant;

use zeroize::Zeroizing;

use super::batch::Template;
use super::{Entry, Failure, OnePassword, Stop, outcome};
use crate::SecretError;
use crate::process::{self, OpAuth, OpRun};

#[cfg(test)]
mod tests;

impl OnePassword {
    /// Reads a 1Password Service Account token from `path` (`0600` on Unix)
    /// when it exists, passing it as `OP_SERVICE_ACCOUNT_TOKEN` only to child
    /// `op` processes while clearing `OP_ACCOUNT` and any `OP_SESSION_*`
    /// variables listed via [`OnePassword::with_stripped_session_vars`].
    #[must_use]
    pub fn with_token_file(mut self, path: PathBuf) -> Self {
        self.token_file = Some(path);
        self
    }

    /// Names `OP_SESSION_*` environment variables to remove from child `op`
    /// processes when a service-account token file is active.
    #[must_use]
    pub fn with_stripped_session_vars(mut self, vars: Vec<String>) -> Self {
        self.strip_session_vars = vars;
        self
    }

    /// Loads the configured service-account token file if present.
    pub(super) fn load_token(&self) -> Result<Option<Zeroizing<String>>, SecretError> {
        match &self.token_file {
            Some(path) => read_token(path),
            None => Ok(None),
        }
    }

    /// Builds child-process auth settings from an optional loaded token.
    pub(super) fn auth<'a>(&'a self, token: Option<&'a String>) -> OpAuth<'a> {
        OpAuth {
            token: token.map(String::as_str),
            strip_vars: &self.strip_session_vars,
        }
    }

    /// Runs `op inject` for `batch` using the optional service-account token.
    pub(super) fn inject_with_token(
        &self,
        batch: &[&str],
        deadline: Instant,
    ) -> (Vec<Entry>, Option<Stop>) {
        let token = match self.load_token() {
            Ok(token) => token,
            Err(error) => {
                let message = error.to_string();
                return (
                    batch
                        .iter()
                        .map(|_| Entry::Failed(message.clone()))
                        .collect(),
                    None,
                );
            }
        };
        let Ok(template) = Template::new(batch) else {
            return (batch.iter().map(|_| Entry::Read).collect(), None);
        };
        let auth = self.auth(token.as_deref());
        let run = process::op_inject(
            &self.program,
            template.text().to_owned(),
            batch.len(),
            &auth,
            deadline,
        );
        outcome(&template, batch.len(), run)
    }

    /// Runs `op read` for `reference` using the optional service-account token.
    pub(super) fn read_with_token(
        &self,
        reference: &str,
        deadline: Instant,
    ) -> Result<OpRun, Failure> {
        let token = self.load_token().map_err(Failure::from)?;
        let auth = self.auth(token.as_deref());
        process::op_read(&self.program, reference, &auth, deadline)
            .map_err(|error| Failure::from(SecretError::Program(error)))
    }
}

/// Maximum size in bytes of a service-account token file.
const TOKEN_LIMIT: u64 = 16 * 1024;

/// Reads a trimmed 1Password Service Account token from `path`, returning
/// `Ok(None)` when the file does not exist or is empty.
///
/// # Errors
///
/// Returns [`SecretError::Program`] when `path` is a symlink or directory, has
/// group or world permission bits on Unix, exceeds [`TOKEN_LIMIT`], or is not
/// valid UTF-8.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: token_file checks symlink_metadata to verify regular file type and 0600 permissions before reading the token"
)]
pub(crate) fn read_token(path: &Path) -> Result<Option<Zeroizing<String>>, SecretError> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(SecretError::Program(error)),
    };
    if !meta.file_type().is_file() {
        return Err(SecretError::Program(io::Error::other(format!(
            "1Password service-account token path {} must be a regular file",
            path.display()
        ))));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = meta.permissions().mode() & 0o777;
        if mode & 0o077 != 0 {
            return Err(SecretError::Program(io::Error::other(format!(
                "1Password service-account token file {} has permissions {:04o}; run `chmod 600 {}`",
                path.display(),
                mode,
                path.display()
            ))));
        }
    }
    let bytes = Zeroizing::new(
        crumbkit_durable::read_capped(path, TOKEN_LIMIT).map_err(SecretError::Program)?,
    );
    let text = match String::from_utf8(bytes.to_vec()) {
        Ok(text) => Zeroizing::new(text),
        Err(error) => {
            drop(Zeroizing::new(error.into_bytes()));
            return Err(SecretError::Program(io::Error::other(
                "1Password service-account token file does not hold UTF-8 text",
            )));
        }
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    Ok(Some(Zeroizing::new(trimmed.to_owned())))
}
