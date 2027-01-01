# Commands of `starmap`

This reference is generated from the help of `starmap`. Edit the help in the tool's code, and not this file.

## `starmap`

Write, check, explain and run the environment variables that an application declares in starmap.toml

### Commands

- [`starmap init`](#starmap-init): Write starmap.toml with a guess for each variable that src reads
- [`starmap check`](#starmap-check): Check that starmap.toml follows every rule of the file, and that it declares every variable that src reads
- [`starmap verify`](#starmap-verify): Check that an env file gives each variable of starmap.toml a value that fits
- [`starmap explain`](#starmap-explain): Describe each declared variable and the value it has in this shell
- [`starmap diff`](#starmap-diff): List each variable that was added, changed or removed since a git revision's spec
- [`starmap run`](#starmap-run): Run a program with the environment that starmap.toml declares
- [`starmap auth`](#starmap-auth): Set up 1Password service-account auth
- [`starmap commands`](#starmap-commands): Explore starmap's commands
- [`starmap schemas`](#starmap-schemas): Explore the JSON documents that starmap prints
- [`starmap self`](#starmap-self): Review starmap's own use
- [`starmap skills`](#starmap-skills): Give coding agents starmap's skill
- [`starmap completion`](#starmap-completion): Set up starmap's completion in a shell

### Arguments

- `--json`: Print the result as a JSON document. The default prints text. Works after every subcommand.
- `--fields <FIELD>`: Print only these comma-separated fields, in this order. The default prints the compact columns. Takes more than one value. Works after every subcommand.
- `--long`: Add the long columns after the compact ones. The default prints only the compact columns. Works after every subcommand.
- `--full`: With --json, print every field of every row. The default prints only the fields of the columns. Works after every subcommand.
- `--no-input`: Fail instead of asking a question. Works after every subcommand.

## `starmap init`

Write starmap.toml with a guess for each variable that src reads.

The scan skips test code: files named tests.rs or ending in \_tests.rs, a file that begins with #!\[cfg(test)\], and the item after #\[cfg(test)\]. check scans src the same way.

init also adds disallowed-methods entries for std::env::var, var\_os, vars and vars\_os to the clippy.toml that Clippy reads for the crate of each .rs file that init reads. The crate's directory is the nearest one above the file that holds a Cargo.toml, and the file is the nearest .clippy.toml or clippy.toml in or above it. The search stops at the directory that holds .git, or without one at the root of the crate's Cargo workspace, so init never reads a clippy.toml above that. init writes clippy.toml when there is none, and keeps a file's other entries and comments. Clippy then reports a read of the environment outside the struct that derives starmap::Env, in build scripts and tests as well. When init reads no .rs file, it writes no clippy.toml.

### Arguments

- `--spec <FILE>`: Write the spec to this file, and scan the src directory beside it; for a pointer, write the file it names and scan the directories it lists. Default: `starmap.toml`.
- `--clippy`: Add only the Clippy entries to clippy.toml, and leave the spec as it is
- `--dry-run`: Report what the command would change, and change nothing

### Examples

Write starmap.toml with a guess for each variable that src reads.

```sh
starmap init
```

Print the guesses and write nothing.

```sh
starmap init --dry-run
```

Add the Clippy entries for an application that has starmap.toml already.

```sh
starmap init --clippy
```

### Columns

- `name`: The variable's name.
- `type`: The guessed type, such as port?.
- `unset`: The guessed unset rule: required? for a setting, and optional? otherwise.
- `source`: The guessed source: setting?, secret? or inherited?.
- `read_at`: The places in src that read the variable, such as src/serve.rs:22.

### Columns that `--long` adds

- `show`: The guessed show: withheld? for a secret, and shown? otherwise.

Effects: additive, not idempotent, closed-world.

## `starmap check`

Check that starmap.toml follows every rule of the file, and that it declares every variable that src reads.

check counts a literal name passed to var or var\_os, a #\[starmap("NAME")\] field, and clap's env argument, as in #\[arg(env = "NAME")\]; a bare clap env reads the upper-case form of its field's name. It does not count a name held in a constant.

A read whose name format! builds from a name, an underscore and one trailing placeholder, such as format!("SHELF\_DB\_URL\_{region}"), reads a member of that family, and check fails when the file declares no such family. check passes on any other format! name and names the place of each one it cannot resolve.

check also fails when the clippy.toml that Clippy reads for the crate of a .rs file that check reads lacks a disallowed-methods entry for std::env::var, var\_os, vars or vars\_os. starmap init --clippy adds the entries.

check scans src beside the spec, or the directories that a pointer lists. --src DIR scans the directory it names in place of those, and repeats to name several. A path is read from the current directory and printed as typed. A named directory that does not exist fails, where a missing default src has no reads.

### Arguments

- `--spec <FILE>`: Read the spec from this file. Default: `starmap.toml`.
- `--src <DIR>`: Scan this source directory, in place of the default directories; repeat the option to scan several. Takes more than one value.

### Examples

Check starmap.toml in the current directory.

```sh
starmap check
```

Print the result of the check as JSON.

```sh
starmap check --json
```

Scan src/books in place of the default source directories.

```sh
starmap check --src src/books
```

Effects: read-only, closed-world.

## `starmap verify`

Check that an env file gives each variable of starmap.toml a value that fits.

verify judges the env file that --env-file names, and starmap check judges starmap.toml itself. verify takes values from that file alone and reads no variable of the shell. It prints names and line numbers from the file, and never the text after the first = of a line.

A variable that starmap.toml does not declare is no failure. verify prints its name, or only its line number when the file sets a withheld variable, because the name can be part of a withheld value that wraps onto more lines. When the file sets a secret or a generated variable, verify also gives only the line number of a refused member of a family whose key starmap.toml does not list. When the file sets no withheld variable, a value that wraps onto a line that reads as NAME=value has that name printed.

A secret with a bind, a generated value, a value that a host provides, a path bind and a required inherited variable count as supplied when the program starts, and verify looks none of them up. verify fails for a secret or a generated variable that the file sets, and for a required secret without a bind.

Without --mode, the file decides the mode, as it does for starmap run. With --mode, verify fails when the file decides the other mode.

### Arguments

- `--env-file <FILE>`: Check this env file, which holds NAME=value lines. Required.
- `--mode <MODE>`: Check the file for this mode; default: the mode that the file decides. One of `local`, `production`.
- `--spec <FILE>`: Read the spec from this file. Default: `starmap.toml`.

### Examples

Check .env in the mode that the file decides.

```sh
starmap verify --env-file .env
```

Check the env file of an environment that runs in production mode.

```sh
starmap verify --env-file .env.staging --mode production
```

Effects: read-only, closed-world.

## `starmap explain`

Describe each declared variable and the value it has in this shell

### Arguments

- `<NAME>`: The variables to explain, separated by spaces; without names, every declared variable. Takes more than one value.
- `--spec <FILE>`: Read the spec from this file. Default: `starmap.toml`.

### Examples

Explain every variable and its value in this shell.

```sh
starmap explain
```

Explain one variable.

```sh
starmap explain SHELF_MIRROR_TOKEN
```

Print one variable as JSON, where a withheld value has no text.

```sh
starmap explain SHELF_MIRROR_TOKEN --json
```

### Columns

- `name`: The variable's name.
- `type`: The type of the variable's value, such as port or integer 1..=100.
- `unset`: What happens when the variable has no value, in local mode and, when it differs, in production.
- `source`: Where the variable's value comes from, with the kind of its bind.
- `value`: The variable's value in this shell, or its default; a withheld value prints as eight dots and has no text in JSON.

### Columns that `--long` adds

- `show`: Whether the value may be shown or is withheld.
- `bind`: The variable's bind, such as a 1Password reference, when it has one.
- `cache`: `never` when the bind keeps the value out of any cache of resolved values; empty, and left out of `--json`, when a cache may keep it.
- `purpose`: The sentence that says what the variable is for.
- `effect`: The sentence that says what the application does when the variable is unset; empty, and left out of `--json`, when the spec states none.
- `values`: Each value of a named enumeration with its description; empty, and left out of `--json`, for any other type.
- `check`: The sentence that states the check the application's own code makes of the value, which starmap never runs; empty, and left out of `--json`, when the spec states none.
- `group`: The name of the group of variables that are set together or not at all, which the variable belongs to; empty, and left out of `--json`, when it belongs to none.
- `state`: Where the value comes from: `set` when this shell sets the variable, `default` when it leaves the variable unset and the default applies, `unset` when the variable has no value, and `invalid` when this shell sets a value that does not fit the type. The same state as `value.state`, at the top level.

Effects: read-only, closed-world.

## `starmap diff`

List each variable that was added, changed or removed since a git revision's spec.

diff compares the spec with the file at the same path in the revision. A revision without the file counts as an empty spec. Text lists the first changes that fit on one screen; pass --all to print every change.

### Arguments

- `<REVISION>`: The git revision to compare with, such as main or HEAD\~3. Required.
- `--spec <FILE>`: Read the spec from this file. Default: `starmap.toml`.
- `--all`: Print every row
- `--limit <N>`: Print at most this many rows; without it, text prints at most 18. Default: `1000`.

### Examples

List each variable that changed since the spec on main.

```sh
starmap diff main
```

### Columns

- `change`: Whether the variable was added, changed or removed.
- `name`: The variable's name.
- `field`: The field that changed, such as type or unset; null for a variable that was added or removed.
- `was`: The field's value at the revision, or the type, show and source of a removed variable; null for an added variable.
- `now`: The field's value in the working tree, or the type, show and source of an added variable; null for a removed variable.

Effects: read-only, closed-world.

## `starmap run`

Run a program with the environment that starmap.toml declares.

run resolves every variable, checks the values and starts the program with each declared variable set or removed. A value comes from --set, then the shell, then .env beside the spec or the file that a pointer names, then a setting's path bind, then the default. A secret comes from its bind, or from the shell or the Keychain when it has none; at a terminal, run asks for a missing one and offers to save it to the Keychain. .env and --set never give a secret.

The program also inherits every other variable of the shell, unless --only-declared is passed. With --only-declared, the program receives each declared variable that has a value, each member of a declared family that is set, and the built-in variables that the operating system and common tools need, such as PATH and HOME, and a read of any other variable finds it unset. starmap explain lists the built-in variables.

### Arguments

- `--spec <FILE>`: Read the spec from this file. Default: `starmap.toml`.
- `--workspace <NAME>`: Name the Keychain items of this checkout after this workspace; default: the checkout's directory name
- `--set <NAME=VALUE>`: Give a setting or inherited variable this value for this run, as NAME=VALUE; repeat it for more. Takes more than one value.
- `--only-declared`: Start the program with only the declared variables and the built-in ones that starmap explain lists
- `<PROGRAM>`: The program to run and its arguments, after --. Required. Takes more than one value.

### Examples

Run the app with the environment that starmap.toml declares.

```sh
starmap run -- cargo run
```

Run the app with one setting changed for this run.

```sh
starmap run --set SHELF_DEBUG=true -- cargo run
```

Run the tests with only the declared and built-in variables, so a read of an undeclared one finds it unset.

```sh
starmap run --only-declared -- cargo test
```

Effects: additive, not idempotent, open-world.

### Exit codes

- `3-255`: starmap run passes on the exit code of the program it runs. The program's exit codes 0, 1 and 2 pass on as well, and are then the same numbers as starmap's own success, failure and refused command line.

## `starmap auth`

Set up 1Password service-account auth

### Commands

- [`starmap auth setup`](#starmap-auth-setup): Set up a 0600 1Password service-account token file for local secret reads
- [`starmap auth status`](#starmap-auth-status): Report the path, permissions and active source for 1Password authentication
- [`starmap auth remove`](#starmap-auth-remove): Remove the local 1Password service-account token file

## `starmap auth setup`

Set up a 0600 1Password service-account token file for local secret reads

### Arguments

- `--vault <VAULT>`: Dedicated 1Password vault to create or reuse for read-only service-account access. Default: `dev-secrets`.
- `--name <NAME>`: Name of the 1Password service account to create. Default: `starmap-local`.
- `--token-stdin`: Read an existing service-account token from standard input instead of creating one via `op`
- `--skip-verify`: Write the token file without running `op vault list` to verify it first
- `--dry-run`: Report what the command would change, and change nothing

### Examples

Create a read-only dev-secrets vault and service account and save its 0600 token file.

```sh
starmap auth setup
```

Show where setup would save the 0600 token file without changing anything.

```sh
starmap auth setup --dry-run
```

Effects: additive, not idempotent, closed-world.

## `starmap auth status`

Report the path, permissions and active source for 1Password authentication

### Examples

Show the token file path, permissions and active 1Password auth source.

```sh
starmap auth status
```

Effects: read-only, closed-world.

## `starmap auth remove`

Remove the local 1Password service-account token file

### Arguments

- `--yes`: Proceed without asking for confirmation
- `--dry-run`: Report what the command would change, and change nothing

### Examples

Remove the local 1Password service-account token file.

```sh
starmap auth remove --yes
```

Effects: destructive, idempotent, closed-world.

## `starmap commands`

Explore starmap's commands

### Commands

- [`starmap commands list`](#starmap-commands-list): List a branch of starmap's commands with their arguments, examples and columns

## `starmap commands list`

List a branch of starmap's commands with their arguments, examples and columns

### Arguments

- `<PATH>`: The names of the commands below the root that lead to the branch, such as `books list`. Takes more than one value.
- `--limit <N>`: Print at most this many rows; without it, text prints at most 20. Default: `25`.
- `--all`: Print every row

### Examples

List every command.

```sh
starmap commands list
```

### Columns

- `path`: The command line that runs the command, such as `shelf books list`.
- `about`: The command's one-line description, or its full description when it has no one-line description.

Effects: read-only, closed-world.

## `starmap schemas`

Explore the JSON documents that starmap prints

### Commands

- [`starmap schemas list`](#starmap-schemas-list): List the JSON documents that starmap prints, with a description of each
- [`starmap schemas show`](#starmap-schemas-show): Print the JSON Schema of each document

## `starmap schemas list`

List the JSON documents that starmap prints, with a description of each

### Arguments

- `--limit <N>`: Print at most this many rows; without it, text prints at most 20. Default: `25`.
- `--all`: Print every row

### Examples

List every document that starmap prints.

```sh
starmap schemas list
```

### Columns

- `id`: The document's id, such as `shelf/books-list/v1`, which `schemas show` takes.
- `kind`: output when a command prints the document with its schema id, unwrapped when a command prints it without the envelope that holds its schema id, and file when it is a file format that users write and no command prints.
- `form`: stream when a command prints the document as a stream, one document on each line as each row arrives, and document when a command prints it once or it is a file format.
- `description`: What the document holds, in one line.

### Columns that `--long` adds

- `commands`: The command lines that print the document. It is empty for the failure document, which every command prints when it fails with --json, and for a file format.

Effects: read-only, closed-world.

Text: one line per row, `<ID>`; --fields and --long print a table.

## `starmap schemas show`

Print the JSON Schema of each document

### Arguments

- `<ID>`: The ids of the documents that `schemas list` lists, separated by spaces. Required. Takes more than one value.

### Examples

Print the JSON Schema of the document that init prints.

```sh
starmap schemas show starmap/init/v1
```

### Columns

- `id`: The document's id, such as `shelf/books-list/v1`.
- `schema`: The document's 2020-12 JSON Schema.

Effects: read-only, closed-world.

## `starmap self`

Review starmap's own use

### Commands

- [`starmap self usage`](#starmap-self-usage): Report the patterns in starmap's usage log where callers waste effort
- [`starmap self figures`](#starmap-self-figures): Work with the figures of each command in starmap's usage log
- [`starmap self runs`](#starmap-self-runs): Work with each run in starmap's usage log

## `starmap self usage`

Report the patterns in starmap's usage log where callers waste effort

### Arguments

- `--since <DURATION>`: How far back to read the usage log, such as 12h, 7d or 2w. Default: `7d`.
- `--log <FILE>`: Read this usage log instead of the tool's own
- `--exclude-program <NAME>`: Leave out the runs that a program with this name marked, such as a test runner. Takes more than one value.
- `--limit <N>`: Print at most this many rows; without it, text prints at most 20. Default: `25`.
- `--all`: Print every row

### Examples

Report the findings of the last 7 days.

```sh
starmap self usage
```

### Columns

- `finding`: What the pattern is.
- `runs`: The runs that show the pattern.
- `command`: The command path below the tool's name, such as `books show`, or the tool's name for its root command.
- `suggestion`: What the pattern suggests, or the figure that raised it.

Effects: read-only, closed-world.

## `starmap self figures`

Work with the figures of each command in starmap's usage log

### Commands

- [`starmap self figures list`](#starmap-self-figures-list): List the figures of each command in starmap's usage log

## `starmap self figures list`

List the figures of each command in starmap's usage log

### Arguments

- `--since <DURATION>`: How far back to read the usage log, such as 12h, 7d or 2w. Default: `7d`.
- `--log <FILE>`: Read this usage log instead of the tool's own
- `--exclude-program <NAME>`: Leave out the runs that a program with this name marked, such as a test runner. Takes more than one value.
- `--context <LABEL>`: Keep only the runs that reported this context, such as project. Takes more than one value.
- `--limit <N>`: Print at most this many rows; without it, text prints at most 20. Default: `25`.
- `--all`: Print every row

### Examples

Print the figures of each command over the last 7 days.

```sh
starmap self figures list
```

### Columns

- `command`: The command path below the tool's name, such as `books show`, or the tool's name for its root command.
- `runs`: The runs that did not print a help page.
- `help_pages`: The runs that printed the command's help page.
- `help_before`: The help pages that each run's session read since its last run that printed no help page, summed over the runs.
- `failed`: The runs that failed.
- `p50_out_bytes`: The median of the bytes that the runs wrote to standard output, by the nearest-rank method, or null when no run printed a result.
- `p95_out_bytes`: The 95th percentile of the bytes that the runs wrote to standard output, or null when no run printed a result.

### Columns that `--long` adds

- `refused`: The runs whose command line was refused.
- `p50_ms`: The median of the runs' wall time in milliseconds, by the nearest-rank method, or null when every run printed help.
- `p95_ms`: The 95th percentile of the runs' wall time in milliseconds, or null when every run printed help.
- `cut_short`: The runs whose output a listing or stream cut short, because it showed fewer rows than its total or the output budget stopped it.
- `typed_full`: The runs that typed `--full`.
- `typed_all`: The runs that typed `--all`.
- `typed_long`: The runs that typed `--long`.

Effects: read-only, closed-world.

## `starmap self runs`

Work with each run in starmap's usage log

### Commands

- [`starmap self runs list`](#starmap-self-runs-list): List each run in starmap's usage log, grouped by session
- [`starmap self runs export`](#starmap-self-runs-export): Print the records of starmap's usage log after a run, oldest first

## `starmap self runs list`

List each run in starmap's usage log, grouped by session

### Arguments

- `--since <DURATION>`: How far back to read the usage log, such as 12h, 7d or 2w. Default: `7d`.
- `--log <FILE>`: Read this usage log instead of the tool's own
- `--exclude-program <NAME>`: Leave out the runs that a program with this name marked, such as a test runner. Takes more than one value.
- `--context <LABEL>`: Keep only the runs that reported this context, such as project. Takes more than one value.
- `--limit <N>`: Print at most this many rows; without it, text prints at most 20. Default: `25`.
- `--all`: Print every row

### Examples

Print each run of the last 7 days, grouped by session.

```sh
starmap self runs list
```

### Columns

- `session`: The run's session, numbered from 1 in the order of each session's first run in the listing's window.
- `step`: The run's place in its session, from 1.
- `command`: The command path below the tool's name, such as `books show`, or the tool's name for its root command.
- `exit`: The run's exit code, or null when the run ended before it exited.
- `code`: The code of the run's failure or refusal, such as `shelf::books::not_found`, or null when the run recorded none.
- `ms`: The run's wall time in milliseconds.
- `out_bytes`: The bytes that the run wrote to standard output, or null when the run did not reach `finish`.

### Columns that `--long` adds

- `at`: When the run ended, in RFC 3339 to the second in UTC, such as `2026-10-11T11:56:40Z`.
- `caller`: The coding agent's id, such as claude-code, person or unknown.
- `flags`: The names of the flags that the caller typed, never their values.
- `help`: Whether the run printed a help page.
- `truncated`: Whether a listing or stream cut the run's output short.
- `trace`: The id of the W3C trace that the run belongs to, as 32 lowercase hex digits.
- `run`: The run's own span id, as 16 lowercase hex digits, which its child runs name as their parent.
- `parent`: The span id of the run's caller, as 16 lowercase hex digits, or null when the run started a new trace.
- `lock_ms`: The milliseconds that the run spent waiting to take locks, or 0 when the tool reported none.
- `context`: The label of the place where the run took place, or null when the tool reported none.

Effects: read-only, closed-world.

## `starmap self runs export`

Print the records of starmap's usage log after a run, oldest first

### Arguments

- `--after <RUN>`: Print only the records after the run with this span id, the `run` of the last record an earlier export printed
- `--log <FILE>`: Read this usage log instead of the tool's own

### Examples

Print every line of the usage log as JSON.

```sh
starmap self runs export --json
```

### Columns

- `gap`: Whether records may be missing before this one, because the run that `--after` named is no longer in the log, so the export printed every record the log holds. Only the first line of an export can be true.
- `record`: The record with every field and value that the usage log stores, including the run's span id under `run`, which `--after` takes, and the keyed hashes of the run's session and command line.

Effects: read-only, closed-world.

Output: one row per line as each arrives, and --json prints one JSON document per line.

Text: one line per row, `<RUN>  <COMMAND>  <EXIT>  [after a gap]`; --fields prints a table.

## `starmap skills`

Give coding agents starmap's skill

### Commands

- [`starmap skills install`](#starmap-skills-install): Install starmap's skills into each agent skills directory that exists
- [`starmap skills check`](#starmap-skills-check): Check that each installed copy of starmap's skills matches this starmap
- [`starmap skills print`](#starmap-skills-print): Print starmap's skill

## `starmap skills install`

Install starmap's skills into each agent skills directory that exists

### Arguments

- `--dir <DIR>`: Install into this skills directory in place of the agent skills directories
- `--force`: Replace a file or a link that install did not write with the skill's own folder

### Examples

Install starmap's skills into each agent skills directory that exists.

```sh
starmap skills install
```

Install starmap's skills, replacing a file or a link that install did not write.

```sh
starmap skills install --force
```

### Columns

- `state`: What install did: failed, skipped, written or unchanged.
- `skill`: The skill's name, which names its folder in each skills directory, such as `shelf`.
- `dirs`: The skills directories that share this copy, as named. Directories that resolve to one place through a symbolic link share one copy.
- `reason`: Why install skipped or failed, or what it replaced under --force, such as `linked to /src/shelf/skill`, or null.

### Columns that `--long` adds

- `path`: The SKILL.md file that install wrote or left, or the skill's other file whose write failed, at its real path.

Effects: additive, idempotent, closed-world.

## `starmap skills check`

Check that each installed copy of starmap's skills matches this starmap

### Arguments

- `--dir <DIR>`: Check this skills directory in place of the agent skills directories

### Examples

Report each agent skills directory where starmap's skills are missing or differ.

```sh
starmap skills check
```

### Columns

- `state`: Whether the copy is the binary's: missing, differs, unreadable, linked or current.
- `skill`: The skill's name, which names its folder in each skills directory, such as `shelf`.
- `dirs`: The skills directories that share this copy, as named. Directories that resolve to one place through a symbolic link share one copy.
- `reason`: Why the copy is missing a file, differs, cannot be read or is linked, such as `written by shelf 0.2.0`, `REFERENCE.md is missing` or `linked to /src/shelf/skill`, or null.

### Columns that `--long` adds

- `path`: The SKILL.md file that was checked, at its real path.

Effects: read-only, closed-world.

## `starmap skills print`

Print starmap's skill

### Examples

Print starmap's skill.

```sh
starmap skills print
```

Effects: read-only, closed-world.

## `starmap completion`

Set up starmap's completion in a shell

### Commands

- [`starmap completion install`](#starmap-completion-install): Install starmap's completion where the shell loads it
- [`starmap completion check`](#starmap-completion-check): Check that starmap's installed completion file matches this starmap
- [`starmap completion print`](#starmap-completion-print): Print starmap's completion registration script for a shell

## `starmap completion install`

Install starmap's completion where the shell loads it

### Arguments

- `--shell <SHELL>`: Install for this shell in place of the one that SHELL names. One of `bash`, `elvish`, `fish`, `powershell`, `zsh`.
- `--force`: Replace a file or a link that install did not write; a link's target stays as it is

### Examples

Install starmap's completion for fish.

```sh
starmap completion install --shell fish
```

Install it for zsh, replacing a file or a link that install did not write.

```sh
starmap completion install --shell zsh --force
```

### Columns

- `state`: What install did: failed, skipped, written or unchanged.
- `shell`: The shell: bash, elvish, fish, powershell or zsh.
- `path`: The completion file that install wrote or left. When the file is a link to a file that install wrote, the path of that file.
- `reason`: Why install skipped or failed, or what it replaced under --force, such as `linked to /path/to/target.fish`, or null.

Effects: additive, idempotent, closed-world.

## `starmap completion check`

Check that starmap's installed completion file matches this starmap

### Arguments

- `--shell <SHELL>`: Check the file of this shell in place of the one that SHELL names. One of `bash`, `elvish`, `fish`, `powershell`, `zsh`.

### Examples

Report zsh's completion file when it is missing or differs.

```sh
starmap completion check --shell zsh
```

### Columns

- `state`: Whether the file holds the script that install writes: missing, differs, unreadable, linked or current.
- `shell`: The shell: bash, elvish, fish, powershell or zsh.
- `path`: The completion file that was checked. When the file is a link to a file that install wrote, the path of that file.
- `reason`: Why the file differs, cannot be read or is linked, such as `linked to /path/to/target.fish`, or null.

Effects: read-only, closed-world.

## `starmap completion print`

Print starmap's completion registration script for a shell

### Arguments

- `--shell <SHELL>`: Print the script of this shell in place of the one that SHELL names. One of `bash`, `elvish`, `fish`, `powershell`, `zsh`.

### Examples

Print the registration script for fish.

```sh
starmap completion print --shell fish
```

Effects: read-only, closed-world.
