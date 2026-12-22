//! End-to-end tests of `starmap verify`. Each test runs the built binary in
//! `tests/fixtures/verify` or in a directory of its own, with a cleared
//! environment and a state directory of its own. verify asks no secret
//! store, so no test runs `op` or reads the Keychain. Every value is made
//! up.

#![cfg(test)]
#![expect(
    clippy::disallowed_methods,
    reason = "BASE-5: these tests use the file system, the clock or sockets themselves, as the rule lets a test do"
)]

use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use snapbox::cmd::Command;

/// The directory that holds the fixtures of `verify`, relative to this
/// package.
const FIXTURES: &str = "tests/fixtures/verify";

/// The spec of the fixtures, with a `[mode]` table and seven variables.
const SPEC: &str = include_str!("fixtures/verify/starmap.toml");

/// A spec with a group, an open family and a listed family.
const GROUPS: &str = include_str!("fixtures/verify/groups.toml");

/// A spec with a required secret that has no bind.
const UNBOUND: &str = include_str!("fixtures/verify/unbound.toml");

/// What one run printed and logged, and its exit code.
struct Ran {
    code: i32,
    stdout: String,
    stderr: String,
    log: String,
}

impl Ran {
    /// Checks the exit code, standard output and standard error.
    #[track_caller]
    fn printed(&self, code: i32, stdout: &str, stderr: &str) {
        assert_eq!(
            (self.code, self.stdout.as_str(), self.stderr.as_str()),
            (code, stdout, stderr)
        );
    }

    /// Returns the lists `undeclared` and `unnamed` of the JSON document.
    fn outside(&self) -> (Value, Value) {
        let mut document: Value = serde_json::from_str(&self.stdout).unwrap();
        let data = &mut document["data"];
        (data["undeclared"].take(), data["unnamed"].take())
    }

    /// Returns the code of each failure in the JSON document.
    fn codes(&self) -> Vec<String> {
        self.failures("code")
    }

    /// Returns the message of each failure in the JSON document.
    fn messages(&self) -> Vec<String> {
        self.failures("message")
    }

    /// Returns the text `field` of each failure in the JSON document.
    fn failures(&self, field: &str) -> Vec<String> {
        let document: Value = serde_json::from_str(&self.stdout).unwrap();
        document["failures"]
            .as_array()
            .unwrap()
            .iter()
            .map(|failure| failure[field].as_str().unwrap().to_owned())
            .collect()
    }
}

/// Runs the built `starmap` binary with `verify` and `args` in `dir`, with
/// a cleared environment plus `env` and its usage log in a temporary
/// directory.
fn verify_with(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Ran {
    let state = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_starmap"))
        .arg("verify")
        .args(args)
        .current_dir(dir)
        .env_clear()
        .env("XDG_STATE_HOME", state.path())
        .envs(env.iter().copied())
        .output()
        .unwrap();
    Ran {
        code: output.status.code().unwrap(),
        stdout: String::from_utf8(output.stdout).unwrap(),
        stderr: String::from_utf8(output.stderr).unwrap(),
        log: fs::read_to_string(state.path().join("starmap").join("usage.jsonl")).unwrap(),
    }
}

/// Runs `starmap verify` with `args` in `dir`, with a cleared environment.
fn verify(dir: &Path, args: &[&str]) -> Ran {
    verify_with(dir, args, &[])
}

/// Returns a directory that holds `spec` as `starmap.toml` and `env` as
/// `.env.staging`.
fn checkout(spec: &str, env: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("starmap.toml"), spec).unwrap();
    fs::write(dir.path().join(".env.staging"), env).unwrap();
    dir
}

/// Returns the code of each finding of `env` against `spec` in the mode
/// that the file decides.
fn codes(spec: &str, env: &str) -> Vec<String> {
    let dir = checkout(spec, env);
    verify(dir.path(), &["--env-file", ".env.staging", "--json"]).codes()
}

/// Returns the declaration of the setting `name` with the type string, and
/// `rest` in place of its source.
fn variable(name: &str, unset: &str, show: &str, rest: &str) -> String {
    format!(
        "[variables.{name}]\npurpose = \"A made-up variable.\"\ntype = \"string\"\nunset = {unset}\nshow = \"{show}\"\n{rest}\n\n"
    )
}

const BOUND: &str =
    "source = \"secret\"\nbind = { one-password = \"op://Personal/shelf mirror/token\" }";

const PASSES: &str = ".env.staging satisfies starmap.toml in production mode. Of 7 declared variables, the file sets 3, 2 are supplied when the program starts, 1 takes its default and 1 stays unset.\n";

const PRODUCTION: &str =
    "SHELF_ENV=prod\nSHELF_CATALOGUE_URL=https://catalogue.example/\nSHELF_PAGE_SIZE=50\n";

#[test]
fn a_file_that_satisfies_the_spec_passes_and_counts_where_each_variable_comes_from() {
    let args = ["--env-file", ".env.staging", "--mode", "production"];
    verify(Path::new(FIXTURES), &args).printed(0, PASSES, "");
}

#[test]
fn without_a_mode_the_file_decides_it() {
    verify(Path::new(FIXTURES), &["--env-file", ".env.staging"]).printed(0, PASSES, "");
    // Local mode does not require the catalogue, so an empty file passes.
    verify(Path::new(FIXTURES), &["--env-file", "/dev/null"]).printed(
        0,
        "/dev/null satisfies starmap.toml in local mode. Of 7 declared variables, the file sets 0, 2 are supplied when the program starts, 3 take their defaults and 2 stay unset.\n",
        "",
    );
}

#[test]
fn each_finding_prints_at_its_line_after_the_lines_of_the_names_left_out() {
    verify(
        Path::new(FIXTURES),
        &["--env-file", ".env.broken", "--mode", "production"],
    )
    .printed(
        1,
        ".env.broken does not satisfy starmap.toml in production mode.\n",
        "\
Line 4 of .env.broken holds a name that is not in starmap.toml. verify does not print it, because it can be part of a withheld value that the file sets.
error: .env.broken gives SHELF_CATALOGUE_URL no value, and starmap.toml requires it in production mode
  help:  set SHELF_CATALOGUE_URL in .env.broken
  code:  starmap::variable::missing
error: .env.broken:2 sets SHELF_PAGE_SIZE, and the value is not a whole number
  help:  run `starmap explain SHELF_PAGE_SIZE`
  code:  starmap::variable::invalid
error: .env.broken:3 sets SHELF_MIRROR_TOKEN, which starmap.toml declares as a secret
  help:  remove SHELF_MIRROR_TOKEN from .env.broken
  code:  starmap::dotenv::secret
",
    );
}

#[test]
fn the_json_holds_the_names_the_places_and_no_value() {
    let ran = verify(
        Path::new(FIXTURES),
        &[
            "--env-file",
            ".env.broken",
            "--mode",
            "production",
            "--json",
        ],
    );
    assert_eq!(ran.code, 1);
    assert_eq!(ran.stderr, "");
    let mut document: Value = serde_json::from_str(&ran.stdout).unwrap();
    let digest = document["data"]["digest"].take();
    let digest = digest.as_str().unwrap().strip_prefix("sha256:").unwrap();
    assert!(digest.len() == 64 && digest.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(
        document,
        json!({
            "schema": "starmap/verify/v1",
            "data": {
                "file": ".env.broken",
                "spec": "starmap.toml",
                "digest": null,
                "mode": "production",
                "variables": 7,
                "undeclared": [],
                "unnamed": [4],
            },
            "failures": [
                {
                    "code": "starmap::variable::missing",
                    "message": ".env.broken gives SHELF_CATALOGUE_URL no value, and starmap.toml requires it in production mode",
                    "fields": {"key": "SHELF_CATALOGUE_URL", "at": ".env.broken"},
                    "recovery": {"kind": "hint", "text": "set SHELF_CATALOGUE_URL in .env.broken"},
                },
                {
                    "code": "starmap::variable::invalid",
                    "message": ".env.broken:2 sets SHELF_PAGE_SIZE, and the value is not a whole number",
                    "fields": {"key": "SHELF_PAGE_SIZE", "at": ".env.broken:2"},
                    "recovery": {"kind": "run", "call": "starmap explain SHELF_PAGE_SIZE"},
                },
                {
                    "code": "starmap::dotenv::secret",
                    "message": ".env.broken:3 sets SHELF_MIRROR_TOKEN, which starmap.toml declares as a secret",
                    "fields": {"key": "SHELF_MIRROR_TOKEN", "at": ".env.broken:3"},
                    "recovery": {"kind": "hint", "text": "remove SHELF_MIRROR_TOKEN from .env.broken"},
                },
            ],
        })
    );

    let passing = verify(
        Path::new(FIXTURES),
        &["--env-file", ".env.staging", "--json"],
    );
    assert_eq!(passing.code, 0);
    assert_eq!(passing.codes(), [""; 0]);
    assert_eq!(passing.outside(), (json!([]), json!([])));
}

#[test]
fn undeclared_names_alone_print_in_one_sentence_and_pass() {
    let args = ["--env-file", ".env.staging", "--mode", "production"];
    let one = checkout(SPEC, &format!("{PRODUCTION}SHELF_COLOUR=teal\n"));
    verify(one.path(), &args).printed(
        0,
        PASSES,
        ".env.staging sets SHELF_COLOUR, which starmap.toml does not declare.\n",
    );
    let two = checkout(
        SPEC,
        &format!("{PRODUCTION}SHELF_COLOUR=teal\nSHELF_FONT=serif\n"),
    );
    verify(two.path(), &args).printed(
        0,
        PASSES,
        ".env.staging sets SHELF_COLOUR, SHELF_FONT, which starmap.toml does not declare.\n",
    );
}

#[test]
fn the_second_half_of_a_wrapped_value_that_reads_as_a_name_prints_as_run_prints_it() {
    let dir = checkout(
        SPEC,
        &format!("{PRODUCTION}SHELF_TITLE=madeupfirsthalf\nmadeupsecondhalf==\n"),
    );
    let ran = verify(dir.path(), &["--env-file", ".env.staging"]);
    assert_eq!(ran.code, 0);
    assert_eq!(
        ran.stderr,
        ".env.staging sets madeupsecondhalf, which starmap.toml does not declare.\n"
    );
    assert!(!ran.stdout.contains("madeup"));
}

/// What `verify` prints on standard output for an env file that fails in
/// production mode.
const FAILS: &str = ".env.staging does not satisfy starmap.toml in production mode.\n";

/// The finding of a secret on line 4 of the env file.
const SECRET_ON_LINE_4: &str = "\
error: .env.staging:4 sets SHELF_MIRROR_TOKEN, which starmap.toml declares as a secret
  help:  remove SHELF_MIRROR_TOKEN from .env.staging
  code:  starmap::dotenv::secret
";

#[test]
fn the_second_half_of_a_wrapped_secret_has_its_line_number_and_no_name() {
    let args = ["--env-file", ".env.staging", "--mode", "production"];
    let dir = checkout(
        SPEC,
        &format!("{PRODUCTION}SHELF_MIRROR_TOKEN=madeupfirsthalf\nmadeupsecondhalf==\n"),
    );
    verify(dir.path(), &args).printed(
        1,
        FAILS,
        &format!(
            "Line 5 of .env.staging holds a name that is not in starmap.toml. verify does not print it, because it can be part of a withheld value that the file sets.\n{SECRET_ON_LINE_4}"
        ),
    );
    // The secret alone leaves no name out, so no line number prints.
    let dir = checkout(
        SPEC,
        &format!("{PRODUCTION}SHELF_MIRROR_TOKEN=madeupfirsthalf\n"),
    );
    verify(dir.path(), &args).printed(1, FAILS, SECRET_ON_LINE_4);
}

#[test]
fn the_lines_of_a_longer_secret_and_of_an_unknown_variable_share_one_sentence() {
    let args = ["--env-file", ".env.staging", "--mode", "production"];
    let rest = "madeuptwo=x\nmadeupthree=y\nmadeupfour==\nSHELF_COLOUR=teal\n";
    let dir = checkout(
        SPEC,
        &format!("{PRODUCTION}SHELF_MIRROR_TOKEN=madeupone\n{rest}"),
    );
    verify(dir.path(), &args).printed(
        1,
        FAILS,
        &format!(
            "Lines 5, 6, 7 and 8 of .env.staging hold names that are not in starmap.toml. verify does not print them, because they can be part of a withheld value that the file sets.\n{SECRET_ON_LINE_4}"
        ),
    );
    // Without a line that sets the secret, the same lines have their names.
    let dir = checkout(SPEC, &format!("{PRODUCTION}{rest}"));
    verify(dir.path(), &args).printed(
        0,
        PASSES,
        ".env.staging sets madeuptwo, madeupthree, madeupfour, SHELF_COLOUR, which starmap.toml does not declare.\n",
    );
}

#[test]
fn a_missing_file_is_an_error_and_prints_no_answer() {
    let dir = checkout(SPEC, PRODUCTION);
    verify(dir.path(), &["--env-file", ".env.stagin"]).printed(
        1,
        "",
        "\
error: .env.stagin cannot be read
  cause: No such file or directory (os error 2)
  help:  give --env-file a readable text file of at most 256 KiB
  code:  starmap::dotenv::unreadable
",
    );
    let ran = verify(dir.path(), &["--env-file", ".env.stagin", "--json"]);
    let document: Value = serde_json::from_str(&ran.stdout).unwrap();
    assert_eq!(
        document,
        json!({
            "schema": "starmap/failure/v1",
            "code": "starmap::dotenv::unreadable",
            "message": ".env.stagin cannot be read",
            "cause": "No such file or directory (os error 2)",
            "fields": {"at": ".env.stagin"},
            "recovery": {"kind": "hint", "text": "give --env-file a readable text file of at most 256 KiB"},
        })
    );
    assert_eq!(verify(dir.path(), &["--env-file", ".env.staging"]).code, 0);
}

#[test]
fn a_file_over_the_limit_is_refused_and_one_at_the_limit_is_read() {
    let limit = 256 * 1024;
    let mut text = PRODUCTION.to_owned();
    text.push('#');
    text.push_str(&"x".repeat(limit - text.len()));
    let at = checkout(SPEC, &text);
    verify(at.path(), &["--env-file", ".env.staging"]).printed(0, PASSES, "");
    text.push('x');
    let over = checkout(SPEC, &text);
    let ran = verify(over.path(), &["--env-file", ".env.staging"]);
    assert_eq!(ran.code, 1);
    assert!(ran.stderr.contains("cause: the file is over 256 KiB"));
}

#[test]
fn a_line_outside_the_format_is_an_error_at_its_number_and_prints_no_answer() {
    let dir = checkout(SPEC, &format!("# one\n# two\n{PRODUCTION}made up words\n"));
    verify(dir.path(), &["--env-file", ".env.staging"]).printed(
        1,
        "",
        "\
error: .env.staging:6 is not a line of the .env format
  help:  write the line as NAME=value on one line, and put a value that holds spaces, # or quotes in single quotes, without escapes
  code:  starmap::dotenv::syntax
",
    );
}

#[test]
fn an_env_file_passed_as_the_spec_fails_as_check_fails() {
    let dir = checkout(
        SPEC,
        "SHELF_MIRROR_TOKEN=made-up-token-1234\nSHELF_PAGE_SIZE=20\n",
    );
    verify(
        dir.path(),
        &["--env-file", ".env.staging", "--spec", ".env.staging"],
    )
    .printed(
        1,
        "",
        "\
error: .env.staging: the file is not valid toml: string values must be quoted, expected literal string
  at:    .env.staging:1:20: here
     1 | SHELF_MIRROR_TOKEN=made-up-token-1234
       |                    ^^^^^^^^^^^^^^^^^^
     2 | SHELF_PAGE_SIZE=20
  help:  fix the line the failure points at
  code:  starmap::spec::syntax
",
    );
}

#[test]
fn a_file_that_decides_another_mode_than_the_named_one_fails() {
    let dir = checkout(
        SPEC,
        "SHELF_ENV=dev\nSHELF_CATALOGUE_URL=https://catalogue.example/\n",
    );
    verify(
        dir.path(),
        &["--env-file", ".env.staging", "--mode", "production"],
    )
    .printed(
        1,
        ".env.staging does not satisfy starmap.toml in production mode.\n",
        "\
error: .env.staging decides local mode, and --mode names production
  help:  set SHELF_ENV in .env.staging to a value that selects production mode
  help:  run `starmap verify --env-file .env.staging --mode local`
  code:  starmap::dotenv::mode_differs
",
    );
    let local = verify(
        dir.path(),
        &["--env-file", ".env.staging", "--mode", "local"],
    );
    assert_eq!((local.code, local.stderr.as_str()), (0, ""));
}

#[test]
fn production_mode_fails_for_a_spec_without_a_mode_table_and_local_mode_passes() {
    let dir = checkout(GROUPS, "");
    verify(
        dir.path(),
        &["--env-file", ".env.staging", "--mode", "production"],
    )
    .printed(
        1,
        ".env.staging does not satisfy starmap.toml in production mode.\n",
        "\
error: starmap.toml has no [mode] table, so it always decides local mode, and --mode names production
  help:  run `starmap verify --env-file .env.staging --mode local`
  code:  starmap::dotenv::mode_differs
",
    );
    let local = verify(
        dir.path(),
        &["--env-file", ".env.staging", "--mode", "local"],
    );
    assert_eq!((local.code, local.stderr.as_str()), (0, ""));
}

#[test]
fn a_mode_variable_that_the_shell_supplies_lets_the_caller_name_the_mode() {
    let inherited = SPEC.replacen(
        "unset = { default = \"dev\" }\nshow = \"shown\"\nsource = \"setting\"",
        "unset = \"required\"\nshow = \"shown\"\nsource = \"inherited\"",
        1,
    );
    let url = "SHELF_CATALOGUE_URL=https://catalogue.example/\n";
    let args = ["--env-file", ".env.staging", "--mode", "production"];
    let left_out = checkout(&inherited, url);
    assert_eq!(verify(left_out.path(), &args).code, 0);
    let stated = checkout(&inherited, &format!("SHELF_ENV=dev\n{url}"));
    let ran = verify(stated.path(), &args);
    assert_eq!(ran.code, 1);
    assert!(ran.stderr.contains("starmap::dotenv::mode_differs"));
}

#[test]
fn an_unbound_secret_a_partly_set_group_and_refused_members_print_with_the_file_named() {
    let dir = tempfile::tempdir().unwrap();
    // A TOML table that a header opens ends at the next header, so the two
    // specs join into one.
    fs::write(
        dir.path().join("starmap.toml"),
        format!("{UNBOUND}\n{GROUPS}"),
    )
    .unwrap();
    fs::write(
        dir.path().join(".env.broken"),
        "SHELF_SMTP_USER=shelf\nSHELF_DB_URL_EU=nowhere\nSHELF_TOKEN_INITECH=made-up\n",
    )
    .unwrap();
    verify(dir.path(), &["--env-file", ".env.broken"]).printed(
        1,
        ".env.broken does not satisfy starmap.toml in local mode.\n",
        "\
error: SHELF_UPSTREAM_TOKEN is a required secret with no bind, so no env file can supply it
  help:  give SHELF_UPSTREAM_TOKEN a bind in starmap.toml, such as { one-password = \"op://vault/item/field\" }
  code:  starmap::secret::unbound
error: .env.broken leaves SHELF_SMTP_HOST unset, and the group smtp needs it because SHELF_SMTP_USER is set
  help:  set SHELF_SMTP_HOST in .env.broken
  help:  remove SHELF_SMTP_USER from .env.broken
  code:  starmap::group::incomplete
error: SHELF_DB_URL_EU: the value is not a url
  help:  correct SHELF_DB_URL_EU in .env.broken
  code:  starmap::variable::invalid
error: SHELF_TOKEN_INITECH is set, and the family SHELF_TOKEN lists only the keys ACME and GLOBEX
  help:  remove SHELF_TOKEN_INITECH from .env.broken
  help:  add INITECH to keys in [families.SHELF_TOKEN] in starmap.toml
  code:  starmap::family::unlisted_key
",
    );
}

#[test]
fn a_whole_group_and_listed_members_pass() {
    assert_eq!(
        codes(
            GROUPS,
            "SHELF_SMTP_HOST=mail.example\nSHELF_SMTP_USER=shelf\nSHELF_DB_URL_EU=https://eu.example/\nSHELF_TOKEN_ACME=made-up\n"
        ),
        [""; 0]
    );
}

#[test]
fn a_required_secret_passes_with_a_bind_and_an_optional_one_passes_without() {
    assert_eq!(codes(UNBOUND, ""), ["starmap::secret::unbound"]);
    let bound = UNBOUND.replace("source = \"secret\"", BOUND);
    assert_eq!(codes(&bound, ""), [""; 0]);
    let optional = UNBOUND.replace("\"required\"", "\"optional\"");
    assert_eq!(codes(&optional, ""), [""; 0]);
}

#[test]
fn an_unbound_secret_in_the_file_has_both_findings() {
    assert_eq!(
        codes(UNBOUND, "SHELF_UPSTREAM_TOKEN=made-up\n"),
        ["starmap::dotenv::secret", "starmap::secret::unbound"]
    );
}

#[test]
fn a_generated_variable_is_supplied_and_is_a_finding_in_the_file() {
    let spec = variable(
        "SHELF_SESSION_KEY",
        "\"required\"",
        "withheld",
        "source = \"generated\"",
    );
    assert_eq!(codes(&spec, ""), [""; 0]);
    assert_eq!(
        codes(&spec, "SHELF_SESSION_KEY=made-up\n"),
        ["starmap::dotenv::secret"]
    );
}

#[test]
fn a_path_bound_a_provided_and_a_required_inherited_variable_count_as_supplied() {
    let required = |rest| variable("SHELF_STATE", "\"required\"", "shown", rest);
    for rest in [
        "source = \"inherited\"",
        "source = \"provided\"\nbind = { provided = \"multiverse/url\", app = \"shelf\" }",
    ] {
        assert_eq!(codes(&required(rest), ""), [""; 0], "{rest}");
    }
    let path = required("source = \"setting\"\nbind = { path = \"{workspace}/state\" }")
        .replace("type = \"string\"", "type = \"path\"");
    assert_eq!(codes(&path, ""), [""; 0]);
    assert_eq!(
        codes(&required("source = \"setting\""), ""),
        ["starmap::variable::missing"]
    );
    // An empty value counts as unset, so the file leaves the setting out.
    assert_eq!(
        codes(&required("source = \"setting\""), "SHELF_STATE=\n"),
        ["starmap::variable::missing"]
    );
}

/// Returns a spec with the group `smtp` of the optional setting
/// `SHELF_SMTP_HOST` and the optional secret `SHELF_SMTP_PASSWORD`, whose
/// source is `password`.
fn smtp(password: &str) -> String {
    let host = variable(
        "SHELF_SMTP_HOST",
        "\"optional\"",
        "shown",
        "source = \"setting\"",
    );
    let password = variable("SHELF_SMTP_PASSWORD", "\"optional\"", "withheld", password);
    format!(
        "[groups.smtp]\nvariables = [\"SHELF_SMTP_HOST\", \"SHELF_SMTP_PASSWORD\"]\n\n{host}{password}"
    )
}

#[test]
fn a_bound_secret_completes_its_group_and_needs_the_rest_of_it() {
    let bound = smtp(BOUND);
    assert_eq!(codes(&bound, "SHELF_SMTP_HOST=mail.example\n"), [""; 0]);

    let dir = checkout(&bound, "");
    let ran = verify(dir.path(), &["--env-file", ".env.staging"]);
    assert_eq!(ran.code, 1);
    // The file does not set the secret, so no help line removes it.
    assert_eq!(
        ran.stderr,
        "\
error: .env.staging leaves SHELF_SMTP_HOST unset, and the group smtp needs it because SHELF_SMTP_PASSWORD is set
  help:  set SHELF_SMTP_HOST in .env.staging
  code:  starmap::group::incomplete
"
    );
}

#[test]
fn an_unbound_secret_that_a_group_needs_is_told_to_take_a_bind() {
    let unbound = smtp("source = \"secret\"");
    assert_eq!(codes(&unbound, ""), [""; 0]);

    let dir = checkout(&unbound, "SHELF_SMTP_HOST=mail.example\n");
    let ran = verify(dir.path(), &["--env-file", ".env.staging"]);
    assert_eq!(ran.code, 1);
    assert_eq!(
        ran.stderr,
        "\
error: .env.staging leaves SHELF_SMTP_PASSWORD unset, and the group smtp needs it because SHELF_SMTP_HOST is set
  help:  give SHELF_SMTP_PASSWORD a bind in starmap.toml, such as { one-password = \"op://vault/item/field\" }
  help:  remove SHELF_SMTP_HOST from .env.staging
  code:  starmap::group::incomplete
"
    );
}

#[test]
fn a_repeated_variable_is_judged_by_its_last_value_that_is_not_empty() {
    let env = |sizes: &str| format!("SHELF_ENV=dev\n{sizes}");
    let dir = checkout(
        SPEC,
        &env("SHELF_PAGE_SIZE=5\nSHELF_PAGE_SIZE=lots\nSHELF_PAGE_SIZE=\n"),
    );
    let ran = verify(dir.path(), &["--env-file", ".env.staging"]);
    assert!(
        ran.stderr.starts_with("error: .env.staging:3 sets"),
        "{}",
        ran.stderr
    );
    assert_eq!(
        codes(SPEC, &env("SHELF_PAGE_SIZE=lots\nSHELF_PAGE_SIZE=5\n")),
        [""; 0]
    );
}

#[test]
fn the_spec_that_is_named_appears_in_the_text_and_in_each_command() {
    let dir = checkout("", "");
    fs::write(dir.path().join("shelf.toml"), SPEC).unwrap();
    fs::write(dir.path().join("starmap.toml"), "spec = \"shelf.toml\"\n").unwrap();
    let args = |spec| {
        [
            "--env-file",
            ".env.staging",
            "--mode",
            "production",
            "--spec",
            spec,
        ]
    };
    let named = verify(dir.path(), &args("shelf.toml"));
    assert!(
        named
            .stdout
            .starts_with(".env.staging does not satisfy shelf.toml in")
    );
    assert!(
        named.stderr.contains(
            "run `starmap verify --spec shelf.toml --env-file .env.staging --mode local`"
        )
    );
    // A pointer's declaration file is the one to edit, and the pointer is
    // the file that the command names.
    let pointed = verify(dir.path(), &args("starmap.toml"));
    assert_eq!(pointed.stdout, named.stdout);
    assert!(
        pointed
            .stderr
            .contains("run `starmap verify --env-file .env.staging --mode local`")
    );
}

#[test]
fn a_variable_of_the_shell_never_changes_the_result() {
    let shells: [&[(&str, &str)]; 2] = [
        &[],
        &[
            ("SHELF_ENV", "dev"),
            ("SHELF_CATALOGUE_URL", "https://shell.example/"),
            ("SHELF_PAGE_SIZE", "words"),
            ("SHELF_MIRROR_TOKEN", "made-up"),
            ("SHELF_FONT", "serif"),
        ],
    ];
    for (file, code) in [(".env.staging", 0), (".env.broken", 1), (".env.missing", 1)] {
        let [cleared, set] = shells.map(|env| {
            let ran = verify_with(Path::new(FIXTURES), &["--env-file", file], env);
            (ran.code, ran.stdout, ran.stderr)
        });
        assert_eq!(cleared.0, code, "{file}");
        assert_eq!(cleared, set, "{file}");
    }
}

/// The spec of the marker tests: a variable of each kind whose value
/// `verify` reads.
fn kinds() -> String {
    let withheld = variable(
        "SHELF_SIGNATURE",
        "\"optional\"",
        "withheld",
        "source = \"setting\"",
    )
    .replace(
        "type = \"string\"",
        "type = { string = { pattern = \"[0-9]+\" } }",
    );
    format!("{SPEC}\n{withheld}{GROUPS}")
}

#[test]
fn no_outcome_prints_or_logs_a_value_of_the_file() {
    // Each value is a marker that holds `zq` and a number, and no name,
    // spec or message holds `zq`.
    let outcomes: &[(&str, &[&str])] = &[
        // A shown value that passes, and an undeclared one.
        ("SHELF_TITLE=zq1\nSHELF_COLOUR=zq2\n", &[]),
        // A withheld value that passes in a family.
        ("SHELF_TOKEN_ACME=zq3\n", &[]),
        ("SHELF_PAGE_SIZE=zq4\n", &["starmap::variable::invalid"]),
        ("SHELF_SIGNATURE=zq5\n", &["starmap::variable::invalid"]),
        ("SHELF_MIRROR_TOKEN=zq6\n", &["starmap::dotenv::secret"]),
        // A mode value that does not fit, with the mode left to the file.
        ("SHELF_ENV=zq7\n", &["starmap::variable::invalid"]),
        ("SHELF_DB_URL_EU=zq8\n", &["starmap::variable::invalid"]),
        (
            "SHELF_TOKEN_INITECH=zq9\n",
            &["starmap::family::unlisted_key"],
        ),
        ("SHELF_SMTP_USER=zq10\n", &["starmap::group::incomplete"]),
    ];
    let spec = kinds();
    for (env, expected) in outcomes {
        assert_eq!(codes(&spec, env), *expected, "{env}");
        silent(&spec, env);
    }
    let all: String = outcomes.iter().map(|(env, _)| *env).collect();
    silent(&spec, &all);
    // A value with a wrong quote, and one that is not NAME=value.
    for line in [
        "SHELF_TITLE='zq11\n",
        "SHELF_TITLE=\"zq12\\n\"\n",
        "SHELF_TITLE=zq13'\n",
        "SHELF_TITLE='zq14' zq15\n",
        "SHELF TITLE=zq16\n",
    ] {
        silent(&spec, &format!("{all}{line}"));
    }
}

/// Checks that no run of `verify` on `env` prints or logs a marker, in text
/// and in JSON, without a mode and in each mode.
#[track_caller]
fn silent(spec: &str, env: &str) {
    let dir = checkout(spec, env);
    for mode in [
        &[][..],
        &["--mode", "local"][..],
        &["--mode", "production"][..],
    ] {
        for format in [&[][..], &["--json"][..], &["--json", "--full"][..]] {
            let mut args = vec!["--env-file", ".env.staging"];
            args.extend_from_slice(mode);
            args.extend_from_slice(format);
            let ran = verify(dir.path(), &args);
            assert!(ran.code < 2, "{args:?}: {}", ran.stderr);
            for (place, text) in [
                ("standard output", &ran.stdout),
                ("standard error", &ran.stderr),
                ("the usage log", &ran.log),
            ] {
                assert!(
                    !text.to_lowercase().contains("zq"),
                    "{args:?} of {env} on {place}: {text}"
                );
            }
        }
    }
}

/// The spec of the tests of a wrapped secret: [`kinds`], a generated
/// variable and a listed family whose members are whole numbers.
fn secrets() -> String {
    let generated = variable(
        "SHELF_SESSION_KEY",
        "\"optional\"",
        "withheld",
        "source = \"generated\"",
    );
    let limits = "[families.SHELF_LIMIT]\npurpose = \"The most loans of one branch.\"\ntype = { integer = { min = 1, max = 9 } }\nunset = \"optional\"\nshow = \"shown\"\nsource = \"setting\"\nkeys = [\"NORTH\"]\n";
    format!("{}\n{generated}{limits}", kinds())
}

/// Runs `verify --json` on `env` against `spec`.
fn document(spec: &str, env: &str) -> Ran {
    let dir = checkout(spec, env);
    verify(dir.path(), &["--env-file", ".env.staging", "--json"])
}

/// An env file that sets a secret, what `verify` gives for it, and what it
/// gives for the same file with a comment in place of the secret's lines.
struct Wrapped {
    /// The first line of the secret, which starts with its name.
    secret: &'static str,
    /// The lines before and after it.
    around: (&'static str, &'static str),
    /// The line numbers that stand for the names left out.
    unnamed: &'static [usize],
    /// The codes of the findings besides the secret's own.
    codes: &'static [&'static str],
    /// The undeclared names of the twin.
    undeclared: &'static [&'static str],
    /// The names in the messages of the twin's findings.
    found: &'static [&'static str],
}

#[test]
fn no_part_of_a_declared_secret_prints_and_the_twin_without_the_secret_has_its_names() {
    const INVALID: &str = "starmap::variable::invalid";
    let cases = [
        // A whole value, in each form that the format has.
        Wrapped {
            secret: "SHELF_MIRROR_TOKEN=zq1",
            around: ("", ""),
            unnamed: &[],
            codes: &[],
            undeclared: &[],
            found: &[],
        },
        Wrapped {
            secret: "export SHELF_MIRROR_TOKEN='zq1 # zq2=zq3'",
            around: ("", "zq4=zq5\n"),
            unnamed: &[2],
            codes: &[],
            undeclared: &["zq4"],
            found: &[],
        },
        Wrapped {
            secret: "SHELF_MIRROR_TOKEN=\"zq1\" # zq2",
            around: ("", "export zq3='zq4'\n"),
            unnamed: &[2],
            codes: &[],
            undeclared: &["zq3"],
            found: &[],
        },
        // Four lines, with a marker in each name and each value.
        Wrapped {
            secret: "SHELF_MIRROR_TOKEN=zq1",
            around: ("", "zq2=zq3\nzq4=zq5\nzq6==\n"),
            unnamed: &[2, 3, 4],
            codes: &[],
            undeclared: &["zq2", "zq4", "zq6"],
            found: &[],
        },
        // A generated variable, and an empty first line.
        Wrapped {
            secret: "SHELF_SESSION_KEY=zq1",
            around: ("", "zq2==\n"),
            unnamed: &[2],
            codes: &[],
            undeclared: &["zq2"],
            found: &[],
        },
        Wrapped {
            secret: "SHELF_MIRROR_TOKEN=",
            around: ("", "zq1==\n"),
            unnamed: &[2],
            codes: &[],
            undeclared: &["zq1"],
            found: &[],
        },
        // Names above and below the secret, with blank lines and comments
        // between them. A copy of the secret can be above it.
        Wrapped {
            secret: "SHELF_MIRROR_TOKEN=zq1",
            around: ("# SHELF_MIRROR_TOKEN=zq1\nzq2==\n\n", "\n# zq3\nzq2==\n"),
            unnamed: &[2, 7],
            codes: &[],
            undeclared: &["zq2", "zq2"],
            found: &[],
        },
        // A later line repeats the value as a name, or as the value of a
        // variable that passes, that is refused or that decides the mode.
        Wrapped {
            secret: "SHELF_MIRROR_TOKEN=zq1",
            around: ("", "zq1=zq1\nSHELF_TITLE=zq1\n"),
            unnamed: &[2],
            codes: &[],
            undeclared: &["zq1"],
            found: &[],
        },
        Wrapped {
            secret: "SHELF_MIRROR_TOKEN=zq1",
            around: ("", "SHELF_PAGE_SIZE=zq1\nSHELF_ENV=zq1\n"),
            unnamed: &[],
            codes: &[INVALID, INVALID],
            undeclared: &[],
            found: &["SHELF_ENV", "SHELF_PAGE_SIZE"],
        },
        // A later line reads as a member of an open family, which is
        // refused once for each name and can be on two lines.
        Wrapped {
            secret: "SHELF_MIRROR_TOKEN=zq1",
            around: ("SHELF_DB_URL_ZQ2=zq3\n", "zq4=\nSHELF_DB_URL_ZQ2=zq5\n"),
            unnamed: &[1, 3, 4],
            codes: &[],
            undeclared: &["zq4"],
            found: &["SHELF_DB_URL_ZQ2"],
        },
        // A later line reads as a member of a listed family with a key that
        // the spec does not list.
        Wrapped {
            secret: "SHELF_MIRROR_TOKEN=zq1",
            around: ("", "SHELF_TOKEN_ZQ2=zq3\n"),
            unnamed: &[2],
            codes: &[],
            undeclared: &[],
            found: &["SHELF_TOKEN_ZQ2"],
        },
        // The spec lists the key NORTH, so the member keeps its finding.
        Wrapped {
            secret: "SHELF_MIRROR_TOKEN=zq1",
            around: ("", "SHELF_LIMIT_NORTH=zq2\nSHELF_LIMIT_ZQ3=4\n"),
            unnamed: &[3],
            codes: &[INVALID],
            undeclared: &[],
            found: &["SHELF_LIMIT_NORTH", "SHELF_LIMIT_ZQ3"],
        },
    ];
    let spec = secrets();
    assert_eq!(codes(&spec, ""), [""; 0]);
    let env = |case: &Wrapped| {
        let (above, below) = case.around;
        format!("{above}{}\n{below}", case.secret)
    };
    for case in &cases {
        silent(&spec, &env(case));
    }
    for case in &cases {
        let env = env(case);
        let ran = document(&spec, &env);
        assert_eq!(ran.code, 1, "{env}");
        assert_eq!(ran.outside(), (json!([]), json!(case.unnamed)), "{env}");
        let mut codes = ran.codes();
        let secret = codes
            .iter()
            .position(|code| code == "starmap::dotenv::secret");
        codes.remove(secret.unwrap());
        assert_eq!(codes, case.codes, "{env}");

        let (above, below) = case.around;
        let twin = format!("{above}# no secret\n{below}");
        let ran = document(&spec, &twin);
        assert_eq!(ran.code, i32::from(!case.found.is_empty()), "{twin}");
        assert_eq!(ran.outside(), (json!(case.undeclared), json!([])), "{twin}");
        let messages = ran.messages();
        assert_eq!(messages.len(), case.found.len(), "{twin}: {messages:?}");
        for (message, name) in messages.iter().zip(case.found) {
            assert!(message.contains(name), "{twin}: {message}");
        }
    }
}

#[test]
fn a_secret_that_a_malformed_line_cuts_has_only_the_number_of_that_line() {
    // Each secret is cut on the line that the number names, and its twin
    // holds the same markers in lines of the format.
    let cases = [
        ("SHELF_MIRROR_TOKEN=zq1\nzq2\n", 5, "zq2=\n"),
        ("SHELF_MIRROR_TOKEN=zq1\nzq2/zq3==\n", 5, "zq2=zq3\n"),
        ("SHELF_MIRROR_TOKEN=zq1\nzq2=zq3'\n", 5, "zq2='zq3'\n"),
        ("SHELF_MIRROR_TOKEN=zq1\nzq2=zq3\nzq4 zq5=\n", 6, "zq2=\n"),
        ("SHELF_MIRROR_TOKEN='zq1\nzq2=zq3'\n", 4, "zq2=zq3\n"),
        ("SHELF_MIRROR_TOKEN=\"zq1\nzq2\"\n", 4, "zq2=\n"),
        ("SHELF_MIRROR_TOKEN=\"zq1\\nzq2\"\n", 4, "zq2=\n"),
        ("SHELF_MIRROR_TOKEN='zq1' zq2\n", 4, "zq2=\n"),
    ];
    let spec = secrets();
    for (secret, line, rest) in cases {
        let env = format!("{PRODUCTION}{secret}");
        silent(&spec, &env);
        let dir = checkout(&spec, &env);
        verify(dir.path(), &["--env-file", ".env.staging"]).printed(
            1,
            "",
            &format!(
                "\
error: .env.staging:{line} is not a line of the .env format
  help:  write the line as NAME=value on one line, and put a value that holds spaces, # or quotes in single quotes, without escapes
  code:  starmap::dotenv::syntax
"
            ),
        );
        let ran = document(&spec, &format!("{PRODUCTION}{rest}"));
        assert_eq!(ran.code, 0, "{rest}");
        assert_eq!(ran.outside(), (json!(["zq2"]), json!([])), "{rest}");
    }
}

#[test]
fn a_file_that_cannot_be_read_names_its_path_and_the_cause_and_no_part_of_a_secret() {
    let secret = "SHELF_MIRROR_TOKEN=zq1\nzq2==\n";
    let dir = checkout(SPEC, secret);
    let file = dir.path().join(".env.staging");
    let args = ["--env-file", ".env.staging"];
    let over = format!("{secret}{}", "zq3=\n".repeat(256 * 1024 / 5));
    let bytes = [secret.as_bytes(), b"zq3=\xff\n"].concat();
    for (text, cause) in [
        (over.into_bytes(), "the file is over 256 KiB"),
        (bytes, "the file is not UTF-8 text"),
    ] {
        fs::write(&file, text).unwrap();
        let ran = verify(dir.path(), &args);
        ran.printed(
            1,
            "",
            &format!(
                "\
error: .env.staging cannot be read
  cause: {cause}
  help:  give --env-file a readable text file of at most 256 KiB
  code:  starmap::dotenv::unreadable
"
            ),
        );
        let json = verify(dir.path(), &["--env-file", ".env.staging", "--json"]);
        assert!(!json.stdout.contains("zq"), "{}", json.stdout);
        assert!(!json.log.contains("zq"), "{}", json.log);
    }
    fs::write(&file, secret).unwrap();
    let ran = verify(dir.path(), &args);
    assert!(
        ran.stderr.contains("Line 2 of .env.staging")
            && ran
                .stderr
                .contains(".env.staging:1 sets SHELF_MIRROR_TOKEN"),
        "{}",
        ran.stderr
    );
}

#[test]
fn the_usage_log_names_the_command_its_flags_and_the_first_code_and_no_file_or_variable() {
    let ran = verify(
        Path::new(FIXTURES),
        &["--env-file", ".env.broken", "--mode", "production"],
    );
    let line: Value = serde_json::from_str(ran.log.trim_end()).unwrap();
    assert_eq!(line["command"], "verify");
    assert_eq!(line["flags"], json!(["--env-file", "--mode"]));
    assert_eq!(line["exit"], 1);
    assert_eq!(line["code"], "starmap::variable::missing");
    for text in [".env", "SHELF", "made-up", "lots", "teal"] {
        assert!(!ran.log.contains(text), "{text}: {}", ran.log);
    }
}

/// The spec of the tests of a withheld variable: [`SPEC`], the withheld
/// setting `SHELF_SIGNING_SALT` and the groups of [`GROUPS`], whose family
/// `SHELF_TOKEN` is withheld and lists the keys ACME and GLOBEX.
fn withheld() -> String {
    let salt = variable(
        "SHELF_SIGNING_SALT",
        "\"optional\"",
        "withheld",
        "source = \"setting\"",
    );
    format!("{SPEC}\n{salt}{GROUPS}")
}

/// An env file that sets a withheld variable, and what `verify --json`
/// gives for it and for its twin, which has a comment in place of the
/// withheld line.
struct Withheld {
    /// The line that sets the withheld variable.
    line: &'static str,
    /// The lines before and after it.
    around: (&'static str, &'static str),
    /// The line numbers that stand for the names left out.
    unnamed: &'static [usize],
    /// The undeclared names of the twin.
    undeclared: &'static [&'static str],
    /// The codes of the findings of the file, which name no marker.
    codes: &'static [&'static str],
}

#[test]
fn no_part_of_a_withheld_value_prints_and_the_twin_without_it_has_its_names() {
    let cases = [
        // A setting that wraps onto a second line.
        Withheld {
            line: "SHELF_SIGNING_SALT=zq1",
            around: ("", "zq2==\n"),
            unnamed: &[2],
            undeclared: &["zq2"],
            codes: &[],
        },
        // A member of the family with a listed key, and one without.
        Withheld {
            line: "SHELF_TOKEN_ACME=zq1",
            around: ("", "zq2==\n"),
            unnamed: &[2],
            undeclared: &["zq2"],
            codes: &[],
        },
        Withheld {
            line: "SHELF_TOKEN_INITECH=zq1",
            around: ("", "zq2==\n"),
            unnamed: &[2],
            undeclared: &["zq2"],
            codes: &["starmap::family::unlisted_key"],
        },
        // An empty first line, whose value can be on the next line.
        Withheld {
            line: "SHELF_SIGNING_SALT=",
            around: ("", "zq1==\n"),
            unnamed: &[2],
            undeclared: &["zq1"],
            codes: &[],
        },
        // An undeclared name above the withheld line.
        Withheld {
            line: "SHELF_SIGNING_SALT=zq1",
            around: ("zq2=zq3\n", "zq4==\n"),
            unnamed: &[1, 3],
            undeclared: &["zq2", "zq4"],
            codes: &[],
        },
    ];
    let spec = withheld();
    assert_eq!(codes(&spec, ""), [""; 0]);
    for case in &cases {
        let (above, below) = case.around;
        let env = format!("{above}{}\n{below}", case.line);
        silent(&spec, &env);
        let ran = document(&spec, &env);
        assert_eq!(ran.code, i32::from(!case.codes.is_empty()), "{env}");
        assert_eq!(ran.outside(), (json!([]), json!(case.unnamed)), "{env}");
        assert_eq!(ran.codes(), case.codes, "{env}");

        let twin = format!("{above}# no withheld variable\n{below}");
        let ran = document(&spec, &twin);
        assert_eq!(ran.code, 0, "{twin}");
        assert_eq!(ran.outside(), (json!(case.undeclared), json!([])), "{twin}");
    }
}

#[test]
fn a_misspelt_name_beside_a_withheld_setting_has_its_line_and_beside_a_shown_one_its_name() {
    let args = ["--env-file", ".env.staging", "--mode", "production"];
    let spec = withheld();
    let dir = checkout(
        &spec,
        &format!("{PRODUCTION}SHELF_SIGNING_SALT=madeupsalt\nSHELF_COLOUR=teal\n"),
    );
    let ran = verify(dir.path(), &args);
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert_eq!(
        ran.stderr,
        "Line 5 of .env.staging holds a name that is not in starmap.toml. verify does not print it, because it can be part of a withheld value that the file sets.\n"
    );
    let dir = checkout(
        &spec,
        &format!(
            "{PRODUCTION}SHELF_SIGNING_SALT=madeupfirsthalf\nmadeupsecondhalf==\nSHELF_COLOUR=teal\n"
        ),
    );
    let ran = verify(dir.path(), &args);
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert_eq!(
        ran.stderr,
        "Lines 5 and 6 of .env.staging hold names that are not in starmap.toml. verify does not print them, because they can be part of a withheld value that the file sets.\n"
    );
    let dir = checkout(
        &spec,
        &format!("{PRODUCTION}SHELF_TITLE=Shelf\nSHELF_COLOUR=teal\n"),
    );
    let ran = verify(dir.path(), &args);
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert_eq!(
        ran.stderr,
        ".env.staging sets SHELF_COLOUR, which starmap.toml does not declare.\n"
    );
}

#[test]
fn a_refused_member_beside_a_withheld_setting_keeps_its_name_and_fails() {
    let spec = withheld();
    let dir = checkout(
        &spec,
        &format!(
            "{PRODUCTION}SHELF_SIGNING_SALT=madeupsalt\nSHELF_TOKEN_INITECH=madeuptoken\nSHELF_COLOUR=teal\n"
        ),
    );
    verify(dir.path(), &["--env-file", ".env.staging", "--mode", "production"]).printed(
        1,
        FAILS,
        "\
Line 6 of .env.staging holds a name that is not in starmap.toml. verify does not print it, because it can be part of a withheld value that the file sets.
error: SHELF_TOKEN_INITECH is set, and the family SHELF_TOKEN lists only the keys ACME and GLOBEX
  help:  remove SHELF_TOKEN_INITECH from .env.staging
  help:  add INITECH to keys in [families.SHELF_TOKEN] in starmap.toml
  code:  starmap::family::unlisted_key
",
    );
    let dir = checkout(
        &spec,
        &format!("{PRODUCTION}SHELF_SIGNING_SALT=madeupsalt\nSHELF_TOKEN_ACME=madeuptoken\n"),
    );
    let ran = verify(
        dir.path(),
        &["--env-file", ".env.staging", "--mode", "production"],
    );
    assert_eq!((ran.code, ran.stderr.as_str()), (0, ""));
}
