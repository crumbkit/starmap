//! The `starmap` command's command-line grammar and tool record.

use std::ffi::OsString;
use std::path::PathBuf;

use clap::builder::{NonEmptyStringValueParser, PossibleValuesParser, TypedValueParser as _};
use clap::{Args, Parser, Subcommand};
use crumbkit::commands::{COMMANDS_LIST, CommandsList};
use crumbkit::completion::{
    COMPLETION_CHECK, COMPLETION_INSTALL, COMPLETION_PRINT, CompletionCheck, CompletionInstall,
    CompletionPrint,
};
use crumbkit::help::{Effects, Example, Goal, Group, Help, Leaf};
use crumbkit::schemas::{SCHEMAS_LIST, SCHEMAS_SHOW, SchemasList, SchemasShow};
use crumbkit::tool::{Exit, Failures};
use crumbkit::{Call, DryRun, NoInput, Tool, ViewFlags};
use crumbkit_skills::{Skill, skills_command};
use crumbkit_usage::{
    SELF_FIGURES_LIST, SELF_RUNS_EXPORT, SELF_RUNS_LIST, SelfFigures, SelfRuns, SelfRunsExport,
    SelfUsage,
};
use starmap::{Mode, Name};
use starmap_resolve::WorkspaceName;

use crate::check::CHECK;
use crate::diff::DIFF;
use crate::explain::EXPLAIN;
use crate::init::INIT;
use crate::verify::VERIFY;

/// Write, check, explain and run the environment variables that an
/// application declares in starmap.toml.
#[derive(Debug, Parser)]
#[command(name = "starmap", version)]
pub struct Cli {
    /// The command to run.
    #[command(subcommand)]
    pub(crate) verb: Verb,

    /// The flags that choose how the result prints.
    #[command(flatten)]
    pub(crate) view: ViewFlags,

    /// Ask no question. `run` then refuses a secret that it would ask for,
    /// and `crumbkit::parse` reads the flag.
    #[command(flatten)]
    pub(crate) no_input: NoInput,
}

/// The `starmap` command's goal headings, root verbs, leaves and their
/// examples. `init`, `check`, `verify`, `explain`, `diff` and `run` sit
/// directly under the root, because a person types `starmap check` as one
/// step of their work.
pub const TOOL: Tool = Tool::new().help(HELP).failures(FAILURES);

/// The goal headings, root verbs and leaves of the `starmap` command.
const HELP: Help = Help::new()
    .groups(&[Group::new(
        &[],
        &[
            Goal::new(
                "Write and check starmap.toml",
                &["init", "check", "verify"],
            ),
            Goal::new("Run a program with its environment", &["run"]),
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
    ]);

skills_command!(
    /// The commands for starmap's skill.
    pub StarmapSkills,
    "starmap"
);

/// starmap's agent skill, which `starmap skills install` writes into the
/// agent skills directories.
pub(crate) const SKILL: Skill = Skill::new(
    "starmap",
    env!("CARGO_PKG_VERSION"),
    include_str!("../skill/SKILL.md"),
);

/// The exit codes that `starmap run` passes on from its program.
const FAILURES: Failures = Failures::new().exits(&[Exit::range(
    3,
    255,
    "starmap run passes on the exit code of the program it runs. The program's exit codes 0, 1 and 2 pass on as well, and are then the same numbers as starmap's own success, failure and refused command line.",
)
.commands(&[&["run"]])]);

/// The commands of `starmap`.
#[derive(Debug, Subcommand)]
pub(crate) enum Verb {
    /// Write starmap.toml with a guess for each variable that src reads.
    ///
    /// The scan skips test code: files named tests.rs or ending in
    /// _tests.rs, a file that begins with #![cfg(test)], and the item after
    /// #[cfg(test)]. check scans src the same way.
    ///
    /// init also adds disallowed-methods entries for std::env::var, var_os,
    /// vars and vars_os to the clippy.toml that Clippy reads for the crate
    /// of each .rs file that init reads. The crate's directory is the
    /// nearest one above the file that holds a Cargo.toml, and the file is
    /// the nearest .clippy.toml or clippy.toml in or above it. The search
    /// stops at the directory that holds .git, or without one at the root
    /// of the crate's Cargo workspace, so init never reads a clippy.toml
    /// above that. init writes clippy.toml when there
    /// is none, and keeps a file's other entries and comments. Clippy then
    /// reports a read of the environment outside the struct that derives
    /// starmap::Env, in build scripts and tests as well. When init reads no
    /// .rs file, it writes no clippy.toml.
    Init(InitArgs),
    /// Check that starmap.toml follows every rule of the file, and that it
    /// declares every variable that src reads.
    ///
    /// check counts a literal name passed to var or var_os, a
    /// #[starmap("NAME")] field, and clap's env argument, as in
    /// #[arg(env = "NAME")]; a bare clap env reads the upper-case form of
    /// its field's name. It does not count a name held in a constant.
    ///
    /// A read whose name format! builds from a name, an underscore and one
    /// trailing placeholder, such as format!("SHELF_DB_URL_{region}"),
    /// reads a member of that family, and check fails when the file
    /// declares no such family. check passes on any other format! name and
    /// names the place of each one it cannot resolve.
    ///
    /// check also fails when the clippy.toml that Clippy reads for the
    /// crate of a .rs file that check reads lacks a disallowed-methods
    /// entry for std::env::var, var_os, vars or vars_os. starmap init
    /// --clippy adds the entries.
    ///
    /// check scans src beside the spec, or the directories that a pointer
    /// lists. --src DIR scans the directory it names in place of those, and
    /// repeats to name several. A path is read from the current directory
    /// and printed as typed. A named directory that does not exist fails,
    /// where a missing default src has no reads.
    Check(CheckArgs),
    /// Check that an env file gives each variable of starmap.toml a value
    /// that fits.
    ///
    /// verify judges the env file that --env-file names, and starmap check
    /// judges starmap.toml itself. verify takes values from that file alone
    /// and reads no variable of the shell. It prints names and line numbers
    /// from the file, and never the text after the first = of a line.
    ///
    /// A variable that starmap.toml does not declare is no failure. verify
    /// prints its name, or only its line number when the file sets a
    /// withheld variable, because the name can be part of a withheld value
    /// that wraps onto more lines. When the file sets a secret or a
    /// generated variable, verify also gives only the line number of a
    /// refused member of a family whose key starmap.toml does not list. When
    /// the file sets no withheld variable, a value that wraps onto a line
    /// that reads as NAME=value has that name printed.
    ///
    /// A secret with a bind, a generated value, a value that a host
    /// provides, a path bind and a required inherited variable count as
    /// supplied when the program starts, and verify looks none of them up.
    /// verify fails for a secret or a generated variable that the file
    /// sets, and for a required secret without a bind.
    ///
    /// Without --mode, the file decides the mode, as it does for starmap
    /// run. With --mode, verify fails when the file decides the other mode.
    Verify(VerifyArgs),
    /// Describe each declared variable and the value it has in this shell.
    Explain(ExplainArgs),
    /// List each variable that was added, changed or removed since a git
    /// revision's spec.
    ///
    /// diff compares the spec with the file at the same path in the
    /// revision. A revision without the file counts as an empty spec.
    Diff(DiffArgs),
    /// Run a program with the environment that starmap.toml declares.
    ///
    /// run resolves every variable, checks the values and starts the
    /// program with each declared variable set or removed. A value comes
    /// from --set, then the shell, then .env beside the spec or the file
    /// that a pointer names, then a setting's path bind, then the default.
    /// A secret comes from its bind, or from the shell or the Keychain when
    /// it has none; at a terminal, run asks for a missing one and offers to save it to the
    /// Keychain. .env and --set never give a secret.
    ///
    /// The program also inherits every other variable of the shell, unless
    /// --only-declared is passed. With --only-declared, the program
    /// receives each declared variable that has a value, each member of a
    /// declared family that is set, and the built-in variables that the
    /// operating system and common tools need, such as PATH and HOME, and a
    /// read of any other variable finds it unset. starmap explain lists the
    /// built-in variables.
    Run(RunArgs),
    /// Explore starmap's commands.
    Commands {
        /// What to do with the commands.
        #[command(subcommand)]
        command: CommandsCommand,
    },
    /// Explore the JSON documents that starmap prints.
    Schemas {
        /// What to do with the documents.
        #[command(subcommand)]
        command: SchemasCommand,
    },
    /// Review starmap's own use.
    #[command(name = "self")]
    SelfCommand {
        /// What to review.
        #[command(subcommand)]
        command: SelfCommand,
    },
    /// Give coding agents starmap's skill.
    Skills {
        /// What to do with the skill.
        #[command(subcommand)]
        command: StarmapSkills,
    },
    /// Set up starmap's completion in a shell.
    Completion {
        /// What to do with the completion.
        #[command(subcommand)]
        command: CompletionCommand,
    },
}

/// The commands for starmap's own commands.
#[derive(Debug, Subcommand)]
pub(crate) enum CommandsCommand {
    /// List a branch of starmap's commands with their arguments, examples and columns.
    List(CommandsList),
}

/// The commands for the JSON documents that starmap prints.
#[derive(Debug, Subcommand)]
pub(crate) enum SchemasCommand {
    /// List the JSON documents that starmap prints, with a description of each.
    List(SchemasList),
    /// Print the JSON Schema of each document.
    Show(SchemasShow),
}

/// The commands that review starmap itself.
#[derive(Debug, Subcommand)]
pub(crate) enum SelfCommand {
    /// Report the patterns in starmap's usage log where callers waste effort.
    Usage(SelfUsage),
    /// Work with the figures of each command in starmap's usage log.
    Figures {
        /// What to do with the figures.
        #[command(subcommand)]
        command: FiguresCommand,
    },
    /// Work with each run in starmap's usage log.
    Runs {
        /// What to do with the runs.
        #[command(subcommand)]
        command: RunsCommand,
    },
}

/// The commands for the figures in starmap's usage log.
#[derive(Debug, Subcommand)]
pub(crate) enum FiguresCommand {
    /// List the figures of each command in starmap's usage log.
    List(SelfFigures),
}

/// The commands for the runs in starmap's usage log.
#[derive(Debug, Subcommand)]
pub(crate) enum RunsCommand {
    /// List each run in starmap's usage log, grouped by session.
    List(SelfRuns),
    /// Print the records of starmap's usage log after a run, oldest first.
    Export(SelfRunsExport),
}

/// The commands for starmap's shell completion.
#[derive(Debug, Subcommand)]
pub(crate) enum CompletionCommand {
    /// Install starmap's completion where the shell loads it.
    Install(CompletionInstall),
    /// Check that starmap's installed completion file matches this starmap.
    Check(CompletionCheck),
    /// Print starmap's completion registration script for a shell.
    Print(CompletionPrint),
}

/// The file that a command reads.
#[derive(Debug, Args)]
pub(crate) struct SpecFile {
    /// Read the spec from this file
    #[arg(long, value_name = "FILE", default_value = SpecFile::DEFAULT)]
    pub(crate) spec: PathBuf,
}

impl SpecFile {
    /// The file that `--spec` names when it is not passed.
    pub(crate) const DEFAULT: &str = "starmap.toml";

    /// Returns the call of the command at `path` on the spec `file`. The
    /// call passes `--spec` only when `file` is not the default, so the
    /// usual call stays short, such as `starmap check`.
    pub(crate) fn call(path: &'static [&'static str], file: &str) -> Call {
        let call = Call::new(path);
        if file == Self::DEFAULT {
            call
        } else {
            call.value("spec", file)
        }
    }
}

/// The arguments of `starmap init`.
#[derive(Debug, Args)]
pub(crate) struct InitArgs {
    /// Write the spec to this file, and scan the src directory beside it; for a pointer, write the file it names and scan the directories it lists
    #[arg(long, value_name = "FILE", default_value = SpecFile::DEFAULT)]
    pub(crate) spec: PathBuf,

    /// Add only the Clippy entries to clippy.toml, and leave the spec as it is
    #[arg(long)]
    pub(crate) clippy: bool,

    /// Print the guesses and write nothing. `crumbkit::parse` reads the
    /// flag, and `init` reads it from the output.
    #[command(flatten)]
    pub(crate) dry_run: DryRun,
}

/// The arguments of `starmap check`.
#[derive(Debug, Args)]
pub(crate) struct CheckArgs {
    /// The file that holds the spec.
    #[command(flatten)]
    pub(crate) file: SpecFile,

    /// Scan this source directory, in place of the default directories; repeat the option to scan several
    #[arg(long, value_name = "DIR", value_parser = NonEmptyStringValueParser::new().map(PathBuf::from))]
    pub(crate) src: Vec<PathBuf>,
}

/// The arguments of `starmap verify`.
#[derive(Debug, Args)]
pub(crate) struct VerifyArgs {
    /// Check this env file, which holds NAME=value lines
    #[arg(long, value_name = "FILE")]
    pub(crate) env_file: PathBuf,

    /// Check the file for this mode; default: the mode that the file decides
    #[arg(long, value_name = "MODE", value_parser = PossibleValuesParser::new(["local", "production"]).map(|word| parse_mode(&word)))]
    pub(crate) mode: Option<Mode>,

    /// The file that holds the spec.
    #[command(flatten)]
    pub(crate) file: SpecFile,
}

/// Returns the mode that `word`, a possible value of `--mode`, names.
fn parse_mode(word: &str) -> Mode {
    if word == "production" {
        Mode::Production
    } else {
        Mode::Local
    }
}

/// The arguments of `starmap explain`.
#[derive(Debug, Args)]
pub(crate) struct ExplainArgs {
    /// The variables to explain, separated by spaces; without names, every declared variable
    #[arg(value_name = "NAME")]
    pub(crate) names: Vec<Name>,

    /// The file that holds the spec.
    #[command(flatten)]
    pub(crate) file: SpecFile,
}

/// The arguments of `starmap diff`.
#[derive(Debug, Args)]
pub(crate) struct DiffArgs {
    /// The git revision to compare with, such as main or HEAD~3
    #[arg(value_name = "REVISION", value_parser = NonEmptyStringValueParser::new())]
    pub(crate) revision: String,

    /// The file that holds the spec.
    #[command(flatten)]
    pub(crate) file: SpecFile,
}

/// The arguments of `starmap run`.
#[derive(Debug, Args)]
pub(crate) struct RunArgs {
    /// The file that holds the spec.
    #[command(flatten)]
    pub(crate) file: SpecFile,

    /// Name the Keychain items of this checkout after this workspace; default: the checkout's directory name
    #[arg(long, value_name = "NAME")]
    pub(crate) workspace: Option<WorkspaceName>,

    /// Give a setting or inherited variable this value for this run, as NAME=VALUE; repeat it for more
    #[arg(long, value_name = "NAME=VALUE", value_parser = parse_assignment)]
    pub(crate) set: Vec<Assignment>,

    /// Start the program with only the declared variables and the built-in ones that starmap explain lists
    #[arg(long)]
    pub(crate) only_declared: bool,

    /// The program to run and its arguments, after --
    #[arg(value_name = "PROGRAM", required = true, last = true)]
    pub(crate) program: Vec<OsString>,
}

/// One `--set NAME=VALUE`.
#[derive(Debug, Clone)]
pub(crate) struct Assignment {
    /// The variable.
    pub(crate) name: Name,
    /// The value.
    pub(crate) value: String,
}

/// Parses `NAME=VALUE` into an [`Assignment`].
fn parse_assignment(text: &str) -> Result<Assignment, String> {
    let (name, value) = text
        .split_once('=')
        .ok_or_else(|| "write the value as NAME=VALUE".to_owned())?;
    let name = name.parse::<Name>().map_err(|error| error.to_string())?;
    Ok(Assignment {
        name,
        value: value.to_owned(),
    })
}
