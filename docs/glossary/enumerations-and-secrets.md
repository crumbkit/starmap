# Enumerations, withheld values, secrets and provided values

These entries of the [glossary](README.md) cover named and inline
enumerations, values that are withheld from output, and the `secret` and
`provided` sources.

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
