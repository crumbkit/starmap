---
name: starmap
# crumbkit:generated description
description: "Write, check, explain and run the environment variables that an application declares in starmap.toml"
# /crumbkit:generated description
---

# Working with starmap

One file, starmap.toml, declares an application's environment variables: each
one's type, whether it is a setting, a secret or inherited, what happens when
it is unset, and where its value comes from.

Use starmap when a repository has a starmap.toml, or when a program needs its
variables set.

The commands read `starmap.toml` in the current directory, or the file that
`--spec FILE` names. A starmap.toml that holds `spec = "path"` points to the
file that declares the variables.

## Choose a command

- `starmap init` starts a spec for code that reads variables. It scans `.rs`
  files under `src` and writes starmap.toml with a guess for each variable,
  each ending in `?`. It also adds clippy.toml entries so Clippy refuses
  `std::env::var`, `var_os`, `vars` and `vars_os`. A read in a build script
  or test takes `#[expect(clippy::disallowed_methods, reason = "...")]`.
  `starmap init --dry-run` prints the guesses and writes nothing.
- `starmap check` confirms the spec is valid and complete. It checks
  every rule of the file, fails for each variable that `src` reads and the
  file does not declare, and refuses a guess that still ends in `?`.
  `--src DIR` replaces `src`.
- `starmap verify --env-file FILE` checks FILE against the spec, without the
  shell or secrets. `--mode` names the mode. It prints names and line numbers
  and no value, and no undeclared name if the file sets a withheld variable.
- `starmap explain` prints each variable's type, unset rule, source and value
  in this shell. A withheld value prints as eight dots and has no text in
  JSON. `starmap explain NAME` explains one variable.
- `starmap diff REVISION` lists each variable added, changed or removed since
  that git revision, such as `main`.
- `starmap run -- COMMAND` resolves every variable, checks the values and
  starts the program with the declared environment. The program's exit code
  becomes starmap's. `--set NAME=VALUE` changes one setting for the run.
- `starmap run --only-declared -- COMMAND` passes the program only the
  declared variables and built-in ones such as `PATH`.

The scan counts `var` and `var_os` with a literal name, `#[starmap("NAME")]`
fields and clap's `#[arg(env = "NAME")]`, reads a bare clap `env` as the
upper-case field name, and misses a name in a constant. To let a flag replace
a variable, drop clap's `env` and write `cli.port.unwrap_or(env.port)`.

`--json` makes any command print JSON: `starmap check --json` gives
`starmap/check/v1`, `starmap explain --json` gives `starmap/explain/v1`, and a
failure gives `starmap/failure/v1` with a code and a recovery.

## Where a variable's value comes from

`starmap run` takes a value from `--set`, then the shell, then the `.env` file
beside the spec, then a setting's path bind, then the default. A secret comes
from its 1Password bind, or from the shell or the macOS Keychain when it has
none. `.env` and `--set` never give a secret.

`FOO=` counts as unset, unless `FOO` declares `empty = "value"`: then its
type reads the empty text, which an integer refuses.

`starmap run` asks for a missing required secret only at a terminal. An agent
has no terminal, so pass `--no-input` and expect `starmap::secret::unbound`
when a secret has no value, then ask the person for it. Never print a
secret or write one to a file.

## Recover from failures

- `starmap::spec::not_found` means the current directory has no starmap.toml.
  Run the command in the application's directory, name the file with `--spec`,
  or write one with `starmap init`.
- `starmap::spec::guess` means a value in the spec still ends in `?`. Replace
  each guess with the real type or source.
- `starmap::variable::undeclared` means `src` reads a variable that starmap.toml
  does not declare. Declare it.
- `starmap::clippy::unbanned` means the clippy.toml it names lacks those
  entries. Run `starmap init --clippy` to add them.
- `starmap::variable::unknown` means the name given to `starmap explain` is not
  declared. Run `starmap explain` to list the declared ones.
- `starmap::variable::missing` and `starmap::variable::invalid` mean a required
  variable is unset or a value has the wrong type. `starmap explain` prints
  each rule. For `starmap run`, pass `--set NAME=VALUE` or set it in the shell.
  For `starmap verify`, fix the env file.
- `starmap::spec::exists` means `starmap init` refuses to replace an existing
  starmap.toml. Edit that file, or pass `--spec FILE` with a free path.
- `starmap::secret::unreadable` means 1Password or the Keychain could not
  return a secret: it is locked, the item is missing, `op` is missing or
  signed out, the bind is wrong, or there is no login keychain. Check the bind
  and that `op` is signed in, or ask the person to unlock it or add the item.
- `starmap::revision::not_found` means the revision given to `starmap diff` is
  not in the repository. Fetch it, or pass one that exists.

A `starmap::spec::*` code for a rule of the file, such as `bad_value`, comes
with the file, the line and the broken rule, so fix that line. After any fix to
the spec, run `starmap check` again.

## Install completions and this skill

```sh
starmap init --dry-run
starmap check --json
starmap verify --env-file .env
starmap explain --json
starmap diff main
starmap run --only-declared -- cargo test
starmap completion print --shell zsh
starmap skills install
starmap skills check
```

`starmap completion print --shell bash|zsh|fish` prints starmap's shell
completion registration script.

`starmap skills install` writes this skill into each existing agent skills
directory, and `starmap skills check` exits with 1 when a copy is missing or
differs.

## Find everything else

`starmap commands list --all` lists every command, and `starmap COMMAND --help`
describes one. `starmap schemas list` lists the JSON documents, and
`starmap schemas show ID` prints one schema.
