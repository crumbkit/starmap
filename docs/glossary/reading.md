# Checks, scoped reads, deferred fields and flag overrides

These entries of the [glossary](README.md) cover how an application reads
its variables: its own checks, reads of some of a file's variables, fields
checked where they are used, and command-line flags that replace a value.

## check

A check is a rule of the application that its own code decides, such as a
port above 1024. A field of a struct that derives `Env` names its check
function with `#[starmap("SHELF_PORT", check = unprivileged)]`. The
function takes a reference to the field's type without its `Option`. A
shown field's check returns `Result<(), String>`, and a withheld field's
check returns `Result<(), &'static str>`, so the reason it gives cannot
hold the secret. A function of another signature fails to compile.

`Env::from_vars` runs each check inside the same pass as the built-in
checks, on every variable that holds a value after its type and its unset
rule pass, a default included. A variable that stays unset, or whose value
its type refuses, is not passed to its check. A refused value is the
finding `Problem::Rejected` with the check's reason, among the other
findings in the spec's order, and is written as `SHELF_PORT: the port must
be above 1024`. A shown variable's value is quoted after the reason, as an
invalid value is, and a withheld variable's value never is. The check of a
[deferred](#deferred) field runs in the same pass, and its
`Problem::Rejected` finding goes into the field in place of refusing the
read.

The optional `check` field of a variable in `starmap.toml` is one sentence
that states the check for a reader, such as
`check = "The port must be above 1024."`. starmap never runs it, and other
implementations only display it. Its text follows the rules of `purpose`.
It counts toward the canonical form and the digest, as the effect does: the
canonical form writes it right after `effect`, and only when the variable
has one, so a file without check sentences keeps its digest.
`starmap explain --long` prints it in the `check` column, `starmap explain
--json` leaves the field out when the variable has none, and `starmap diff`
reports a change of the field `check`.

`starmap check` notes a field whose attribute names a check for a variable
without a check sentence, and a check sentence whose variable no field in
src checks. Each is a note on standard error and a list in the JSON
document, and neither fails the command.

## scoped read

A scoped read is a read that enforces the rules of some of a file's
variables. `Env::from_vars` and `Env::load` make a scoped read: they
enforce the rules of each variable a field of the struct reads, each
member of each family a field reads, and the mode variable. The mode
variable is always enforced, because the mode decides whether each other
variable is required. A declared variable outside that set never refuses
the read, even when it is required or its value does not fit its type, so
each command of an application can read its own struct from one
`starmap.toml`.

The read still checks every variable, and then reports only the findings
about the variables it enforces. A group's rule therefore looks at the
values of all of its members, and a `Problem::GroupIncomplete` finding
refuses the read only when it names a member the struct reads. A finding
about the variable of a [deferred](#deferred) field goes into the field
and never refuses the read.

`starmap::check` and `starmap run` check the whole file. `starmap run`
prepares the environment of a child process and does not know which
variables the child reads, so it enforces every variable.

`starmap_test::check_together` checks several structs that embed one
`starmap.toml`, given as `starmap_test::Reader::of::<Serve>()`. A declared
variable or family counts as read when any of the structs reads it, so the
file stays the one declaration for the application, and the test fails
when no struct reads a declared variable that no `Allow` entry names. Each
struct's fields are compared with their declarations as
`starmap_test::check` compares them, and each message about a field names
its struct. The structs must embed the same file, and the check panics
when they do not.

Another implementation that reads some of a file's variables enforces the
rules of those variables and of the mode variable, and reports a group's
finding only on a member it reads. A tool that prepares a whole
environment for a child process enforces every variable.

## deferred

A deferred field is a field whose variable's rules the application checks
where it uses the value. A field of type `starmap::Deferred<T>`, or
`starmap::Deferred<Option<T>>` for an optional variable, where `T` is any
type a field of one variable holds, defers every rule of its variable: the
unset rule, the type, the group rule and the field's own check. A scoped
read never refuses because of a deferred variable. The field holds the
checked value, or the `Finding` that the read would have reported, and
`Deferred::get` returns `Result<&T, &Finding>`.

The finding names the variable, holds the `Problem`, such as
`Problem::Missing` or `Problem::Invalid(TypeError::NotUrl(..))`, and quotes
a shown value as a refused read does. Its `Display` writes the same text
that a refused read writes for that variable, such as `SHELF_TOKEN is
required and has no value`. The application matches on the problem, or
uses the text, and builds its own error with its own code. Because the
unset rule is deferred too, the application chooses the order in which it
reports a bad address and a missing secret.

Two cases still refuse the read, because each is a mistake in the program.
A deferred field that reads the mode variable defers nothing, and an
invalid mode value refuses the read, because the mode decides the other
fields. A `Deferred<T>` field whose variable stays unset, because the
variable is optional, gives `ReadError::Field`, as a `T` field does; the
fix is `Deferred<Option<T>>`. `starmap_test::check` reports both. A family
field cannot be deferred, and `Family<Deferred<T>>` fails to compile.
When a field that is not deferred reads the same variable as a deferred
field, the variable is not deferred: its finding refuses the read, and the
plain field's check still applies.

Another implementation may hand a variable's finding to the application at
the point of use in place of refusing the read. The finding it hands over
is the finding that a read which did not defer the variable reports, with
the same problem, quote and text, and the mode variable is never deferred.
A tool that prepares a whole environment for a child process defers
nothing.

## flag override

A flag override is a command-line flag that replaces a variable's value for
one run. The application reads the variable only through its struct that
derives `Env`, and the flag wins when it is given. starmap has no function
for this, because the methods of `Option` cover every shown single variable.
A withheld variable should not get a flag override, because a secret on a
command line shows in the process list, and a family should not get one,
because it has no single flag:

| The field | The flag | The value the application uses |
| --- | --- | --- |
| `port: Port`, a required variable or one with a default | `Option<Port>` | `cli.port.unwrap_or(env.port)` |
| `catalogue: Option<Url>`, an optional variable | `Option<Url>` | `cli.catalogue.or(env.catalogue)` |
| `debug: bool` | a switch, `bool` | `cli.debug \|\| env.debug` |

The expression `cli.debug || env.debug` can turn the switch on but never off,
and `.or` can never clear an optional value. A flag that must be able to turn
a switch off is an `Option<bool>` with clap's `ArgAction::Set`.

`Env::load` refuses a required variable that is unset before the
application looks at any flag. A variable that is required only when its
flag is not given is therefore declared `unset = "optional"`, and the
application reports the missing value itself, as in
`cli.port.or(env.port).ok_or("pass --port or set SHELF_PORT")?`.

The field becomes an `Option<Port>`. `Env::load` and `starmap run` then
accept a missing SHELF_PORT, and `starmap explain` lists it as optional, so a
deployment that sets neither the flag nor the variable fails only at the
application's own `ok_or`. The variable's purpose text should name the flag.

The flag's value does not pass through the variable's declared type or its
field's check. Giving the flag the field's type, such as `starmap::Port`,
makes clap refuse what that type's `FromStr` refuses. The spec's further
rules, such as the allowed schemes of a URL or the range of an integer, and
the field's check do not apply to the flag's value.

A flag override replaces clap's `env` argument, as in
`#[arg(env = "SHELF_PORT")]`, which reads the variable outside the struct.
clap's help then no longer names the variable, so name it in the flag's help
text.
