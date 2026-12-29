# starmap-cli

starmap-cli builds the `starmap` command, which checks, explains, compares
and runs an application's declared environment, and checks an env file
against it.

`starmap init` scans the `.rs` files under `src` for the variables that
the code reads through `std::env::var`, `std::env::var_os`, the
`#[starmap("NAME")]` field attribute and clap's `env` argument, as in
`#[arg(env = "NAME")]`, and writes `starmap.toml` with a guess for each
one. A bare clap `env` reads the upper-case form of its field's name. The
scan also counts a read through a source of variables, such as
`source.get("NAME")` in a function whose parameter's type names a type
or trait ending in `Source`, directly or through a generic bound. Each
guessed value ends in `?`, and `starmap check` refuses the file until
every guess is confirmed. `starmap check` reads
`starmap.toml` in the current directory, or the file that `--spec` names,
checks every rule of the file, fails for each variable that `src` reads and
the file does not declare, and names the mode that the shell's values
decide. `starmap verify --env-file <FILE>` checks that an env file gives
every variable a value that fits, in the mode that `--mode` names or the
file decides. It reads no value from the shell and looks up no secret, and
it prints names and line numbers of the file and none of the text after the
first `=` of a line. When the file sets a withheld variable, it gives the
line number of each name that the spec does not declare and prints none of
those names, because each can be part of a withheld value that wraps onto
more lines. `starmap explain` prints each declared variable with its type,
unset rule, source and value in the shell, and prints a withheld value as
eight dots. `starmap diff <REVISION>` compares `starmap.toml` with the file
at the same path in a git revision. It lists removed variables, changed
fields and added variables, in that order, and without `--limit` or `--all`
its text shows the first 18 changes; `--all` prints every one.
`starmap run -- <program>` resolves
every declared variable, checks the values and starts the program with each
declared variable set or removed. A value comes from `--set`, then the
shell, then the `.env` file beside the spec, then a setting's path bind,
then the default, and `.env` and `--set` never give a secret. A secret
comes from its 1Password bind, or from the shell or the Keychain when it
has none. At a terminal, `run` asks for a required secret that nothing
supplies, with hidden input, and offers to save it to the Keychain. The
program's exit code becomes `starmap`'s. The program inherits every other
variable of the shell, unless `--only-declared` is passed: the program then
receives only the declared variables that have a value, the members of
declared families that are set, and a fixed list of built-in variables that
the operating system and common tools need, such as `PATH` and `HOME`,
which `starmap explain` lists. A read of an undeclared variable then finds
it unset, so a test that depends on that variable fails, and
`starmap check` is the command that finds the undeclared variables that
`src` reads. A `starmap.toml` that holds `spec = "config/environment.toml"`
points to the file that declares the variables, with optional `src` and
`dotenv` paths beside it, and every command follows it.
[docs/commands.md](https://github.com/crumbkit/starmap/blob/main/crates/starmap-cli/docs/commands.md) is the
reference of every command. The repository's
[README](https://github.com/crumbkit/starmap) describes the project.

Licensed under either of Apache License, Version 2.0 or MIT license at your
option.
