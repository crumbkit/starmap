# Glossary

This page names each starmap concept once. Where a `starmap.toml` and the
Rust API spell a concept differently, the entry gives both spellings.

## name

A variable's name is the key of its table in `starmap.toml`, as in
`[variables.SHELF_PORT]`. A name starts with an ASCII letter or an
underscore and holds only ASCII letters, digits and underscores, so it
matches `[A-Za-z_][A-Za-z0-9_]*`. A name keeps the case it is written in,
which lets a file declare a variable that tools read in lower case, such as
`[variables.https_proxy]`. starmap matches a name exactly, so `HTTPS_PROXY` and `https_proxy` are
two variables, and a file may declare both. On Windows, where environment
names ignore case, such a pair is one variable, so a file for a Windows
application should declare only one of them. The parser refuses any other name
with `starmap::spec::bad_name`. The Rust API names it `starmap::Name`. A
family key and a group name have their own rules, which the `family` and
`group` entries give.

## type

The `type` field of a variable in `starmap.toml` states what the variable's
value is. The Rust API names it `starmap::Type`, and `Variable::value_type`
returns it.

The field takes one of the words `path`, `port`, `url`, `socket-address`,
`boolean` and `string`, or a table with one key:

- `{ path = { absolute = true } }` is a path that must be absolute. A
  relative path, including an empty one, then counts as unset.
- `{ integer = { min = 1, max = 100 } }` is a whole number from `min` to
  `max`, both included.
- `{ enumeration = ["dev", "prod"] }` is one of the listed values.
- `{ enumeration = "log-level" }` is one of the values of the named
  enumeration `log-level`, which the next entry describes.
- `{ url = { schemes = ["postgres", "postgresql"] } }` is a URL whose scheme
  is one of the listed schemes. Each scheme is written in lower case, and a
  value's scheme matches in any case. `{ url = {} }` means the same as
  `url`. A url value reaches the child process serialized as the WHATWG URL
  Standard writes it, so `HTTPS://Library.Example` arrives as
  `https://library.example/`.
- `{ string = { pattern = "[0-9a-f]{40}" } }` is Unicode text that the
  pattern matches as a whole. `{ string = {} }` is the same type as the word
  `string`, which takes any Unicode text.
- `{ boolean = { true = ["1", "yes"], false = ["0", "no"] } }` is a boolean
  that takes only the listed spellings, which the paragraph on booleans
  below describes.

- `{ bytes = { encoding = "base64", length = 32 } }` is bytes written as
  text in an encoding, whose length after decoding is exactly `length`, or
  at least `min-length` when the table sets that key instead. A bytes table
  takes exactly one of the two lengths.

The word `socket-address` takes only an IP address and a port, such as
`127.0.0.1:8080` or `[::1]:8080`, and refuses a host name, such as
`localhost:8080`.

The word `boolean` reads the eight words `1`, `true`, `yes` and `on` as
true and `0`, `false`, `no` and `off` as false, in any mix of ASCII case,
and the value reaches the child process as `true` or `false`. A boolean
table declares its own spellings for an application that reads other
words. The table needs both a `true` list and a `false` list. A value
matches a spelling exactly, so `yes` in a list does not accept `YES`, and
the eight words are accepted only where a list holds them. The value
reaches the child process in the spelling it was set in, and a default is
one of the spellings. The parser refuses an empty list, an empty spelling
and a spelling listed twice, in one list or in both, with
`starmap::spec::empty_enumeration`. A value that is no listed spelling
fails with a text such as
`the value is not one of 1, yes for true and 0, no for false`. The Rust API
names the lists `starmap::Spellings`, holds them in `Type::Boolean`, and
holds a value read through them as `Value::Spelled`, which a `bool` field
reads.

A bytes type's `encoding` is `hex`, `base64` or `base64url`. `hex` takes two
digits per byte in upper or lower case. `base64` is RFC 4648 section 4 with
its padding required, and `base64url` is RFC 4648 section 5 with all its
padding or none, and partly padded text is refused. Each encoding refuses
whitespace. A length runs from 1 to 1024 bytes, and the parser refuses one
outside that range with `starmap::spec::bad_bytes`. A value that does not
decode fails with the text `the value is not base64`, and one of the wrong
size with `the value does not decode to 32 bytes` or
`the value does not decode to at least 16 bytes`. Neither text holds the
value or its decoded size. A shown value is held decoded, as `Value::Bytes`,
and is written back in its encoding's one spelling: lower case hex, padded
base64 or unpadded base64url. A shown value therefore reaches the child
process in that spelling, so a value written in upper case hex arrives in
lower case, and padded base64url arrives without its padding. A withheld
value reaches the child process as it was set, so a withheld value written
in upper case hex arrives in upper case.

A generated variable may have a bytes type. Its first lookup creates as many
random bytes as the type's `length` gives, or its `min-length` when the type
sets a smallest length, and writes them in the declared encoding with that
same one spelling, so a generated value always passes its own check. The
type gives the length, so such a variable takes no `bytes` field, and the
parser refuses one beside the type with `starmap::spec::bad_bytes`. A
generated value takes 16 to 1024 bytes, so the parser also refuses a
generated bytes type whose length or `min-length` is under 16 with
`starmap::spec::bad_bytes`. A generated variable with the type `string`
takes its count from its `bytes` field, 32 without one, and is written as
unpadded base64url. A value the host already keeps is returned unchanged,
and the check after resolution refuses one whose encoding or length no
longer fits the type, naming the expected encoding and length; deleting the
kept value lets the host generate a new one. The Rust API names the rule `starmap::ByteRule`,
its encoding `starmap::Encoding`, its length `starmap::ByteLength` and the
count in a length `starmap::ByteCount`.

A pattern is written in the syntax of the Rust `regex` crate, which is close
to RE2's. It has no look-around and no backreferences, and matching takes
time linear in the value's length. A pattern that another implementation
must read should keep to the syntax that both the `regex` crate and RE2
accept. starmap anchors the pattern as `\A(?:pattern)\z`, so it matches the
whole value, and `^` and `$` are allowed and unnecessary. A pattern holds at
most 1024 bytes. The parser refuses a longer pattern, and one that the
`regex` crate does not compile within its default size limit, with
`starmap::spec::bad_pattern`, which quotes the pattern. A value that does not
match fails with the text `the value does not match the pattern <pattern>`,
which never holds the value. A refusal of a shown variable quotes the value
after that text, and a refusal of a withheld one never does, as the
`withheld` entry says. `starmap run` refuses such a value, and
`starmap explain` marks it invalid. A pattern that sets the `x` flag and ends
inside a `#` comment is refused, because the comment would hide the anchors;
ending the comment with a newline fixes it. The Rust API names the pattern
`starmap::Pattern`.

`Type::parse` reads a raw value in the type and returns a `Value`, nothing
when the value counts as unset, or a `TypeError` when the value does not fit
the type. `starmap explain` and
`starmap diff` print a variable's type under the name `type`.

## Unicode

A value that is not valid Unicode is refused with the text
`the value is not unicode text` by every type except `path`, which holds the
operating system's value as it is. A withheld variable always refuses such a
value. On Unix an environment value is bytes, and a value that is not UTF-8
is not Unicode. On Windows a value that holds an unpaired surrogate is not
Unicode.

Each place a value comes from follows the rule:

- The process environment is checked by each variable's type. A variable
  whose name is not Unicode is ignored, as an undeclared name is.
- A `.env` file must be UTF-8 as a whole, or `starmap run` and
  `starmap verify` refuse it as unreadable.
- `starmap run --set` takes only Unicode text, and refuses an argument that
  is not before it reads the spec.
- A value from a resolver or a provider is text, so it is always Unicode.
- A mode variable whose value is not Unicode leaves its local default to
  decide the mode, and the check then refuses the value.

Output that prints a value that is not Unicode replaces each invalid
sequence with U+FFFD. `starmap explain` prints a shown value that way, and
the refusal of a shown variable quotes it that way. A withheld value is
never printed or quoted. No test builds a value that is
not Unicode on Windows; the rule there follows from Rust's `OsStr::to_str`.

## enumeration

An enumeration type takes one of a fixed list of values. Each value is text
that is not empty and holds no whitespace. A variable writes the list inline,
as `type = { enumeration = ["dev", "prod"] }`, or names an enumeration that
the file declares, as `type = { enumeration = "log-level" }`. The Rust API
names the type `Type::Enumeration` and its values `starmap::Choices`.

A file declares a named enumeration in a top-level table, with each value as
a key and a description of that value as the key's value:

```toml
[enumerations.log-level]
debug = "Logs every request and its timing."
info = "Logs each request once."
warn = "Logs only failures and slow requests."
```

The values keep the file's order. A name starts with a lower case ASCII
letter and holds only lower case ASCII letters, digits and hyphens; the Rust
API names it `starmap::EnumerationName`. Every value has a description, which
follows the rules of `purpose`. The parser refuses a bad name, a value with
whitespace and an empty or non-text description with
`starmap::spec::bad_value`, a description of `?` with
`starmap::spec::guess`, and an empty table with
`starmap::spec::empty_enumeration`. A variable that names an enumeration the
file does not declare fails with `starmap::spec::enumeration_undeclared`.
Any number of variables may share one named enumeration, and a file may
declare one that no variable uses. An inline list has no descriptions.

A named enumeration follows every rule of an inline one: a default must be
one of its values, and a withheld variable cannot have it as its type. The
canonical form writes each `[enumerations.<name>]` table after `[mode]` and
before the variables, in name order, so renaming an enumeration or changing
a description changes the digest. `Spec::enumerations` lists the named
enumerations, `Choices::name` returns a named enumeration's name, and
`Choices::description` returns a value's description. `starmap explain`
prints the type as `log-level: one of debug, info, warn`, and its `--long`
column `values` lists each value with its description. `starmap diff`
reports a changed description as a change of `values`.

## withheld

Withheld is how a variable's value is shown. A variable states it with
`show = "withheld"`, and the Rust API spells it `Show::Withheld`. The other
word is `shown`, which is `Show::Shown`.

A withheld value is held in a `starmap::Secret`, whose `Debug` prints
`Secret(••••••••)` whatever the value. `starmap explain` prints eight dots
in place of a withheld value and gives it no text in JSON. A withheld
variable has no default, because a default would sit in `starmap.toml` in
plain text, and its type is `string`, with or without a pattern, or
`bytes`. A check reports a withheld value that does not match its pattern by
naming the pattern alone, and one that does not decode or has the wrong size
by naming the encoding or the length alone. A check holds the bytes that a
withheld bytes value decodes to in a `starmap::SecretBytes`, whose memory is
zeroed when it is dropped, beside its text, and `Environment::apply` gives a
child the text. A refusal of a shown variable's value quotes the value after
its reason, as in `SHELF_PORT: the value is not a port from 1 to 65535 (the
value is "80a")`, and a refusal of a withheld variable's value never quotes
it. The quote holds the first 64 characters of the value and then `…` when
the value is longer, and it is written as a JSON string, so a quote, a
backslash or a newline in the value is escaped. The parser refuses a withheld
variable that breaks either rule.

The parser also forces `show = "withheld"` on every variable whose source is
`secret` or `generated`, and it refuses `show = "shown"` on them. A variable
with any other source, which is `setting`, `inherited` or `provided`, can be
withheld too. Such a variable gets its value as any other variable of its
source does: from the shell, from `.env` beside the spec or from `--set`, from
its path when a `setting` has a `bind`, or from a provider. Starmap does not
ask for it at a terminal. Only a `secret` with no `bind` is asked for there.
A withheld variable is kept out of output although it is not a secret in the
sense of the next entry.

## secret

Secret names a source: `source = "secret"` in `starmap.toml`, and
`Source::Secret` in the Rust API. A `secret` variable is always withheld. Its
optional `bind` is a `one-password` reference that a resolver reads the value
from, with an optional `cache = false` that keeps the value out of any cache
of resolved values.

A secret differs from a withheld `setting`. The word `secret` says where the
value comes from, and `withheld` says only how the value is shown. A
`setting` takes only a `path` bind, which is a template that a host expands
into the value.

`starmap::Secret` is the Rust type that holds any withheld value, whichever
source the value comes from.

## provided

Provided has two spellings in a `starmap.toml`, and they sit in different
places.

- The source is the word `provided` in a variable's `source` field:
  `source = "provided"`. The Rust API spells it `Source::Provided`.
- The bind key is `provided` inside the variable's `bind` table, as in
  `bind = { provided = "multiverse/port", process = "api" }`. Its value is a
  provider kind written `<host>/<kind>`, and the other keys of the table are
  qualifiers that tell the provider which value to supply. The Rust API spells
  the whole bind `ProvidedRef`, and the kind `ProviderKind`.

A source of `provided` needs a bind with the `provided` key, and a bind with
the `provided` key is allowed only on a source of `provided`. A spec that
pairs them any other way fails with `starmap::spec::bind_mismatch`. To tell
the two apart, look at the key: the source is the value of `source`, and the
bind key is a key inside `bind`.

## Unset, UnsetRule and the unset field

The `unset` field of a variable in `starmap.toml` says what happens when the
variable has no value. It is one of the words `required` and `optional`, or
a table that has either `local` (one of those words) or `default` (text
that the variable's type reads), and an optional `production` (one of those
words).

`Unset` is the Rust enum for the rule in one mode, with the variants
`Required`, `Optional` and `Default(Value)`.

`UnsetRule` holds an `Unset` for local mode and one for production mode.
`UnsetRule::in_mode` returns the rule of a mode, and `Variable::unset`
returns a variable's `UnsetRule`. When the file states no `production`, the
production rule equals the local one. A stated `production` is `required`
or `optional`, because a production rule takes no default of its own.

An empty value counts as unset by default, wherever it comes from: the
process environment, `.env`, `--set`, a provider or a resolver. So `FOO=`
gives a variable its default, leaves an optional variable unset, and leaves
a required variable missing. An empty value in a later layer does not hide
a value from an earlier one, so `FOO=` in the shell leaves the value that
`.env` gives `FOO` in place. `starmap::capture` binds nothing for an empty
value, and `check` treats an empty bound value as unset before any type
reads it. A variable that reads its presence, and a variable declared with
`empty = "value"`, are the two exceptions, which the next two entries
describe.

## presence

Some programs read only whether a variable is set. `NO_COLOR` turns colour
off when it is set to any value, an empty one included. Such a variable is
declared with `presence = true` beside `type = "boolean"`:

```toml
[variables.NO_COLOR]
purpose = "Turns colour off when it is set."
type = "boolean"
presence = true
unset = "optional"
show = "shown"
source = "inherited"
```

Any value sets the variable and reads as true, so `NO_COLOR=`,
`NO_COLOR=1` and `NO_COLOR=false` are all true. The variable reads as
false when it is absent. The empty value counts as set for this variable
only, in every layer, so `NO_COLOR=` in the shell replaces a value that
`.env` gives it. The child process receives the value exactly as it was
set, and the variable stays unset in the child when it is absent.

A struct field that reads the variable is a `bool`, because the variable
always reads as true or false, and `starmap-test` reports an `Option<bool>`
field. A required variable that reads its presence is missing when it is
absent. In a group, the variable counts as set only when it has a value.

The parser refuses `presence = true` with `starmap::spec::bad_value`
beside a type other than the word `boolean`, beside a boolean table that
declares spellings, and beside a default. A family does not take the key.
`Variable::presence` returns the field, and `starmap explain` shows the
type as `boolean (true when set to any value)`. A variable that reads its
presence counts an empty value as a value, so `Variable::empty` returns
`Empty::Value` for it, and the parser refuses an `empty` field beside
`presence = true`.

## empty

The optional `empty` field of a variable or a family in `starmap.toml` says
what an empty value, such as the value of `FOO=`, counts as. It takes one
of the words `unset` and `value`. Without the field, an empty value counts
as unset, as `empty = "unset"` states and the `Unset` entry describes. With
`empty = "value"`, an empty value is a value, which the variable's type
reads:

```toml
[variables.SHELF_WORKERS]
purpose = "How many catalogue workers run."
type = { integer = { min = 1, max = 64 } }
unset = { default = "5" }
empty = "value"
show = "shown"
source = "setting"
```

Each type reads the empty text as it reads any other text. A string reads
it as `""`, and a string with a pattern matches the pattern against it.
Bytes read it as no bytes, which a length rule may refuse. A path reads it
as an empty path, and an absolute path type counts it as unset, as it
counts any relative path. An integer, a port, a URL, a socket address, a
boolean and an enumeration refuse it as `Problem::Invalid`, so
`SHELF_WORKERS=` above refuses the read with `SHELF_WORKERS: the value is
not a whole number (the value is "")`. A value the type accepts is passed
to the field's check, as any other value is. A default applies only when
the variable is absent, and a required variable is satisfied by an empty
value that its type accepts.

The empty value is a value in every layer. `starmap::capture` binds it, so
an empty value in a later layer replaces an earlier one, and `FOO=` in the
shell replaces the value that `.env` gives `FOO`. `check` reads an empty
bound value from a provider or a resolver in the variable's type, and the
mode variable decides the mode by its type's reading of an empty value.

The parser refuses a word other than `unset` and `value`, and an `empty`
field beside `presence = true`, with `starmap::spec::bad_value`. The
canonical form writes `empty = "value"` right after the type, and leaves
out `empty = "unset"`, so a file without the field and a file that states
`empty = "unset"` have the same digest as before the field existed.
`starmap::Empty` is the Rust enum, with the variants `Unset` and `Value`,
and `Variable::empty` returns it. It returns `Empty::Value` for a variable
that reads its presence too, so it is the one rule that `capture`, `check`,
`mode`, `starmap run`'s `.env` layering and `starmap-resolve` consult.
`starmap explain` adds `; an empty value is a value` to the type text, and
`starmap diff` reports a change of the field `empty`.

Another implementation keeps an empty value of a variable declared with
`empty = "value"` in every layer, and passes it to the variable's type,
which accepts or refuses it as it would any other text. For every other
variable that does not read its presence, it treats an empty value as
absent. An implementation that does not know the field refuses the file,
because `starmap.toml` refuses an unknown key.

## effect

The optional `effect` field of a variable in `starmap.toml` is one sentence
that says what the application does when the variable is unset, such as
`effect = "Calls are not recorded."`. Any variable may have one. Its text
follows the rules of `purpose`: the parser refuses an empty or blank
sentence with `starmap::spec::bad_value`, and `?` with
`starmap::spec::guess`. `starmap init` does not write it.
`Variable::effect` returns the sentence, or nothing when the file states
none.

The effect counts toward the canonical form and the digest, as the purpose
does. The canonical form writes it right after `purpose`, and only when the
variable has one, so a file without effects keeps its digest.
`starmap explain --long` prints it in the `effect` column after `purpose`,
and `starmap explain --json` leaves the field out when the variable has
none. `starmap diff` reports an effect that was added, changed or removed
as a change of the field `effect`.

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

## family

A family is a set of variables whose names are chosen at run time, such as
one database url per region. A file declares one as a top-level
`[families.<PREFIX>]` table that takes the fields of a variable table, and
every member shares them:

```toml
[families.SHELF_DB_URL]
purpose = "The database of one region, keyed by the region's code."
type = "url"
unset = "optional"
show = "shown"
source = "setting"
```

A member is a variable whose name is the prefix, an underscore and a key,
such as `SHELF_DB_URL_EU` with the key `EU`. The prefix follows the rule of
a variable name. A key starts with an upper case ASCII letter or a digit
and holds only upper case ASCII letters, digits and underscores, and a
member's whole name has at most 128 bytes. A family's keys are open, so any
key is a member, unless the file lists them with `keys = ["ACME",
"GLOBEX"]`. A listed family's members are exactly its keys, and a value
whose key it does not list is the finding `Problem::UnlistedKey`, which
`starmap run` and `starmap verify` report with the code
`starmap::family::unlisted_key`. A
listed key that breaks the key rule fails with `starmap::spec::bad_value`.

No family has a default, because a default would apply to keys that nobody
names. An open family is optional in every mode, because starmap cannot
know which keys it must have. A listed family may be required, in every
mode or per mode, and each listed key whose member is unset is then
`Problem::Missing`, which names the member. A family's source is a setting
without a bind, or inherited, because a secret, generated, provided or
bound variable needs one bind per member. A family may be withheld, with
the type string.

`starmap::spec::bad_family` refuses a default, a required open family, an
empty, repeated or overlong key list, a refused source, a declared variable
that is a member of a family, and two families whose prefixes would share a
member, such as `SHELF_DB` and `SHELF_DB_URL`. The prefix test ignores
listed keys, so each name has one declaration however the keys change. A
group may not name a family's prefix or member.

`capture`, `.env` and `--set` take every member's value, and `check` checks
each in the family's type after the declared variables, in name order. A
finding names the member. `starmap check` counts a read of a member's name
as declared, unless its key is one that a listed family does not list.
Families count toward the canonical form and the digest, which writes each
family after the groups and before the variables, in prefix order, with
its listed keys last and in key order, so reordering the keys keeps the
digest. The Rust API names a family's declaration
`starmap::FamilyDeclaration`, and `Spec::families`, `Spec::family` and
`Spec::declared` read it. A struct field reads a family with
`#[starmap(family = "SHELF_DB_URL")]` into a `starmap::Family<T>`, which
holds each set member's value under its key, in key order.

## group

A group is a set of variables that must be set together or not at all,
such as the account, key and secret of one external service. A file
declares one as a top-level table with one field, `variables`:

```toml
[groups.mirror]
variables = ["SHELF_MIRROR_ACCOUNT", "SHELF_MIRROR_KEY", "SHELF_MIRROR_SECRET"]
```

A group name starts with a lower case ASCII letter and holds only lower
case ASCII letters, digits and hyphens, as an enumeration name does, and a
bad name fails with `starmap::spec::bad_value`. A member that the file does
not declare fails with `starmap::spec::group_undeclared`, which names the
group and the variable. `starmap::spec::bad_group` refuses a group with
fewer than two members or a repeated member, a variable in two groups, and
a member with a default or a generated value, because a default or a
generated value always counts as set. It also refuses a group that names
the prefix of a family or a member of one, because families cannot join
groups, and it checks this before it checks that the member is declared.
The Rust API names a group
`starmap::Group` and its name `starmap::GroupName`. `Spec::groups` lists
the groups in name order, `Spec::group` returns one by name, and
`Spec::group_of` returns the group a variable belongs to.

`check` applies the rule after it has read each variable. A member counts
as set when the check holds a value for it, so `FOO=` counts as unset,
unless the variable reads its presence. When
at least one member is set and another is unset, each unset member that
has no finding of its own gets `Problem::GroupIncomplete`, which names the
group and the members that are set. A member that is missing because it is
required gets only that finding. A group that is wholly unset or wholly
set passes. A member may be required in production and optional locally;
the group is then required in production and all or none locally.
`starmap run` and `starmap verify` report the finding with the code
`starmap::group::incomplete`,
and `#[derive(Env)]` refuses the read with the same text when the struct
reads the unset member, as the [scoped read](#scoped-read) entry says.

Groups count toward the canonical form and the digest, because a group
changes what `check` accepts. The canonical form writes each group after
the named enumerations and before the variables, in name order, with its
members in the file's order. A file without groups keeps its digest.
`starmap explain --long` prints the variable's group in the `group`
column, and `starmap explain --json` leaves the field out for a variable
without one. `starmap diff` reports a variable that joins, leaves or
changes group as a change of the field `group`.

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

## pointer

A pointer is a `starmap.toml` that names the file that declares the
variables, in place of declaring them itself. A file is a pointer when its
top level has the key `spec`. The Rust API names it `starmap::Pointer`, and
`Pointer::parse` returns it, or nothing for a file without `spec`.

```toml
spec = "config/environment.toml"
src = ["src"]
dotenv = ".env"
```

Each path is relative to the directory of the pointer file. `spec` is the
declaration file. `src` lists the directories whose source `starmap init`
and `starmap check` scan, is `["src"]` when the pointer leaves it out, and
scans nothing when it is an empty list.
`dotenv` is the file that `starmap run` reads values from, and is `.env`
when the pointer leaves it out. `starmap init`, `check`, `explain`, `diff`
and `run` follow a pointer as if `--spec` named the declaration file, and
`#[derive(Env)]` embeds the declaration file and names it in
`Env::SPEC_FILE`. `starmap run` keeps the pointer's directory as the
checkout.

`spec` and each entry of `src` take a path without control characters, line
or paragraph separators, or format characters such as the soft hyphen. A
pointer that holds one fails with `starmap::spec::bad_path`, and the error
shows the character as a code such as `\u{a}`. The zero-width non-joiner and
joiner are allowed, because some scripts and emoji need them. starmap's text
output shows those two, and a control or format character in any other path,
as a code.

A file either points or declares. A pointer that also has `variables`,
`groups` or `mode` fails with `starmap::spec::pointer_declares`. A pointer reached where
a declaration file belongs, such as the file that another pointer names,
fails with `starmap::spec::pointer_chain`, so starmap follows at most one
pointer. A pointer has no digest of its own, and `starmap check` prints the
digest of the declaration file.

## Clippy entries

The Clippy entries are four `disallowed-methods` entries in an
application's `clippy.toml`, one for each of `std::env::var`,
`std::env::var_os`, `std::env::vars` and `std::env::vars_os`. With them,
Clippy refuses a call of those methods in the application's own code, so
the code reads the environment only through the struct that derives `Env`.
The derive's generated `Env::load` carries the `#[expect]` that lets it
make the one read.

```toml
disallowed-methods = [
    { path = "std::env::var", reason = "read the environment through the struct that derives starmap::Env, whose variables starmap.toml declares" },
]
```

Clippy applies the entries to every target of the crate, so it also
reports a read in a build script or a test, which starmap's scan skips. A
read there, such as `OUT_DIR` in `build.rs`, takes
`#[expect(clippy::disallowed_methods, reason = "...")]`.

starmap requires the entries for the crate of each `.rs` file that its scan
reads. The crate's directory is the nearest directory above the file that
holds a `Cargo.toml`, however far above, so `src = ["."]` and
`src = ["crates"]` reach the crate of each file. A file with no
`Cargo.toml` above it belongs to the spec's directory. The file that holds the entries is the one that Clippy
reads for the crate: `.clippy.toml` or `clippy.toml` in the crate's
directory, or else in the nearest directory above it that has one. Clippy
reads that one file and merges no other, so a crate with a `clippy.toml` of
its own needs the entries there. Clippy skips a directory that has one of
those names, and starmap does too. starmap does not read
`CLIPPY_CONF_DIR`, so an application that sets it keeps the entries in the
file that this search finds as well.

starmap follows the crate's path as Cargo names it, without resolving
symbolic links in it, because Clippy walks up the manifest directory that
Cargo gives it in the same way. When a workspace member's directory is a
symbolic link to a directory elsewhere, starmap looks for the
`clippy.toml` above the link, where Clippy reads it, and not above the
directory that the link leads to.

The search for a `clippy.toml` stops at the repository's root, which is
the nearest directory at or above the crate's directory that holds `.git`.
Without a repository, the search stops at the root of the crate's Cargo
workspace, which is the nearest directory at or above the crate's
directory whose `Cargo.toml` has a `[workspace]` table. Without a
workspace either, starmap reads only the crate's directory. starmap never
reads or edits a `clippy.toml` above the directory where the search stops,
although Clippy does read one there. The `clippy.toml` that init writes is
nearer to the crate, so Clippy then reads it in place of the file above,
and a setting that only the file above holds no longer applies to the
crate.

`starmap init` adds each missing entry after the entries that a file
lists, and keeps the file's other entries, comments and layout, and its
mode when the file is the user's own with one link. It
writes through a symbolic link to the file that the link names, and its
messages name that file. When no directory has a file, init writes
`clippy.toml` beside the spec when the spec's directory is the crate's
directory, or a directory above it where the search reaches, and in the
crate's directory otherwise. `starmap init --clippy`
adds only these entries and leaves the spec alone, for an application whose
spec exists. It lists no variable, and says what it did to each file in
the note of its output. An entry counts as
present when it is a string that holds the method's path or a table whose
`path` holds it, in an array or in `[[disallowed-methods]]` tables,
whatever its reason.

`starmap check` fails with `starmap::clippy::unbanned` for each file that
lacks an entry. A `clippy.toml` that cannot be read, is over 256 KiB, is
not UTF-8 text or valid TOML, or whose `disallowed-methods` is not an
array, fails both commands with `starmap::clippy::invalid`, and neither
command rewrites it. A symbolic link that leads to no file, or back to
itself, cannot be read. When the scan reads no `.rs` file, as in an
application written in another language, check requires no entries and
init writes no `clippy.toml`.

## tool table

A tool table is a `[tool.<name>]` table, where a tool such as a generator,
a linter or a host keeps settings of its own in the file that starmap reads.
A file that declares variables may hold tool tables at its top level and in
each variable, as `[tool.codegen]` and `[variables.SHELF_PORT.tool.codegen]`,
and a pointer may hold them at its top level. The Rust API names one
`starmap::ToolTable`, which holds its keys and values as the text of a TOML
document. `Spec::tool`, `Variable::tool` and `Pointer::tool` return the
table of one tool, and `tools` lists them in name order.

starmap checks only that `tool` is a table whose values are tables, and
refuses any other value with `starmap::spec::bad_value`. It never reads the
keys inside a tool table. The canonical form and the digest leave tool
tables out, so an edit to a tool table never changes a file's digest, and
`starmap explain`, `check`, `diff` and `init` print the same output for a
file with tool tables as for the same file without them. starmap never
merges a pointer's tool tables into those of the file it names.

## canonical form

The canonical form of a `starmap.toml` is the TOML text that
`Spec::to_toml` writes, and the [digest](#digest) is its hash. Two files
that differ only in layout, comments, the order of fields, string quoting,
tool tables or the spelling of equal values have the same canonical form.
Another implementation writes the same bytes by the rules below, and the
`parse` [conformance cases](#conformance-case) compare its output with
`canonical.toml` byte for byte.

The text is UTF-8 with `\n` line endings. It holds these tables in this
order, each only when the file declares something that goes in it:

1. `[mode]`, with `variable` and then `production`, whose values keep the
   file's order.
2. One `[enumerations.<name>]` table for each named enumeration, in name
   order. Each value of the enumeration is a key, in the file's order, and
   its description is the key's value.
3. One `[groups.<name>]` table for each group, in name order, whose
   `variables` lists the members in the file's order.
4. One `[families.<prefix>]` table for each family, in prefix order, with
   the fields of a variable and then, for a listed family, `keys` in key
   order.
5. One `[variables.<name>]` table for each variable, in the file's order.

Name order, prefix order and key order are the byte order of the text. The
form writes no header for `[enumerations]`, `[groups]`, `[families]` or
`[variables]` themselves, and it writes no comments and no tool tables.
Each table is its header line, such as `[variables.SHELF_PORT]`, followed by
one `key = value` line for each field. An empty line comes before each
header except the first. Every line ends with `\n`, the last one included,
and a file that declares nothing has the empty text as its canonical form.

A variable's fields, and a family's, come in this order:

| Field | When the form writes it |
| --- | --- |
| `purpose` | Always. |
| `effect` | When the file states one. |
| `check` | When the file states one. |
| `type` | Always. |
| `presence` | As `presence = true`, only when it is true. |
| `empty` | As `empty = "value"`, only when it is `value`. |
| `unset` | Always. |
| `show` | Always. |
| `source` | Always. |
| `bind` | When the variable has one. |
| `bytes` | For a generated variable whose type is not bytes, always, and as `bytes = 32` when the file states no count. |
| `keys` | For a listed family. |

A type is written as its word when it has one, so `{ path = { absolute =
false } }`, `{ url = {} }` and `{ string = {} }` are written `path`, `url`
and `string`. Every other type is an inline table: `{ path = { absolute =
true } }`, `{ integer = { min = 1, max = 100 } }`, `{ enumeration =
"log-level" }` for a named enumeration, `{ enumeration = ["dev", "prod"] }`
for an inline one, `{ bytes = { encoding = "hex", length = 32 } }` with
`min-length` in place of `length` for a smallest length, `{ url = { schemes
= ["postgres", "postgresql"] } }`, `{ string = { pattern = "[0-9a-f]{40}" }
}` and `{ boolean = { true = ["1", "yes"], false = ["0", "no"] } }`. Each
list keeps the file's order.

An unset rule without a default whose production rule equals its local rule
is written as the word `required` or `optional`. Any other rule is an
inline table that starts with `default` or `local` and ends with
`production` when the production rule differs from the local one, as in
`{ default = "8080" }`, `{ default = "8080", production = "required" }` and
`{ local = "optional", production = "required" }`. A default of any type
other than path is written as the text that the variable's type gives the
child for that value, so the default `YES` of the word `boolean` is written
`true`, and an upper case hex default of a bytes type is written in lower
case.

A path default is written from the path's components, as Rust's
`Path::components` reads them on Unix. A run of `/` separators becomes one
`/`, a trailing `/` is dropped, a `.` component is dropped unless it is the
first component of a relative path, and a `..` component is kept. So
`data//books/` and `data/./books` are written `data/books`, `./data` stays
`./data`, and `data/../books` stays `data/../books`. The child receives a
path default exactly as the file spells it, so the child of `data//books/`
gets `data//books/` and the child of `/./data` gets `/./data`, while the
canonical form writes them from their components as `data/books` and
`/data`. On Windows starmap joins the components with `\`, so there a path
default that has more than one component has a different canonical form.

A bind is an inline table. A setting's is `{ path = "<template>" }`. A
secret's is `{ one-password = "<reference>" }`, followed by `cache = false`
only when the bind keeps the value out of every cache, so `cache = true` is
left out. A provided variable's is `{ provided = "<host>/<kind>" }`
followed by its qualifiers in key order.

Each value is written in one spelling. An integer is written in decimal,
with `-` before a negative one, and a boolean as `true` or `false`. An array
is written as `["dev", "prod"]`, with `, ` between its elements and no
space inside the brackets. An inline table is written as `{ min = 1, max =
100 }`, with one space inside each brace and `, ` between its entries. Each
`=` has one space on each side.

A string is written in the first of these forms that fits it. A control
character here is one of U+0000 to U+001F, or U+007F.

1. `"..."`, when the text holds no `"`, no `\`, no newline and no control
   character other than tab. A tab is written as `\t`.
2. `'...'`, when the text holds no `'`, no newline and no control character
   other than tab. The text is written as it is, so a text that holds `"`
   or `\` and no `'` is written as a literal string, as in
   `'The directory, such as "C:\shelf", that holds the catalogue.'`.
3. `"""..."""`, when the text holds no `\`, no run of three or more `"`, and
   no control character other than tab and newline. A tab is written as
   `\t`. So a text that holds both kinds of quote and no `\` is written
   as in `"""The reader's "home" shelf."""`.
4. `'''...'''`, when the text holds no run of three or more `'` and no control
   character other than tab and newline. The text is written as it is, as
   in `'''The reader's "home" directory, such as C:\home.'''`.
5. `"..."` with escapes, or `"""..."""` with escapes when the text holds a
   newline. The escapes are `\\` for a backslash, `\b`, `\t`, `\f` and
   `\r`, `\n` in a `"..."` string, `\"` for each `"` in a `"..."` string
   and for each `"` that would make a run of three in a `"""..."""` string,
   and `\u` followed by four upper case hex digits for every other control
   character.

In forms 3, 4 and 5, a text that holds a newline is written with a newline
right after the opening `"""` or `'''`, and each newline of the text is
written as a newline.

A key is written bare when it is not empty and holds only ASCII letters,
digits, `-` and `_`, as every variable name, prefix, field name, group name
and enumeration name is. Any other key, such as an enumeration value that
holds a `.`, is written as `"..."` when it holds no `"`, no `\` and no
control character other than tab, as `'...'` when it holds no `'` and no
control character other than tab, and otherwise as `"..."` with the escapes
of form 5.

## digest

The digest of a `starmap.toml` is `sha256:` followed by the 64 lower case
hex digits of the SHA-256 hash of the UTF-8 bytes of its
[canonical form](#canonical-form), the final `\n` included. Files with the
same canonical form have the same digest. Reordering the variables changes
the digest, because the canonical form keeps the variables in the file's
order. Layout, comments, the order of fields, string quoting and tool
tables do not change it. A file that declares nothing has the digest of
the empty text,
`sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`.
The Rust API names it `starmap::Digest`, and `Spec::digest` returns it. A
pointer has no digest of its own.

## conformance case

A conformance case is one directory under the repository's `conformance/`
directory that pins one result of the `starmap.toml` format. A `parse` case
gives a file and its digest and canonical form, or the codes of the
problems that refuse it. A `check` case gives a file and an environment,
and the mode and the text each variable gives the child, or the variable
and code of each refusal. Messages and spans are not part of a case, so
another implementation may word and place them for itself.
[The conformance README](../conformance/README.md) gives the layout, which
is version 1, and how to run the cases from another language. starmap's
test suite runs every case, and a test fails when a `starmap::spec::*` code
other than `starmap::spec::too_large` has no `parse` case. The
[canonical form](#canonical-form) and [digest](#digest) entries give the
rules that the digest cases check, and the README gives the order in which
the parser reports problems.
