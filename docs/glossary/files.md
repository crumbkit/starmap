# Pointers, Clippy entries, tool tables and conformance cases

These entries of the [glossary](README.md) cover files that point to another
`starmap.toml`, the Clippy entries that disallow other reads, tables kept by
other tools, and the conformance cases.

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

## conformance case

A conformance case is one directory under the repository's `conformance/`
directory that pins one result of the `starmap.toml` format. A `parse` case
gives a file and its digest and canonical form, or the codes of the
problems that refuse it. A `check` case gives a file and an environment,
and the mode and the text each variable gives the child, or the variable
and code of each refusal. Messages and spans are not part of a case, so
another implementation may word and place them for itself.
[The conformance README](../../conformance/README.md) gives the layout, which
is version 1, and how to run the cases from another language. starmap's
test suite runs every case, and a test fails when a `starmap::spec::*` code
other than `starmap::spec::too_large` has no `parse` case. The
[canonical form](canonical-form.md#canonical-form) and [digest](canonical-form.md#digest) entries give the
rules that the digest cases check, and the README gives the order in which
the parser reports problems.
