# Env files and built-in variables

These entries of the [glossary](README.md) cover the env files that give
variables their values, and the variables that `starmap run --only-declared`
passes without a declaration.

## env file

An env file holds `NAME=value` lines that give variables their values in one
environment, such as `.env` or `.env.staging`. `starmap run` reads the
`.env` beside the spec, and `starmap verify --env-file <FILE>` checks any
env file against the spec. Both read the same format: one line for each
variable, an optional `export ` before the name, a value that may stand in
single or double quotes, blank lines and `#` comments. A file holds at most
256 KiB, and a larger one is refused with `starmap::dotenv::unreadable`.

`starmap verify` takes values from the file alone and judges them with
`starmap::check`, in the mode that `--mode` names or else the mode that the
file decides. A variable is supplied when the file leaves it out and
something else gives it a value as the program starts: the bind of a secret,
a generated value, a provider, a path bind, or the shell for a required
inherited variable. verify looks none of these up, and a supplied variable
counts as set in its group. A secret or generated variable that the file
sets is refused with `starmap::dotenv::secret`, and a required secret
without a bind with `starmap::secret::unbound`. When `--mode` names one mode
and the file decides the other, verify fails with
`starmap::dotenv::mode_differs`, unless the shell supplies the mode
variable.

verify prints names and line numbers of the file, and never what it reads as
a value, which is the text after the first `=` of a line. A withheld value
that wraps onto more lines can have a line that reads as `NAME=value`, where
the name is part of the value. When any line of the file sets a withheld
variable or a member of a withheld family, also with an empty value, verify
therefore prints no name that the spec does not declare. One note gives the
line number of each such name. `--json` gives these numbers as `unnamed` and
leaves `undeclared` empty. When no line sets a withheld variable, verify
lists each undeclared name.

A refused member of a family whose key the spec does not list keeps its
finding and its name, unless a line of the file sets a secret or generated
variable. Then its line number joins the note and the member has no finding
of its own. Every secret and generated variable is withheld.

Part of a value can still appear in three cases. When no line of the file
sets a withheld variable, a value that wraps onto a line that reads as a name
has that name printed. `starmap run` prints such a name for every file that
it accepts, also beside a withheld variable. It refuses a file that sets a
secret and then prints no undeclared name. An env file passed to `--spec` by
mistake is read as a spec, and the error shows lines of it.

## built-in variable

A built-in variable is a variable that `starmap run --only-declared` passes
from the shell to the program without a declaration, because the operating
system and common tools need it. The list is fixed in starmap, one list per
platform, and no `starmap.toml` adds to it. The Rust API names a
platform's list `starmap::BuiltIns`, with `BuiltIns::UNIX`,
`BuiltIns::WINDOWS` and `BuiltIns::current`, the list of the platform that
starmap is built for.

On Unix systems, macOS and Linux among them, the built-in variables are:

| Name | Why it passes |
| --- | --- |
| `PATH` | The program and every program it starts are found on it. |
| `HOME` | Tools find their configuration and caches under the home directory. |
| `USER` | Tools read the name of the person who runs them from it. |
| `LOGNAME` | POSIX names it as the login name, and some tools read it where others read `USER`. |
| `SHELL` | Tools that start a shell for the person start the one it names. |
| `TMPDIR` | Temporary files go to the directory it names, which macOS sets per user. |
| `LANG` | It sets the locale, which decides the character encoding and the language of messages. |
| `LC_ALL`, `LC_COLLATE`, `LC_CTYPE`, `LC_MESSAGES`, `LC_MONETARY`, `LC_NUMERIC`, `LC_TIME` | Each is a locale category of POSIX, which sets one part of the locale and overrides `LANG`. |
| `LC_ADDRESS`, `LC_IDENTIFICATION`, `LC_MEASUREMENT`, `LC_NAME`, `LC_PAPER`, `LC_TELEPHONE` | Each is a locale category that glibc adds. |
| `TERM` | The program holds the terminal, and it names the terminal's kind and what it can draw. |
| `TZ` | The C library reads the time zone from it, so local times stay the same. |

Any other name that starts with `LC_`, such as `LC_TERMINAL`, is not built
in.

On Windows, where a name matches in any ASCII case, they are:

| Name | Why it passes |
| --- | --- |
| `PATH` | The program and every program it starts are found on it. |
| `PATHEXT` | It lists the file extensions that a program name may leave out, such as `.EXE`. |
| `SystemRoot` | Windows libraries, networking among them, fail to load without the Windows directory. |
| `SystemDrive` | Tools build the paths of system directories from the drive that holds Windows. |
| `windir` | Older programs read the Windows directory from it where newer ones read `SystemRoot`. |
| `ComSpec` | A program that runs a shell command starts the command interpreter it names. |
| `TEMP` | Temporary files go to the directory it names. |
| `TMP` | Windows reads it before `TEMP` when it chooses the directory of temporary files. |
| `USERPROFILE` | It names the home directory, where tools find their configuration. |
| `USERNAME` | Tools read the name of the person who runs them from it. |
| `APPDATA` | Tools keep each person's roaming configuration under the directory it names. |
| `LOCALAPPDATA` | Tools keep each person's caches and local data under the directory it names. |

The Windows list is not tested against a real child process, because the
project's CI runs its tests on Linux and macOS only. A program on Windows
may need a variable that the list leaves out, such as `ProgramFiles`, and
the application then declares it with `source = "inherited"`.

`starmap run --only-declared -- <program>` starts the program with an
environment of only declared variables: each declared variable that has a
value, each member of a declared family that is set, and each built-in
variable that the shell sets. The program inherits nothing else, so a read
of an undeclared variable finds it unset, and a test that depends on that
variable fails. Code that falls back to a default for an unset variable
still passes, so `starmap check` is the command that finds the undeclared
variables that `src` reads. An application that needs another variable of
the shell, such as `SSH_AUTH_SOCK`, declares it with
`source = "inherited"`. A file may declare a built-in name to give it a
type, and the program then receives the checked value, or no value when the
check leaves the variable unset. `starmap run` adds `TRACEPARENT` and
`TRACESTATE` when its usage log records the run, as it does without the
flag. The flag is off by default, and `starmap run` without it lets the
program inherit every variable of the shell. `starmap explain` without a
name lists the built-in variables of its platform in its note. In the Rust
API, `Environment::apply_only_declared` builds the same environment on a
`Command` from the variables and the list that the caller passes.
