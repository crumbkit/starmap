# Glossary

The glossary names each starmap concept once. Where a `starmap.toml` and the
Rust API spell a concept differently, the entry gives both spellings. The
glossary was one page, docs/glossary.md, until its entries moved to the
pages below; each entry kept its heading, so a link to an entry names its
new page and the same anchor.

- [Names, types and Unicode](names-and-types.md) covers how a variable is
  named, the types its `type` field takes, and how values that are not
  Unicode are handled. Entries: [name](names-and-types.md#name),
  [type](names-and-types.md#type), [Unicode](names-and-types.md#unicode).
- [Enumerations, withheld values, secrets and provided
  values](enumerations-and-secrets.md) covers named and inline enumerations,
  values that are withheld from output, and the `secret` and `provided`
  sources. Entries: [enumeration](enumerations-and-secrets.md#enumeration),
  [withheld](enumerations-and-secrets.md#withheld),
  [secret](enumerations-and-secrets.md#secret),
  [provided](enumerations-and-secrets.md#provided).
- [Unset, presence, empty and effect](unset-and-empty.md) covers what
  happens when a variable has no value, is only tested for presence, or is
  set to an empty value. Entries: [Unset, UnsetRule and the unset
  field](unset-and-empty.md#unset-unsetrule-and-the-unset-field),
  [presence](unset-and-empty.md#presence),
  [empty](unset-and-empty.md#empty), [effect](unset-and-empty.md#effect).
- [Checks, scoped reads, deferred fields and flag overrides](reading.md)
  covers how an application reads its variables: its own checks, reads of
  some of a file's variables, fields checked where they are used, and
  command-line flags that replace a value. Entries:
  [check](reading.md#check), [scoped read](reading.md#scoped-read),
  [deferred](reading.md#deferred), [flag
  override](reading.md#flag-override).
- [Families and groups](families-and-groups.md) covers sets of variables
  whose names are chosen at run time, and sets that must be set together.
  Entries: [family](families-and-groups.md#family),
  [group](families-and-groups.md#group).
- [Env files and built-in variables](env-files.md) covers the env files that
  give variables their values, and the variables that
  `starmap run --only-declared` passes without a declaration. Entries: [env
  file](env-files.md#env-file), [built-in
  variable](env-files.md#built-in-variable).
- [Pointers, Clippy entries, tool tables and conformance cases](files.md)
  covers files that point to another `starmap.toml`, the Clippy entries that
  disallow other reads, tables kept by other tools, and the conformance
  cases. Entries: [pointer](files.md#pointer), [Clippy
  entries](files.md#clippy-entries), [tool table](files.md#tool-table),
  [conformance case](files.md#conformance-case).
- [Canonical form and digest](canonical-form.md) covers the TOML text that
  `Spec::to_toml` writes and the hash of it. Entries: [canonical
  form](canonical-form.md#canonical-form),
  [digest](canonical-form.md#digest).
