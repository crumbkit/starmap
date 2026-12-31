//! The checks that starmap's standards.toml adopts the Rust standards and
//! the rules of crumbkit's standard for each crumbkit crate starmap uses,
//! that the `lane` job's `[[job]]` gives each rule that the job checks,
//! and the one case of the suite `gates`, that job's result, and
//! that the `lane` job runs the skill check that KIT-SKILL-1 names, and
//! that starmap adopts repo-standards and its pull requests run the
//! file-size check of REPO-12 and the docs-tree check of REPO-6, REPO-8
//! and REPO-9 and then trew's gate on their results, and that
//! the `lane` job runs the `debug profile` and `rebuild` steps of the Rust
//! standards' BASE-59 and BASE-60.

#![cfg(test)]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use toml_edit::{DocumentMut, Item, Table, TableLike};

/// The commit of trew's tag v0.9.0, whose compliance workflow the
/// `compliance` and `standards` jobs of ci.yml call. v0.9.0 is the first
/// release whose report lists each adopted standard with its version and
/// commit.
const TREW_V0_9_0: &str = "16e6aa0a8a2824a3da36bc54a9dad624fff3eac2";

/// The rules that the `lane` job judges, in the order of the `judges` of
/// its `[[job]]` in standards.toml. starmap's lane is one job. Its clippy,
/// tests and skill check judge every adopted rule of crumbkit's standard
/// but KIT-1 and KIT-3, which a review in standards.toml judges instead.
/// `cargo xtask check` judges the Rust standards' BASE-21, and clippy
/// judges BASE-5, BASE-24, BASE-50 and PROC-1.
const LANE_RULES: [&str; 18] = [
    "crumbkit/KIT-2",
    "crumbkit/KIT-4",
    "crumbkit/KIT-5",
    "crumbkit/KIT-6",
    "crumbkit/KIT-7",
    "crumbkit/KIT-8",
    "crumbkit/KIT-9",
    "crumbkit/KIT-DUR-1",
    "crumbkit/KIT-DUR-2",
    "crumbkit/KIT-PROC-1",
    "crumbkit/KIT-SKILL-1",
    "crumbkit/KIT-USE-1",
    "crumbkit/KIT-USE-2",
    "rust-standards/BASE-5",
    "rust-standards/BASE-21",
    "rust-standards/BASE-24",
    "rust-standards/BASE-50",
    "rust-standards/PROC-1",
];

/// The calls that clippy.toml refuses outside their owning module, for each
/// rule whose binding names clippy: a read of the clock, a call on the file
/// system and a connect of a socket for BASE-5, and a lock, a wait and a
/// poison recovery for BASE-50. Each list holds the calls that starmap
/// makes, so a call that clippy no longer refuses fails this test.
const REFUSED: [(&str, &[&str]); 2] = [
    (
        "BASE-5",
        &[
            "std::time::Instant::now",
            "std::time::SystemTime::now",
            "std::fs::read",
            "std::fs::read_to_string",
            "std::fs::read_dir",
            "std::fs::write",
            "std::fs::File::open",
            "std::fs::File::options",
            "std::fs::create_dir_all",
            "std::fs::remove_file",
            "std::fs::rename",
            "std::fs::metadata",
            "std::fs::symlink_metadata",
            "std::fs::canonicalize",
            "std::fs::set_permissions",
            "std::fs::DirBuilder::new",
            "std::os::unix::net::UnixStream::connect",
            "std::os::unix::net::UnixListener::bind",
            "nix::sys::socket::socket",
            "nix::sys::socket::connect",
            "std::io::stdout",
            "std::io::stderr",
            "std::io::stdin",
        ],
    ),
    (
        "BASE-50",
        &[
            "std::sync::Mutex::lock",
            "std::sync::Mutex::try_lock",
            "std::sync::RwLock::read",
            "std::sync::RwLock::write",
            "std::sync::Condvar::wait",
            "std::sync::PoisonError::into_inner",
        ],
    ),
];

/// The rule bound in rust-standards.toml that `trew report` judges by the
/// version pin in its index.
const PINNED_RULE: &str = "rust-standards/BASE-58";

/// The one case of the suite `gates`: the job that the ruleset of main
/// requires.
const GATE: &str = "lane";

/// The job that runs crumbkit/standards' docs-tree.yml and uploads the
/// results of REPO-6, REPO-8 and REPO-9 that trew's gate reads.
const DOCS_TREE: &str = "docs-tree";

/// Each profile of crumbkit 0.10.0 with the prefix of its rule ids. The
/// `crumbkit` profile's ids are `KIT-<number>`, so it comes last.
const PROFILES: [(&str, &str); 5] = [
    ("crumbkit-durable", "KIT-DUR-"),
    ("crumbkit-process", "KIT-PROC-"),
    ("crumbkit-skills", "KIT-SKILL-"),
    ("crumbkit-usage", "KIT-USE-"),
    ("crumbkit", "KIT-"),
];

/// The repository's root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Returns the text of the file `name` under the repository root.
fn text(name: &str) -> String {
    std::fs::read_to_string(root().join(name))
        .unwrap_or_else(|error| panic!("{name} is in the repository: {error}"))
}

/// Returns the document that the TOML file `name` under the repository
/// root holds.
fn document(name: &str) -> DocumentMut {
    text(name)
        .parse()
        .unwrap_or_else(|error| panic!("{name} is valid TOML: {error}"))
}

/// Returns the strings of the array that `table` holds under `key`.
fn strings(table: &Table, key: &str) -> BTreeSet<String> {
    table
        .get(key)
        .and_then(Item::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(|value| value.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// Returns the tables of the array of tables `key` in `table`.
fn tables<'a>(table: &'a Table, key: &str) -> Vec<&'a Table> {
    table
        .get(key)
        .and_then(Item::as_array_of_tables)
        .map(|values| values.iter().collect())
        .unwrap_or_default()
}

/// Returns the string that `table` holds under `key`.
fn string<'a>(table: &'a dyn TableLike, key: &str) -> &'a str {
    table
        .get(key)
        .and_then(Item::as_str)
        .unwrap_or_else(|| panic!("the table gives no string `{key}`"))
}

/// Returns the `standards` table of crumbkit-standards.toml.
fn map_standards(map: &DocumentMut) -> &dyn TableLike {
    map.get("standards")
        .and_then(Item::as_table_like)
        .expect("the map names its standards")
}

/// Returns the profile whose rules `rule` belongs to.
fn profile_of(rule: &str) -> &'static str {
    PROFILES
        .iter()
        .find(|(_, prefix)| {
            rule.strip_prefix(prefix)
                .is_some_and(|rest| rest.chars().all(|c| c.is_ascii_digit()))
        })
        .map(|(profile, _)| *profile)
        .unwrap_or_else(|| panic!("{rule} belongs to no profile of crumbkit 0.10.0"))
}

/// Returns the ids of the rules that the index standards/crumbkit.toml
/// lists for the profiles that crumbkit-standards.toml adopts.
fn adopted_rules() -> BTreeSet<String> {
    let profiles = strings(&document("crumbkit-standards.toml"), "profiles");
    let index = document("standards/crumbkit.toml");
    let rules = index
        .get("rules")
        .and_then(Item::as_table)
        .expect("the index lists its rules under [rules]");
    rules
        .iter()
        .map(|(rule, _)| rule)
        .filter(|rule| profiles.contains(profile_of(rule)))
        .map(str::to_owned)
        .collect()
}

/// Returns the full names of the rules that a `[[review]]` of
/// standards.toml judges.
fn reviewed_rules() -> BTreeSet<String> {
    tables(&document("standards.toml"), "review")
        .into_iter()
        .map(|review| string(review, "rule").to_owned())
        .collect()
}

#[test]
fn standards_toml_adopts_three_standards_with_their_indexes() {
    let standards = document("standards.toml");
    assert_eq!(string(standards.as_table(), "schema"), "trew/standards/v3");
    assert_eq!(
        string(standards.as_table(), "repository"),
        "crumbkit/starmap"
    );
    let adopted: Vec<(&str, &str)> = tables(&standards, "adopt")
        .into_iter()
        .map(|adopt| (string(adopt, "file"), string(adopt, "index")))
        .collect();
    assert_eq!(
        adopted,
        [
            ("rust-standards.toml", "standards/rust-standards.toml"),
            ("crumbkit-standards.toml", "standards/crumbkit.toml"),
            ("repo-standards.toml", "standards/repo-standards.toml"),
        ]
    );
    // Each index names each rule's profile, which trew/index/v3 and newer
    // do. The Rust standards' and repo-standards' indexes are v5, which
    // scripts/write-index writes today.
    let schemas: Vec<(&str, String)> = adopted
        .iter()
        .map(|(_, index)| {
            let schema = string(document(index).as_table(), "schema").to_owned();
            (*index, schema)
        })
        .collect();
    assert_eq!(
        schemas,
        [
            ("standards/rust-standards.toml", "trew/index/v5".to_owned()),
            ("standards/crumbkit.toml", "trew/index/v5".to_owned()),
            ("standards/repo-standards.toml", "trew/index/v5".to_owned()),
        ]
    );
    let map = document("crumbkit-standards.toml");
    assert_eq!(string(map.as_table(), "schema"), "crumbkit/adoption/v1");
    let version = map_standards(&map);
    assert_eq!(string(version, "version"), "0.10.0");
    assert_eq!(
        string(version, "commit"),
        string(document("standards/crumbkit.toml").as_table(), "commit"),
        "the map and the index name the same crumbkit commit"
    );
}

#[test]
fn every_index_names_the_same_crumbkit_standards_commit() {
    let standards = document("standards.toml");
    assert_eq!(string(standards.as_table(), "set"), "crumbkit/standards");
    let commits: BTreeSet<String> = tables(&standards, "adopt")
        .into_iter()
        .map(|adopt| {
            let index = document(string(adopt, "index"));
            string(index.as_table(), "groups_commit").to_owned()
        })
        .collect();
    assert_eq!(
        commits.len(),
        1,
        "trew names the standards commit only when every index names the same one: {commits:?}"
    );
}

#[test]
fn the_suite_gates_holds_the_lane_job_in_the_testing_group() {
    let standards = document("standards.toml");
    let suites = tables(&standards, "suite");
    let [suite] = suites.as_slice() else {
        panic!("standards.toml declares one suite, not {}", suites.len());
    };
    assert_eq!(string(*suite, "name"), "gates");
    assert_eq!(
        strings(suite, "groups"),
        BTreeSet::from(["testing".to_owned()])
    );
    assert_eq!(strings(suite, "cases"), BTreeSet::from([GATE.to_owned()]));
}

#[test]
fn crumbkit_standards_toml_binds_each_rule_of_each_adopted_profile_once() {
    let map = document("crumbkit-standards.toml");
    let bound: Vec<String> = tables(&map, "binding")
        .into_iter()
        .map(|binding| string(binding, "rule").to_owned())
        .collect();
    let unique: BTreeSet<String> = bound.iter().cloned().collect();
    assert_eq!(
        bound.len(),
        unique.len(),
        "a rule is bound twice: {bound:?}"
    );
    assert_eq!(unique, adopted_rules());
}

/// Returns each crumbkit crate with a profile that a package of the
/// workspace names as a normal or build dependency: the crates whose
/// profiles KIT-7 asks starmap to adopt. A dev-dependency such as
/// crumbkit-test and a crate with no profile such as crumbkit-child need
/// none.
fn profiled_dependencies() -> BTreeSet<String> {
    let output = Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--offline",
        ])
        .current_dir(root())
        .output()
        .expect("cargo starts");
    assert!(output.status.success(), "{output:?}");
    let metadata: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("cargo metadata prints JSON");
    let packages = metadata["packages"].as_array().expect("a packages array");
    packages
        .iter()
        .flat_map(|package| package["dependencies"].as_array().into_iter().flatten())
        .filter(|dependency| dependency["kind"].is_null() || dependency["kind"] == "build")
        .filter_map(|dependency| dependency["name"].as_str())
        .filter(|name| PROFILES.iter().any(|(profile, _)| profile == name))
        .map(str::to_owned)
        .collect()
}

#[test]
fn crumbkit_standards_toml_adopts_the_profile_of_each_crumbkit_crate_starmap_uses() {
    assert_eq!(
        strings(&document("crumbkit-standards.toml"), "profiles"),
        profiled_dependencies(),
        "KIT-7: crumbkit-standards.toml's `profiles` names each crumbkit crate with a \
         profile that a package of the workspace names as a normal or build dependency"
    );
}

/// Returns the name of each crumbkit crate that the workspace names from
/// crates.io, of any kind, with the version Cargo.lock holds for it. The
/// workspace's own crumbkit-starmap, which Cargo.toml names by path, is
/// not a crumbkit crate.
fn locked_crumbkit_crates() -> Vec<(String, String)> {
    let lock = document("Cargo.lock");
    let packages = tables(&lock, "package");
    let workspace = document("Cargo.toml");
    let named: BTreeSet<String> = workspace
        .get("workspace")
        .and_then(|workspace| workspace.get("dependencies"))
        .and_then(Item::as_table)
        .expect("Cargo.toml names its workspace dependencies")
        .iter()
        .filter(|(name, entry)| {
            name.starts_with("crumbkit")
                && !entry
                    .as_table_like()
                    .is_some_and(|entry| entry.contains_key("path"))
        })
        .map(|(name, _)| name.to_owned())
        .collect();
    assert!(!named.is_empty(), "the workspace names no crumbkit crate");
    named
        .into_iter()
        .map(|name| {
            let versions: Vec<&str> = packages
                .iter()
                .filter(|package| string(**package, "name") == name)
                .map(|package| string(*package, "version"))
                .collect();
            assert_eq!(
                versions.len(),
                1,
                "Cargo.lock holds one {name}: {versions:?}"
            );
            let version = versions.first().map(|version| (*version).to_owned());
            (name, version.unwrap_or_default())
        })
        .collect()
}

#[test]
fn cargo_lock_holds_the_crumbkit_version_that_crumbkit_standards_toml_names() {
    let map = document("crumbkit-standards.toml");
    let version = string(map_standards(&map), "version");
    for (name, locked) in locked_crumbkit_crates() {
        assert_eq!(
            locked, version,
            "Cargo.lock holds {name} {locked}, and crumbkit-standards.toml adopts crumbkit \
             {version}; move the map, its commit and standards/crumbkit.toml with the crate"
        );
    }
}

/// Returns the full names of the rules of `standard` that the `lane` job
/// judges.
fn lane_rules(standard: &str) -> BTreeSet<String> {
    LANE_RULES
        .iter()
        .filter(|rule| rule.starts_with(&format!("{standard}/")))
        .map(|rule| (*rule).to_owned())
        .collect()
}

#[test]
fn each_crumbkit_rule_takes_the_lanes_result_or_a_review_and_never_both() {
    let lane = lane_rules("crumbkit");
    let reviewed: BTreeSet<String> = reviewed_rules()
        .into_iter()
        .filter(|rule| rule.starts_with("crumbkit/"))
        .collect();
    assert!(
        lane.is_disjoint(&reviewed),
        "a rule that the lane checks takes the lane's result, not a review: {:?}",
        lane.intersection(&reviewed).collect::<Vec<_>>()
    );
    let judged: BTreeSet<String> = lane.union(&reviewed).cloned().collect();
    let adopted: BTreeSet<String> = adopted_rules()
        .into_iter()
        .map(|rule| format!("crumbkit/{rule}"))
        .collect();
    assert_eq!(judged, adopted);
}

#[test]
fn each_bound_rust_rule_takes_the_lanes_result_or_its_pins() {
    let map = document("rust-standards.toml");
    let bound: BTreeSet<String> = tables(&map, "binding")
        .into_iter()
        .map(|binding| format!("rust-standards/{}", string(binding, "rule")))
        .collect();
    let mut judged = lane_rules("rust-standards");
    assert!(
        judged.insert(PINNED_RULE.to_owned()),
        "trew refuses a result for a rule that it judges by a pin"
    );
    assert_eq!(judged, bound);
}

#[test]
fn the_lane_job_runs_the_checks_that_the_rust_rules_name() {
    let ci = text(".github/workflows/ci.yml");
    let lane = job(&ci, "lane");
    for (step, rules) in [
        (
            "run: cargo clippy --locked --workspace --all-targets --all-features\n",
            "BASE-5, BASE-24, BASE-50 and PROC-1",
        ),
        ("run: cargo xtask check", "BASE-21"),
    ] {
        assert!(lane.contains(step), "{rules}: the `lane` job runs `{step}`");
    }
}

/// BASE-59 and BASE-60: the `lane` job runs the `debug profile` step right
/// after `format` and the `rebuild` step right after `tests`, as rust-lane.yml
/// of the Rust standards does, and the index that lists both rules is written
/// at the commit that rust-standards.toml names, the commit the steps are
/// copied from.
#[test]
fn the_lane_job_runs_the_debug_profile_and_rebuild_steps_of_the_maps_commit() {
    let ci = text(".github/workflows/ci.yml");
    let lane = job(&ci, "lane");
    let steps: Vec<&str> = lane
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("- name: "))
        .collect();
    for (before, step) in [("format", "debug profile"), ("tests", "rebuild")] {
        let position = steps
            .iter()
            .position(|name| *name == before)
            .unwrap_or_else(|| panic!("the `lane` job has a `{before}` step: {steps:?}"));
        assert_eq!(
            steps.get(position + 1),
            Some(&step),
            "the `lane` job runs `{step}` right after `{before}`: {steps:?}"
        );
    }
    let index = document("standards/rust-standards.toml");
    assert_eq!(
        string(index.as_table(), "commit"),
        string(map_standards(&document("rust-standards.toml")), "commit"),
        "write the index again with trew's scripts/write-index at the map's commit"
    );
    let rules = index
        .get("rules")
        .and_then(Item::as_table)
        .expect("the index lists its rules under [rules]");
    for rule in ["BASE-59", "BASE-60"] {
        assert!(rules.contains_key(rule), "the index lists {rule}");
    }
}

#[test]
fn clippy_toml_refuses_the_calls_of_base_5_and_base_50_outside_their_owners() {
    let clippy = document("clippy.toml");
    let refused: BTreeSet<&str> = clippy
        .get("disallowed-methods")
        .and_then(Item::as_array)
        .expect("clippy.toml has disallowed-methods")
        .iter()
        .filter_map(|entry| entry.as_inline_table()?.get("path")?.as_str())
        .collect();
    for (rule, paths) in REFUSED {
        for path in paths {
            assert!(
                refused.contains(path),
                "{rule}: clippy.toml refuses {path} outside its owner"
            );
        }
    }
    let macros: BTreeSet<&str> = clippy
        .get("disallowed-macros")
        .and_then(Item::as_array)
        .expect("clippy.toml has disallowed-macros")
        .iter()
        .filter_map(|entry| entry.as_inline_table()?.get("path")?.as_str())
        .collect();
    for path in ["std::println", "std::eprintln", "std::print", "std::eprint"] {
        assert!(macros.contains(path), "BASE-5: clippy.toml refuses {path}");
    }
}

#[test]
fn each_owner_of_base_5_and_base_50_suppresses_clippy_with_the_rules_reason() {
    let map = document("rust-standards.toml");
    for (rule, _) in REFUSED {
        let binding = tables(&map, "binding")
            .into_iter()
            .find(|binding| string(*binding, "rule") == rule)
            .unwrap_or_else(|| panic!("rust-standards.toml binds {rule}"));
        let owners = strings(binding, "owners");
        assert!(!owners.is_empty(), "{rule}: the binding names its owners");
        for owner in owners {
            assert!(
                text(&owner).contains(&format!("reason = \"{rule}: ")),
                "{rule}: {owner} suppresses clippy with an `expect` whose reason starts with {rule}"
            );
        }
    }
}

/// Returns each Rust file under `dir`, at any depth.
fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut dirs = vec![dir.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        let entries = std::fs::read_dir(&dir)
            .unwrap_or_else(|error| panic!("{} can be listed: {error}", dir.display()));
        for entry in entries {
            let path = entry.expect("a directory entry can be read").path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// Reports whether `path`, relative to the repository root, holds test
/// code: a file under a `tests` directory or a file named tests.rs.
fn is_test_code(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == "tests.rs")
        || path.components().any(|part| part.as_os_str() == "tests")
}

/// Returns each attribute of `source` that expects or allows
/// `clippy::disallowed_methods` for a whole module: an inner attribute,
/// which covers the file or the inline module it opens, or an outer one
/// on a `mod` item. An inner `cfg_attr(test, ..)` is left out, because it
/// applies only when Cargo builds a test target.
fn module_wide_suppressions(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = source;
    while let Some(start) = rest.find("#[").into_iter().chain(rest.find("#![")).min() {
        let attribute = &rest[start..];
        let mut depth = 0_usize;
        let end = attribute
            .char_indices()
            .find_map(|(index, c)| {
                match c {
                    '[' => depth += 1,
                    ']' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(index + 1);
                        }
                    }
                    _ => {}
                }
                None
            })
            .unwrap_or(attribute.len());
        let (text, after) = attribute.split_at(end);
        // BASE-5 lets test code call the banned methods through one
        // `cfg_attr(test, allow(..))`, which production builds never see.
        let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let test_only = compact.starts_with("#![cfg_attr(test,");
        let suppresses = !test_only
            && text.contains("disallowed_methods")
            && (text.contains("expect(") || text.contains("allow("));
        let inner = text.starts_with("#![");
        let on_module = || {
            let mut item = after.trim_start();
            while item.starts_with("#[") {
                item = item
                    .split_once(']')
                    .map_or("", |(_, next)| next)
                    .trim_start();
            }
            let item = item
                .strip_prefix("pub(crate) ")
                .or_else(|| item.strip_prefix("pub(super) "))
                .or_else(|| item.strip_prefix("pub "))
                .unwrap_or(item);
            item.starts_with("mod ")
        };
        if suppresses && (inner || on_module()) {
            found.push(text.to_owned());
        }
        rest = after;
    }
    found
}

#[test]
fn no_production_module_suppresses_disallowed_methods_as_a_whole() {
    // clippy::disallowed_methods is one lint for every clippy.toml entry,
    // so a module-wide `expect` for one rule's calls also lets the
    // module expose secrets (BASE-24), read the environment, spawn
    // processes (PROC-1), take locks (BASE-50) and read the clock
    // (BASE-5). Each owner puts its `expect` on the function or
    // statement that makes the call instead.
    let root = root();
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root.join("crates"))
        .expect("crates/ can be listed")
        .map(|entry| entry.expect("crates/ entry can be read").path().join("src"))
        .collect();
    dirs.push(root.join("xtask/src"));
    let mut offenders = Vec::new();
    for dir in dirs.iter().filter(|dir| dir.is_dir()) {
        for path in rust_files(dir) {
            let relative = path.strip_prefix(&root).unwrap_or(&path).to_path_buf();
            if is_test_code(&relative) {
                continue;
            }
            let source = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("{} can be read: {error}", path.display()));
            for attribute in module_wide_suppressions(&source) {
                offenders.push(format!("{}: {attribute}", relative.display()));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "each production module puts its disallowed_methods `expect` on the function or statement that makes the call, never on the whole module:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn module_wide_suppressions_finds_inner_and_mod_attributes_only() {
    let inner = "#![expect(\n    clippy::disallowed_methods,\n    reason = \"r\"\n)]\nfn f() {}\n";
    assert_eq!(module_wide_suppressions(inner).len(), 1);
    let allow = "#![allow(clippy::unwrap_used, clippy::disallowed_methods)]\n";
    assert_eq!(module_wide_suppressions(allow).len(), 1);
    let on_mod =
        "#[cfg(unix)]\n#[allow(clippy::disallowed_methods)]\n#[cfg(test)]\npub(crate) mod io;\n";
    assert_eq!(module_wide_suppressions(on_mod).len(), 1);
    let on_fn = "#[expect(clippy::disallowed_methods, reason = \"r\")]\nfn now() {}\n";
    assert!(module_wide_suppressions(on_fn).is_empty());
    let other = "#![expect(clippy::unwrap_used, reason = \"r\")]\nmod a;\n";
    assert!(module_wide_suppressions(other).is_empty());
    let test_only =
        "#![cfg_attr(test, allow(clippy::disallowed_methods, reason = \"BASE-5: test code\"))]\n";
    assert!(module_wide_suppressions(test_only).is_empty());
    let split =
        "#![cfg_attr(\n    test,\n    allow(clippy::disallowed_methods, reason = \"r\")\n)]\n";
    assert!(module_wide_suppressions(split).is_empty());
    let wider = "#![cfg_attr(any(test, feature = \"x\"), allow(clippy::disallowed_methods))]\n";
    assert_eq!(module_wide_suppressions(wider).len(), 1);
    let production = "#![cfg_attr(not(test), allow(clippy::disallowed_methods))]\n";
    assert_eq!(module_wide_suppressions(production).len(), 1);
}

/// Returns the text of the job `name` of ci.yml, up to the comment that
/// opens the next job.
fn job<'a>(ci: &'a str, name: &str) -> &'a str {
    ci.split_once(&format!("\n  {name}:\n"))
        .and_then(|(_, rest)| rest.split("\n\n  # ").next())
        .unwrap_or_else(|| panic!("ci.yml has a `{name}` job"))
}

#[test]
fn the_lane_job_runs_the_skill_check_that_kit_skill_1_names() {
    let ci = text(".github/workflows/ci.yml");
    let lane = job(&ci, "lane");
    assert!(
        lane.contains("run: cargo install cargo-crumbkit --version 0.10.0 --locked"),
        "the `lane` job installs the cargo-crumbkit of the adopted crumbkit release"
    );
    assert!(
        lane.contains("run: cargo crumbkit tool-skill check --bin starmap"),
        "KIT-SKILL-1: the `lane` job of ci.yml runs `cargo crumbkit tool-skill check --bin starmap`"
    );
}

#[test]
fn ci_yml_runs_on_a_daily_schedule_and_the_lane_job_does_not_skip_it() {
    let ci = text(".github/workflows/ci.yml");
    let triggers = ci
        .split_once("\non:\n")
        .and_then(|(_, rest)| rest.split("\n\n").next())
        .expect("ci.yml has an `on` table");
    assert!(
        triggers.contains("  schedule:\n    - cron: "),
        "ci.yml runs on a schedule, so the compliance report judges main daily: {triggers}"
    );
    let lane = job(&ci, "lane");
    assert!(
        !lane.lines().any(|line| line.starts_with("    if:")),
        "the `lane` job runs on every event of ci.yml, the schedule included"
    );
    assert!(
        !lane.contains("continue-on-error"),
        "the `lane` job fails when one of its steps fails"
    );
}

#[test]
fn the_lane_and_file_size_jobs_entries_judge_their_rules_and_docs_tree_judges_nothing() {
    let standards = document("standards.toml");
    let entries: Vec<(&str, Vec<&str>)> = tables(&standards, "job")
        .into_iter()
        .map(|entry| {
            let judges = entry
                .get("judges")
                .and_then(Item::as_array)
                .map(|ids| ids.iter().filter_map(|id| id.as_str()).collect())
                .unwrap_or_default();
            (string(entry, "name"), judges)
        })
        .collect();
    let case = format!("gates/{GATE}");
    let mut judged = LANE_RULES.to_vec();
    judged.push(case.as_str());
    assert_eq!(
        entries,
        [
            (GATE, judged),
            ("file-size", vec!["repo-standards/REPO-12"]),
            (DOCS_TREE, vec![]),
        ],
        "standards.toml has three `[[job]]` entries: the `lane` job's, which judges the lane's \
         rules and then the case of the suite `gates`, the `file-size` job's, which judges \
         REPO-12, and the `docs-tree` job's, which judges nothing because its artifact \
         gives the rules their results"
    );
}

#[test]
fn the_compliance_job_passes_the_lane_file_size_and_docs_tree_results_to_trew_v0_9_0_on_main() {
    let ci = text(".github/workflows/ci.yml");
    let compliance = job(&ci, "compliance");
    assert!(
        compliance.contains(&format!(
            "uses: crumbkit/trew/.github/workflows/compliance.yml@{TREW_V0_9_0} # v0.9.0"
        )),
        "the `compliance` job calls trew's compliance.yml at v0.9.0: {compliance}"
    );
    assert!(
        compliance.contains("    needs: [lane, file-size, docs-tree]\n"),
        "the `compliance` job runs after the `lane`, `file-size` and `docs-tree` jobs: \
         {compliance}"
    );
    for condition in [
        "!cancelled()",
        "github.event_name != 'pull_request'",
        "github.event_name != 'merge_group'",
        "github.ref == 'refs/heads/main'",
    ] {
        assert!(
            compliance.contains(condition),
            "the `compliance` job runs only when {condition}: {compliance}"
        );
    }
    assert!(
        compliance.contains(
            "    with:\n      needs: ${{ toJSON(needs) }}\n      results-artifact: docs-tree"
        ),
        "the `compliance` job passes GitHub's `needs` and the `docs-tree` job's results \
         artifact to trew: {compliance}"
    );
}

#[test]
fn no_job_or_script_of_starmap_writes_a_results_file() {
    let ci = text(".github/workflows/ci.yml");
    assert!(
        !ci.contains("\n  results:\n"),
        "ci.yml has no `results` job that writes a results file"
    );
    assert!(
        !ci.contains("compliance-results"),
        "ci.yml names no results script or artifact"
    );
    assert!(
        !root().join("scripts/compliance-results.sh").exists(),
        "trew's `results from-jobs` takes the place of scripts/compliance-results.sh"
    );
}

/// The ruleset requires `standards / compliance`, so the `standards` job
/// waits for the `lane`, `file-size` and `docs-tree` jobs and passes their
/// results and the `docs-tree` job's artifact to trew's gate: a failed,
/// cancelled or skipped `file-size` job fails REPO-12 or leaves it
/// unreadable, a docs tree that breaks REPO-6, REPO-8 or REPO-9 fails that
/// rule, and the gate fails either way.
#[test]
fn the_standards_job_gates_each_pull_request_on_the_lane_file_size_and_docs_tree_results() {
    let ci = text(".github/workflows/ci.yml");
    let standards = job(&ci, "standards");
    assert!(
        standards.contains("    needs: [lane, file-size, docs-tree]\n"),
        "the `standards` job runs after the `lane`, `file-size` and `docs-tree` jobs: \
         {standards}"
    );
    assert!(
        standards.contains(
            "    if: >-\n      !cancelled()\n      && github.event_name == 'pull_request'\n    \
             permissions:\n"
        ),
        "the `standards` job runs on each pull request unless the run is cancelled: {standards}"
    );
    assert!(
        standards.contains(
            "    with:\n      needs: ${{ toJSON(needs) }}\n      results-artifact: docs-tree\n      \
             gate: true"
        ),
        "the `standards` job passes GitHub's `needs` and the `docs-tree` job's results \
         artifact to trew's gate: {standards}"
    );
    assert!(
        standards.contains(&format!(
            "uses: crumbkit/trew/.github/workflows/compliance.yml@{TREW_V0_9_0} # v0.9.0"
        )),
        "the `standards` job calls trew's compliance.yml at v0.9.0: {standards}"
    );
}

/// REPO-2, REPO-3 and REPO-4 are bound to the Dependabot file, which meets
/// them. REPO-5 is bound to whoever merges a security update, which a
/// review checks. REPO-6 to REPO-9 are bound to DOCS.md and docs/.
/// REPO-10 and REPO-11 are bound to secrets.toml, whose one record points
/// to crumbkit/crumbkit's record of the shared release key. REPO-12 is
/// bound to the `file-size` job of ci.yml.
#[test]
fn repo_standards_toml_binds_the_rules_starmap_meets() {
    let map = document("repo-standards.toml");
    assert_eq!(
        string(map.as_table(), "schema"),
        "repo-standards/adoption/v1"
    );
    let bindings: Vec<(&str, BTreeSet<String>)> = tables(&map, "binding")
        .into_iter()
        .map(|binding| (string(binding, "rule"), strings(binding, "owners")))
        .collect();
    assert_eq!(
        bindings,
        [
            ("REPO-1", BTreeSet::from(["AGENTS.md".to_owned()])),
            (
                "REPO-2",
                BTreeSet::from([".github/dependabot.yml".to_owned()])
            ),
            (
                "REPO-3",
                BTreeSet::from([".github/dependabot.yml".to_owned()])
            ),
            (
                "REPO-4",
                BTreeSet::from([".github/dependabot.yml".to_owned()])
            ),
            (
                "REPO-5",
                BTreeSet::from([
                    "whoever merges a Dependabot security-update pull request".to_owned()
                ])
            ),
            (
                "REPO-6",
                BTreeSet::from(["DOCS.md".to_owned(), "AGENTS.md".to_owned()])
            ),
            ("REPO-7", BTreeSet::from(["DOCS.md".to_owned()])),
            (
                "REPO-8",
                BTreeSet::from(["DOCS.md".to_owned(), "docs/".to_owned()])
            ),
            (
                "REPO-9",
                BTreeSet::from(["DOCS.md".to_owned(), "docs/".to_owned()])
            ),
            ("REPO-10", BTreeSet::from(["secrets.toml".to_owned()])),
            ("REPO-11", BTreeSet::from(["secrets.toml".to_owned()])),
            (
                "REPO-12",
                BTreeSet::from([
                    ".github/workflows/ci.yml".to_owned(),
                    "every source file".to_owned(),
                ])
            ),
        ]
    );
}

/// REPO-12: the `file-size` job runs crumbkit/standards' file-size.yml on
/// each pull request, in the merge queue and in each run on main. The
/// workflow downloads bin/file-size from the commit that
/// standards/repo-standards.toml names, so the job pins file-size.yml at
/// that same commit, and the index lists REPO-12.
#[test]
fn the_file_size_job_runs_on_pull_requests_and_on_main_at_the_index_commit() {
    let index = document("standards/repo-standards.toml");
    let commit = string(index.as_table(), "commit");
    let rules = index
        .get("rules")
        .and_then(Item::as_table_like)
        .expect("the index has a [rules] table");
    assert!(rules.contains_key("REPO-12"), "the index lists REPO-12");
    let ci = text(".github/workflows/ci.yml");
    let file_size = job(&ci, "file-size");
    assert!(
        file_size.contains(
            "    if: github.event_name == 'pull_request' || github.event_name == 'merge_group' \
             || github.ref == 'refs/heads/main'\n"
        ),
        "the `file-size` job runs on pull requests, in the merge queue and on main: {file_size}"
    );
    let uses = format!("    uses: crumbkit/standards/.github/workflows/file-size.yml@{commit}");
    assert!(
        file_size.lines().any(|line| line == uses),
        "the `file-size` job calls file-size.yml at the index's commit {commit}: {file_size}"
    );
}

/// REPO-6, REPO-8 and REPO-9: the `docs-tree` job runs crumbkit/standards'
/// docs-tree.yml on each pull request, in the merge queue and in each run
/// on main, at the commit that standards/repo-standards.toml names, so the
/// workflow and the bin/docs-tree it downloads move together. It runs
/// without `gate`, so it uploads the results in every run, which the
/// `standards` and `compliance` jobs pass to trew.
#[test]
fn the_docs_tree_job_uploads_its_results_at_the_index_commit() {
    let index = document("standards/repo-standards.toml");
    let commit = string(index.as_table(), "commit");
    let ci = text(".github/workflows/ci.yml");
    let docs_tree = job(&ci, DOCS_TREE);
    assert!(
        docs_tree.contains(
            "    if: github.event_name == 'pull_request' || github.event_name == 'merge_group' \
             || github.ref == 'refs/heads/main'\n"
        ),
        "the `docs-tree` job runs on pull requests, in the merge queue and on main: {docs_tree}"
    );
    let uses = format!("    uses: crumbkit/standards/.github/workflows/docs-tree.yml@{commit}");
    assert!(
        docs_tree.lines().any(|line| line == uses),
        "the `docs-tree` job calls docs-tree.yml at the index's commit {commit}: {docs_tree}"
    );
    assert!(
        !docs_tree.contains("gate:"),
        "the `docs-tree` job runs without `gate`, so it uploads the results that trew's gate \
         reads in every run: {docs_tree}"
    );
}

/// DOCS.md exists, so starmap opts out of no rule of repo-standards, and
/// trew cannot judge REPO-5, so a review row judges it for at most 365
/// days.
#[test]
fn standards_toml_opts_out_of_no_repo_rule_and_reviews_repo_5_yearly() {
    let standards = document("standards.toml");
    let opted_out: Vec<&str> = tables(&standards, "opt_out")
        .into_iter()
        .map(|entry| string(entry, "rule"))
        .filter(|rule| rule.starts_with("repo-standards/"))
        .collect();
    assert_eq!(
        opted_out,
        Vec::<&str>::new(),
        "starmap opts out of no repo-standards rule"
    );
    let reviews: Vec<&Table> = tables(&standards, "review")
        .into_iter()
        .filter(|review| string(*review, "rule") == "repo-standards/REPO-5")
        .collect();
    let [review] = reviews.as_slice() else {
        panic!(
            "standards.toml has one review of REPO-5, not {}",
            reviews.len()
        );
    };
    assert_eq!(
        review.get("max_age_days").and_then(Item::as_integer),
        Some(365),
        "the review of REPO-5 stays in date for 365 days"
    );
}

/// trew judges REPO-10 and REPO-11 only through the secrets checks of a
/// `trew/index/v5` index, which trew 0.7.0's write-index and newer write.
#[test]
fn the_repo_standards_index_carries_both_secrets_checks() {
    let index = document("standards/repo-standards.toml");
    assert_eq!(string(index.as_table(), "schema"), "trew/index/v5");
    let checks: Vec<(&str, &str)> = tables(&index, "secrets")
        .into_iter()
        .map(|check| (string(check, "rule"), string(check, "check")))
        .collect();
    assert_eq!(checks, [("REPO-10", "records"), ("REPO-11", "rotation")]);
}
