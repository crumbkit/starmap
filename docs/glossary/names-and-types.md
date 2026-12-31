# Names, types and Unicode

These entries of the [glossary](README.md) cover how a variable is named,
the types its `type` field takes, and how values that are not Unicode are
handled.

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
