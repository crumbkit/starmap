//! End-to-end tests of how `starmap` prints a path or a value that holds a
//! control or invisible character. Each test runs the built binary in a
//! directory of its own with a cleared environment.

#![cfg(test)]
#![expect(
    clippy::disallowed_methods,
    reason = "BASE-5: these tests use the file system, the clock or sockets themselves, as the rule lets a test do"
)]

use std::fs;
use std::path::Path;

use serde_json::Value;
use snapbox::IntoData as _;
use snapbox::cmd::{Command, OutputAssert};
use tempfile::TempDir;

/// A path that holds a line feed, an escape character and a directional
/// override.
const NAME: &str = "one\ntwo\u{1b}\u{202e}three";

/// [`NAME`] as a toml string spells it.
const IN_TOML: &str = r"one\ntwo\u001B\u202Ethree";

/// [`NAME`] as `starmap` prints it.
const SHOWN: &str = r"one\ntwo\u{1b}\u{202e}three";

/// A spec of one optional variable.
const SPEC: &str = r#"[variables.SHELF_DEBUG]
purpose = "Logs each catalogue query."
type = "boolean"
unset = "optional"
show = "shown"
source = "setting"
"#;

/// A source file that reads the variable of [`SPEC`].
const SOURCE: &str = "fn main() {\n    let _ = std::env::var(\"SHELF_DEBUG\");\n}\n";

/// A clippy.toml that disallows every method that reads the environment.
const CLIPPY: &str = include_str!("../../starmap/tests/example/clippy.toml");

/// Writes `text` to `path` under `dir`, creating its directories.
fn write(dir: &Path, path: &str, text: &str) {
    let path = dir.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Returns a directory that holds `files`, a [`CLIPPY`] clippy.toml and an
/// empty `values.env`.
fn directory(files: &[(&str, &str)]) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "clippy.toml", CLIPPY);
    write(dir.path(), "values.env", "");
    for (path, text) in files {
        write(dir.path(), path, text);
    }
    dir
}

/// Runs the built `starmap` binary with `args` in `dir`, with a cleared
/// environment and its usage log under `dir`'s state directory.
fn starmap(dir: &Path, args: &[&str]) -> OutputAssert {
    Command::new(env!("CARGO_BIN_EXE_starmap"))
        .args(args)
        .current_dir(dir)
        .env_clear()
        .env("XDG_STATE_HOME", dir.join("state"))
        .env("PATH", "/usr/bin:/bin")
        .assert()
}

/// Returns the standard output and then the standard error of `run`, after
/// it asserts that neither holds a character of [`NAME`] that a terminal
/// acts on, and that no line starts with the text after its line feed.
fn text(run: &OutputAssert) -> String {
    let output = run.get_output();
    let text = [&output.stdout, &output.stderr]
        .map(|stream| String::from_utf8(stream.clone()).unwrap())
        .concat();
    assert!(
        !text.contains(['\u{1b}', '\u{202e}', '\u{2028}', '\u{2029}']),
        "{text:?}"
    );
    assert!(
        !text.lines().any(|line| line.starts_with("two")),
        "{text:?}"
    );
    text
}

/// Every command that reads the spec a pointer names.
const READERS: &[&[&str]] = &[
    &["check"],
    &["verify", "--env-file", "values.env"],
    &["explain"],
    &["explain", "--long"],
    &["diff", "HEAD"],
    &["run", "--", "true"],
    &["init", "--clippy"],
    &["init", "--clippy", "--dry-run"],
];

#[test]
fn a_spec_path_that_holds_a_control_character_is_refused_with_its_code() {
    let dir = directory(&[("starmap.toml", "spec = \"one\\ntwo.toml\"\n")]);

    starmap(dir.path(), &["check"])
        .code(1)
        .stdout_eq("")
        .stderr_eq(snapbox::str![[r#"
error: starmap.toml: `spec` holds the character \u{a}, and a path there cannot hold a control or invisible character
  at:    starmap.toml:1:8: here
     1 | spec = "one\ntwo.toml"
       |        ^^^^^^^^^^^^^^^
  help:  write the path without the character, and rename the file or directory when its name holds it
  code:  starmap::spec::bad_path

"#]].raw());
}

#[test]
fn every_command_that_reads_a_pointer_refuses_a_spec_path_with_a_control_character() {
    let pointer = format!("spec = \"{IN_TOML}.toml\"\n");
    let target = format!("{NAME}.toml");
    let dir = directory(&[
        ("starmap.toml", &pointer),
        (&target, SPEC),
        ("src/main.rs", SOURCE),
    ]);

    for args in READERS {
        let run = starmap(dir.path(), args);

        assert!(!run.get_output().status.success(), "{args:?}");
        assert!(run.get_output().stdout.is_empty(), "{args:?}");
        assert!(text(&run).contains("starmap::spec::bad_path"), "{args:?}");
    }
}

#[test]
fn every_command_that_reads_a_pointer_refuses_a_src_path_with_a_control_character() {
    let pointer = format!("spec = \"shelf.toml\"\nsrc = [\"src\", \"{IN_TOML}\"]\n");
    let source = format!("{NAME}/main.rs");
    let dir = directory(&[
        ("starmap.toml", &pointer),
        ("shelf.toml", SPEC),
        (&source, SOURCE),
    ]);

    for args in READERS {
        let run = starmap(dir.path(), args);

        assert!(!run.get_output().status.success(), "{args:?}");
        assert!(
            text(&run).contains("`src[1]` holds the character"),
            "{args:?}"
        );
    }
}

#[test]
fn init_prints_no_path_of_a_pointer_that_holds_a_control_character() {
    let pointer = format!("spec = \"{IN_TOML}.toml\"\nsrc = [\"{IN_TOML}\"]\n");
    let source = format!("{NAME}/main.rs");
    let dir = directory(&[("starmap.toml", &pointer), (&source, SOURCE)]);

    for args in [&["init", "--dry-run"][..], &["init"]] {
        let run = starmap(dir.path(), args).code(1);

        assert!(text(&run).contains("starmap check"), "{args:?}");
    }
    assert!(!dir.path().join(format!("{NAME}.toml")).exists());
}

#[test]
fn a_path_with_a_line_separator_is_refused_without_the_line_that_holds_it() {
    let dir = directory(&[("starmap.toml", "spec = \"one\u{2028}two.toml\"\n")]);

    let run = starmap(dir.path(), &["check"]).code(1);

    assert!(text(&run).contains(r"`spec` holds the character \u{2028}"));
}

#[test]
fn a_pointer_takes_a_path_with_spaces_other_scripts_and_joiners() {
    for name in [
        "my shelf",
        "Bücher",
        "本棚",
        "می\u{200c}خواهم",
        "👩\u{200d}🚀",
    ] {
        let pointer = format!("spec = \"{name}/spec.toml\"\nsrc = [\"{name}/src\"]\n");
        let target = format!("{name}/spec.toml");
        let source = format!("{name}/src/main.rs");
        let dir = directory(&[
            ("starmap.toml", &pointer),
            (&target, SPEC),
            (&source, SOURCE),
        ]);

        let run = starmap(dir.path(), &["check"]).code(0);

        let shown = name
            .replace('\u{200c}', r"\u{200c}")
            .replace('\u{200d}', r"\u{200d}");
        let expected =
            format!("{shown}/spec.toml declares 1 variable, and {shown}/src reads it.\n");
        assert_eq!(text(&run).lines().next(), expected.lines().next());
    }
}

#[test]
fn a_path_that_a_flag_names_prints_with_its_characters_as_codes() {
    let spec = format!("{NAME}.toml");
    let source = format!("{NAME}/main.rs");
    let values = format!("{NAME}.env");
    let dir = directory(&[
        (&spec, SPEC),
        (&source, SOURCE),
        (&values, "SHELF_OTHER=1\n"),
        ("src/main.rs", SOURCE),
    ]);

    for args in [
        &["check", "--spec", &spec, "--src", NAME][..],
        &["verify", "--spec", &spec, "--env-file", &values],
    ] {
        let run = starmap(dir.path(), args).code(0);

        assert!(text(&run).contains(SHOWN), "{args:?}");
    }
}

#[test]
fn init_writes_a_spec_whose_name_holds_a_control_character_and_shows_its_code() {
    let spec = format!("{NAME}.toml");
    let dir = directory(&[("src/main.rs", SOURCE)]);

    let dry = starmap(dir.path(), &["init", "--dry-run", "--spec", &spec]).code(0);
    assert!(text(&dry).contains("Next: Write the file.\n"));

    let run = starmap(dir.path(), &["init", "--spec", &spec]).code(0);
    assert!(text(&run).contains(&format!("Wrote {SHOWN}.toml with 1 variable")));
    assert!(dir.path().join(&spec).exists());
}

#[test]
fn init_json_gives_the_next_command_with_the_path_as_it_is() {
    let spec = format!("{NAME}.toml");
    let dir = directory(&[("src/main.rs", SOURCE)]);

    let run = starmap(dir.path(), &["init", "--json", "--spec", &spec]).code(0);

    let document: Value = serde_json::from_slice(&run.get_output().stdout).unwrap();
    assert_eq!(
        document["next"][0]["commands"][0]["call"],
        format!("starmap check --spec '{spec}'")
    );
}

#[test]
fn check_json_gives_a_path_as_it_is() {
    let spec = format!("{NAME}.toml");
    let dir = directory(&[(&spec, SPEC), ("src/main.rs", SOURCE)]);

    let run = starmap(dir.path(), &["check", "--json", "--spec", &spec]).code(0);

    let document: Value = serde_json::from_slice(&run.get_output().stdout).unwrap();
    assert_eq!(document["data"]["spec"], spec);
}

#[test]
fn check_shows_a_source_file_name_with_its_characters_as_codes() {
    let source = format!("src/{NAME}.rs");
    for read in [
        "fn name(x: &str) {\n    let _ = std::env::var(format!(\"{x}_DEBUG\"));\n}\n",
        "struct Shelf {\n    #[starmap(\"SHELF_DEBUG\", check = known)]\n    debug: bool,\n}\n",
    ] {
        let dir = directory(&[("starmap.toml", SPEC), (&source, read)]);

        let run = starmap(dir.path(), &["check"]);

        assert!(text(&run).contains(SHOWN), "{read}");
    }
}

#[test]
fn init_clippy_shows_a_crate_directory_with_its_characters_as_codes() {
    let manifest = format!("src/{NAME}/Cargo.toml");
    let source = format!("src/{NAME}/src/main.rs");
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "starmap.toml", SPEC);
    write(dir.path(), &manifest, "");
    write(dir.path(), &source, SOURCE);

    for args in [
        &["init", "--clippy", "--dry-run"][..],
        &["init", "--clippy"],
    ] {
        let run = starmap(dir.path(), args).code(0);

        assert!(text(&run).contains(SHOWN), "{args:?}");
    }
}

#[test]
fn run_shows_the_dotenv_path_of_a_pointer_with_its_characters_as_codes() {
    let pointer = format!("spec = \"shelf.toml\"\ndotenv = \"{IN_TOML}\"\n");
    let dir = directory(&[
        ("starmap.toml", &pointer),
        ("shelf.toml", SPEC),
        (NAME, "SHELF_OTHER=1\n"),
    ]);

    let run = starmap(dir.path(), &["run", "--", "true"]).code(0);

    assert!(text(&run).contains(SHOWN));
}

#[test]
fn the_mode_note_shows_a_value_with_its_characters_as_codes() {
    let spec = format!(
        "[mode]\nvariable = \"SHELF_ENV\"\nproduction = [\"prod\"]\n\n[variables.SHELF_ENV]\npurpose = \"Selects the mode.\"\ntype = \"string\"\nunset = {{ default = \"{IN_TOML}\" }}\nshow = \"shown\"\nsource = \"setting\"\n"
    );
    let dir = directory(&[("starmap.toml", &spec), ("src/main.rs", "fn main() {}\n")]);

    for args in [&["check"][..], &["explain"], &["run", "--", "true"]] {
        let run = starmap(dir.path(), args);

        assert!(text(&run).contains(SHOWN), "{args:?}");
    }

    write(dir.path(), ".env", "SHELF_ENV=a\u{1b}\u{202e}b\n");
    let run = starmap(dir.path(), &["run", "--", "true"]).code(0);
    assert!(text(&run).contains(r"a\u{1b}\u{202e}b"));
}
