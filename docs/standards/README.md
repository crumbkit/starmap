# Standards

starmap follows the base, library, cli and child-process profiles of
[Luke Randall's Rust standards](https://github.com/crumbkit/rust-standards).
The rules and their checks live in that repository, and code and docs cite
them by ID, such as BASE-6 or LIB-1.

[rust-standards.toml](../../rust-standards.toml) is starmap's adoption map.
It names the profiles and the commit of the standards it was reviewed
against, and it holds the project's bindings, its decisions, such as the
lanes and the release profile, and any exception to a rule.

starmap also follows the crumbkit, crumbkit-process and crumbkit-skills
profiles of crumbkit's standard, which come with the crumbkit crates it
uses. [crumbkit-standards.toml](../../crumbkit-standards.toml) is that
standard's adoption map, with the same kinds of entries, and code and docs
cite its rules by ID, such as KIT-2 or KIT-PROC-1.

[standards.toml](../../standards.toml) names both maps and their indexes
under [standards/](../../standards), which trew's `scripts/write-index`
writes. The `compliance` job in ci.yml runs trew over it on main and
uploads the report that the compliance page reads, with the lane's result
for each rule that the lane checks and for the suite `gates` from
[scripts/compliance-results.sh](../../scripts/compliance-results.sh).

The pull-request lane in [ci.yml](../../.github/workflows/ci.yml) runs the
checks that a tool can make, and `cargo xtask check` runs the drift checks
that a script can make, such as the file length of BASE-21.
