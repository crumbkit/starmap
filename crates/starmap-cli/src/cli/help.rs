//! The `starmap` command's goal headings, root verbs and leaf metadata.

use crumbkit::commands::COMMANDS_LIST;
use crumbkit::completion::{COMPLETION_CHECK, COMPLETION_INSTALL, COMPLETION_PRINT};
use crumbkit::help::{Effects, Example, Goal, Group, Help, Leaf};
use crumbkit::schemas::{SCHEMAS_LIST, SCHEMAS_SHOW};
use crumbkit_usage::{SELF_FIGURES_LIST, SELF_RUNS_EXPORT, SELF_RUNS_LIST};

use super::StarmapSkills;
use crate::auth::{AUTH_REMOVE, AUTH_SETUP, AUTH_STATUS};
use crate::check::CHECK;
use crate::diff::DIFF;
use crate::explain::EXPLAIN;
use crate::init::INIT;
use crate::verify::VERIFY;

/// The goal headings, root verbs and leaves of the `starmap` command.
pub(super) const HELP: Help = Help::new()
    .groups(&[Group::new(
        &[],
        &[
            Goal::new(
                "Write and check starmap.toml",
                &["init", "check", "verify"],
            ),
            Goal::new("Run a program with its environment", &["run", "auth"]),
            Goal::new("Read the variables", &["explain", "diff"]),
            Goal::new("Explore commands", &["commands", "schemas", "self"]),
            Goal::new("Install starmap's skill", &["skills"]),
            Goal::new("Set up shell completion", &["completion"]),
        ],
    )])
    .root_verbs(
        &["init", "check", "verify", "explain", "diff", "run"],
        "starmap acts on one file, starmap.toml, so its commands need no resource word.",
    )
    .leaves(&[
        Leaf::new(&["init"])
            .examples(&[
                Example::new(
                    &[],
                    "Write starmap.toml with a guess for each variable that src reads",
                ),
                Example::new(&["--dry-run"], "Print the guesses and write nothing"),
                Example::new(
                    &["--clippy"],
                    "Add the Clippy entries for an application that has starmap.toml already",
                ),
            ])
            .effects(Effects::additive())
            .document(INIT),
        Leaf::new(&["check"])
            .examples(&[
                Example::new(&[], "Check starmap.toml in the current directory"),
                Example::new(&["--json"], "Print the result of the check as JSON"),
                Example::new(
                    &["--src", "src/books"],
                    "Scan src/books in place of the default source directories",
                ),
            ])
            .effects(Effects::read_only())
            .document(CHECK),
        Leaf::new(&["verify"])
            .examples(&[
                Example::new(
                    &["--env-file", ".env"],
                    "Check .env in the mode that the file decides",
                ),
                Example::new(
                    &["--env-file", ".env.staging", "--mode", "production"],
                    "Check the env file of an environment that runs in production mode",
                ),
            ])
            .effects(Effects::read_only())
            .document(VERIFY),
        Leaf::new(&["explain"])
            .examples(&[
                Example::new(&[], "Explain every variable and its value in this shell"),
                Example::new(&["SHELF_MIRROR_TOKEN"], "Explain one variable"),
                Example::new(
                    &["SHELF_MIRROR_TOKEN", "--json"],
                    "Print one variable as JSON, where a withheld value has no text",
                ),
            ])
            .effects(Effects::read_only())
            .document(EXPLAIN),
        Leaf::new(&["diff"])
            .examples(&[Example::new(
                &["main"],
                "List each variable that changed since the spec on main",
            )])
            .effects(Effects::read_only())
            .document(DIFF),
        // run may add an item to the Keychain when a person agrees to save
        // a typed secret. It starts any program that the caller names, and
        // that program may do anything, so run is open-world.
        Leaf::new(&["run"])
            .examples(&[
                Example::new(
                    &["--", "cargo", "run"],
                    "Run the app with the environment that starmap.toml declares",
                ),
                Example::new(
                    &["--set", "SHELF_DEBUG=true", "--", "cargo", "run"],
                    "Run the app with one setting changed for this run",
                ),
                Example::new(
                    &["--only-declared", "--", "cargo", "test"],
                    "Run the tests with only the declared and built-in variables, so a read of an undeclared one finds it unset",
                ),
            ])
            .effects(Effects::additive().open_world())
            .passes_on_exit("the program after --"),
        Leaf::new(&["commands", "list"])
            .examples(&[Example::new(&[], "List every command")])
            .effects(Effects::read_only())
            .document(COMMANDS_LIST),
        Leaf::new(&["schemas", "list"])
            .examples(&[Example::new(&[], "List every document that starmap prints")])
            .effects(Effects::read_only())
            .document(SCHEMAS_LIST),
        Leaf::new(&["schemas", "show"])
            .examples(&[Example::new(
                &["starmap/init/v1"],
                "Print the JSON Schema of the document that init prints",
            )])
            .effects(Effects::read_only())
            .document(SCHEMAS_SHOW),
        crumbkit_usage::self_usage_leaf!(&["self", "usage"], "starmap", "STARMAP_USAGE_LOG")
            .examples(&[Example::new(&[], "Report the findings of the last 7 days")]),
        Leaf::new(&["self", "figures", "list"])
            .examples(&[Example::new(
                &[],
                "Print the figures of each command over the last 7 days",
            )])
            .effects(Effects::read_only())
            .document(SELF_FIGURES_LIST),
        Leaf::new(&["self", "runs", "list"])
            .examples(&[Example::new(
                &[],
                "Print each run of the last 7 days, grouped by session",
            )])
            .effects(Effects::read_only())
            .document(SELF_RUNS_LIST),
        Leaf::new(&["self", "runs", "export"])
            .examples(&[Example::new(
                &["--json"],
                "Print every line of the usage log as JSON",
            )])
            .effects(Effects::read_only())
            .stream(SELF_RUNS_EXPORT),
        StarmapSkills::install_leaf(&["skills", "install"]),
        StarmapSkills::check_leaf(&["skills", "check"]),
        StarmapSkills::print_leaf(&["skills", "print"]),
        Leaf::new(&["completion", "install"])
            .examples(&[
                Example::new(
                    &["--shell", "fish"],
                    "Install starmap's completion for fish",
                ),
                Example::new(
                    &["--shell", "zsh", "--force"],
                    "Install it for zsh, replacing a file or a link that install did not write",
                ),
            ])
            .effects(Effects::additive().idempotent())
            .document(COMPLETION_INSTALL),
        Leaf::new(&["completion", "check"])
            .examples(&[Example::new(
                &["--shell", "zsh"],
                "Report zsh's completion file when it is missing or differs",
            )])
            .effects(Effects::read_only())
            .document(COMPLETION_CHECK),
        Leaf::new(&["completion", "print"])
            .examples(&[Example::new(
                &["--shell", "fish"],
                "Print the registration script for fish",
            )])
            .effects(Effects::read_only())
            .document(COMPLETION_PRINT),
        Leaf::new(&["auth", "setup"])
            .examples(&[
                Example::new(
                    &[],
                    "Create a read-only dev-secrets vault and service account and save its 0600 token file",
                ),
                Example::new(
                    &["--dry-run"],
                    "Show where setup would save the 0600 token file without changing anything",
                ),
            ])
            .effects(Effects::additive())
            .document(AUTH_SETUP),
        Leaf::new(&["auth", "status"])
            .examples(&[Example::new(
                &[],
                "Show the token file path, permissions and active 1Password auth source",
            )])
            .effects(Effects::read_only())
            .document(AUTH_STATUS),
        Leaf::new(&["auth", "remove"])
            .examples(&[Example::new(
                &["--yes"],
                "Remove the local 1Password service-account token file",
            )])
            .effects(Effects::destructive().idempotent())
            .document(AUTH_REMOVE),
    ]);
