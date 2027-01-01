//! BASE-21: production Rust source file line-count limit.

use std::ffi::OsStr;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

/// The largest number of lines a production `.rs` file may have.
const LIMIT: usize = 1_000;

/// Returns the repository root.
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root exists")
}

/// Whether `path` is a `.rs` file that holds production code. A unit test
/// file `foo/tests.rs` and any file under a `tests/` or `benches/` directory
/// hold only tests (BASE-21, BASE-22).
fn is_production(path: &Path) -> bool {
    let is_rust = path.extension() == Some(OsStr::new("rs"));
    let is_unit_tests = path.file_name() == Some(OsStr::new("tests.rs"));
    let in_test_directory = path.components().any(|component| {
        component == Component::Normal(OsStr::new("tests"))
            || component == Component::Normal(OsStr::new("benches"))
    });
    is_rust && !is_unit_tests && !in_test_directory
}

/// BASE-21: every production `.rs` file that git lists stays within 1,000 lines.
#[test]
fn no_production_file_is_over_the_base_21_limit() {
    let root = root();
    let output = Command::new("git")
        .args([
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
        ])
        .current_dir(&root)
        .output()
        .expect("git ls-files runs");
    assert!(
        output.status.success(),
        "git ls-files failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let listing = String::from_utf8(output.stdout).expect("git ls-files output is UTF-8");
    let mut over = Vec::new();
    for relative in listing.split('\0').filter(|path| !path.is_empty()) {
        let rel_path = Path::new(relative);
        if !is_production(rel_path) {
            continue;
        }
        let contents = match std::fs::read_to_string(root.join(rel_path)) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => panic!("cannot read {relative}: {error}"),
        };
        let lines = contents.lines().count();
        if lines > LIMIT {
            over.push(format!("{relative}: {lines} lines (limit {LIMIT})"));
        }
    }
    assert!(
        over.is_empty(),
        "BASE-21: production Rust files over {LIMIT} lines:\n{}",
        over.join("\n")
    );
}
