//! The one module of the `starmap` command that reads and writes files
//! (BASE-5).

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use crumbkit_durable::Mode;

#[cfg(test)]
mod tests;

/// Returns the bytes of the file at `path` when it holds at most `limit`
/// bytes, so a file of any size costs at most `limit` bytes of memory
/// (BASE-34).
///
/// # Errors
///
/// Returns the I/O error of a file that cannot be opened or read, such as a
/// missing file or a directory, and `FileTooLarge` for a file over `limit`.
pub(crate) fn read_capped(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    crumbkit_durable::read_capped(path, u64::try_from(limit).unwrap_or(u64::MAX))
}

/// Returns the path of every regular file whose name ends in `.rs` under
/// `dir`, in path order. The walk follows no symbolic link, so a link
/// cycle cannot hold it, and a file reached only through a link is left
/// out.
///
/// # Errors
///
/// Returns the I/O error of a directory that cannot be listed, such as a
/// missing `dir`.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: this module is the starmap command's one owner of the file system, and this lists the directories it walks"
)]
pub(crate) fn rust_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut dirs = vec![dir.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let path = entry.path();
            if kind.is_dir() {
                dirs.push(path);
            } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "rs") {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Writes `text` to a new file at `path`, and keeps a file that is already
/// there unchanged. The file appears whole or not at all, and the text is
/// on disk before it returns, so a run that fails or a power loss never
/// leaves a truncated spec in its place.
///
/// # Errors
///
/// Returns the I/O error of a file that cannot be created or written, and
/// `AlreadyExists` when anything is at `path`.
pub(crate) fn write_new(path: &Path, text: &str) -> io::Result<()> {
    crumbkit_durable::create_atomically(path, text.as_bytes(), Mode::Umask)
        .map_err(|error| error.source)
}

/// Replaces the file at `path` with `text`, and keeps its mode when this
/// user owns it and it has one link; otherwise the new file gets its mode
/// less the umask. It writes `text` to a new file beside the file and renames
/// that file over it, so a write that fails, such as on a full disk, leaves
/// the file as it was. When `path` is a symbolic link that this user owns,
/// the file that the link names is replaced, and the link stays. A
/// read-only file is replaced too, because the rename needs only a writable
/// directory.
///
/// # Errors
///
/// Returns the I/O error of a link that another user owns, and of a file
/// that cannot be created, written or renamed.
pub(crate) fn replace(path: &Path, text: &str) -> io::Result<()> {
    let path = crumbkit_durable::link_target(path)?;
    crumbkit_durable::write_atomically(&path, text.as_bytes(), Mode::Keep)
        .map_err(|error| error.source)
}

/// Reports whether anything is at `path`. A path that cannot be checked,
/// such as one below a directory that cannot be read, counts as free, and
/// the write that follows reports why it fails.
pub(crate) fn exists(path: &Path) -> bool {
    path.exists()
}

/// Reports whether `path` names something that is not a directory, through
/// any symbolic link, which is what Clippy takes as a configuration file.
/// A symbolic link that leads to no file counts, so its reader reports
/// that it cannot be read.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: this module is the starmap command's one owner of the file system, and this reads the metadata of the path"
)]
pub(crate) fn is_file(path: &Path) -> bool {
    match fs::metadata(path) {
        Ok(found) => !found.is_dir(),
        Err(_) => fs::symlink_metadata(path).is_ok(),
    }
}

/// Returns the absolute path of `path` with every symbolic link resolved.
///
/// # Errors
///
/// Returns the I/O error of a path that does not exist or cannot be read.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: this module is the starmap command's one owner of the file system, and this resolves the path's symbolic links"
)]
pub(crate) fn canonical(path: &Path) -> io::Result<PathBuf> {
    fs::canonicalize(path)
}

/// Returns the absolute path of `path` with each `.` dropped and each `..`
/// resolved by removing the component before it, without following any
/// symbolic link, as Cargo forms a crate's `CARGO_MANIFEST_DIR`. A
/// relative path starts at the working directory, and a `..` at the root
/// stays at the root.
///
/// # Errors
///
/// Returns the I/O error of a relative path when the working directory
/// cannot be read, and an error for an empty path.
pub(crate) fn lexical(path: &Path) -> io::Result<PathBuf> {
    let absolute = std::path::absolute(path)?;
    let mut lexical = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                lexical.pop();
            }
            component => lexical.push(component),
        }
    }
    Ok(lexical)
}

/// What [`private_file_status`] found at a private token file path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PrivateFileStatus {
    /// No file exists at the path.
    Missing,
    /// A regular file exists with owner-only permissions (`0600` on Unix).
    Private,
    /// A regular file exists with group or world permission bits on Unix.
    Loose(u32),
    /// The path is a symlink or directory rather than a regular file.
    NotRegularFile,
}

/// Writes `bytes` atomically to `path` with owner-only permissions (`0600` on
/// Unix), ensuring its parent directory exists with private permissions
/// (`0700` on Unix).
///
/// # Errors
///
/// Returns the I/O error if the parent directory cannot be secured or the file
/// cannot be written atomically.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: this module is the starmap command's one owner of the file system, and creates parent directories before securing the private config directory"
)]
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        if let Some(grandparent) = parent.parent()
            && !grandparent.as_os_str().is_empty()
        {
            fs::create_dir_all(grandparent)?;
        }
        crumbkit_durable::private_dir(parent)?;
    }
    crumbkit_durable::write_atomically(path, bytes, Mode::Private).map_err(|error| error.source)
}

/// Removes `path` if it exists, returning `Ok(true)` if a file was removed or
/// `Ok(false)` if no file existed.
///
/// # Errors
///
/// Returns the I/O error if the file cannot be removed.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: this module is the starmap command's one owner of the file system, and removes the token file on auth remove"
)]
pub(crate) fn remove_if_exists(path: &Path) -> io::Result<bool> {
    match fs::remove_file(path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

/// Inspects `path` without following symlinks and reports whether it is a
/// private regular file (`0600` on Unix).
///
/// # Errors
///
/// Returns the I/O error if metadata cannot be read.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: this module is the starmap command's one owner of the file system, and inspects token file permissions"
)]
pub(crate) fn private_file_status(path: &Path) -> io::Result<PrivateFileStatus> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(PrivateFileStatus::Missing);
        }
        Err(error) => return Err(error),
    };
    if !meta.file_type().is_file() {
        return Ok(PrivateFileStatus::NotRegularFile);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = meta.permissions().mode() & 0o777;
        if mode & 0o077 != 0 {
            return Ok(PrivateFileStatus::Loose(mode));
        }
    }
    Ok(PrivateFileStatus::Private)
}
