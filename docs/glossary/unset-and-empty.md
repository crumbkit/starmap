# Unset, presence, empty and effect

These entries of the [glossary](README.md) cover what happens when a
variable has no value, is only tested for presence, or is set to an empty
value.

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
