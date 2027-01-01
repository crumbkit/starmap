//! BASE-21: production Rust source file line-count limit.

use std::path::PathBuf;

/// Returns the workspace root.
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root exists")
}

/// BASE-21: every production Rust file under `crates/` stays within 1,000 lines.
#[test]
fn no_production_file_is_over_the_base_21_limit() {
    const LIMIT: usize = 1_000;
    let mut over = Vec::new();
    let mut stack = vec![root().join("crates")];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("crate dir can be listed") {
            let entry = entry.expect("dir entry can be read");
            let path = entry.path();
            let name = entry.file_name();
            if path.is_dir() {
                if name == "tests" || name == "benches" || name == "fixtures" {
                    continue;
                }
                stack.push(path);
                continue;
            }
            if path.extension().is_none_or(|ext| ext != "rs") || name == "tests.rs" {
                continue;
            }
            let lines = std::fs::read_to_string(&path)
                .expect("source file can be read")
                .lines()
                .count();
            if lines > LIMIT {
                over.push(format!("{}: {lines} lines (limit {LIMIT})", path.display()));
            }
        }
    }
    assert!(
        over.is_empty(),
        "BASE-21: production Rust files over {LIMIT} lines:\n{}",
        over.join("\n")
    );
}
