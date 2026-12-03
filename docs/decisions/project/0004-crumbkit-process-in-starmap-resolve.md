# ADR-0004. crumbkit-process in starmap-resolve

- Date: 2026-12-02
- Status: accepted
- Supersedes: ADR-0003, which it amends

## Context

ADR-0003 keeps crumbkit out of every crate but the CLI, so crumbkit's own
example application can adopt starmap without a version cycle. starmap-resolve
therefore ran `op read`, `op inject`, `getconf` and `starmap agent start`
through a runner of its own, which killed only the direct child. A process
that `op` started survived the deadline or the output limit, and could hold
the pipes open until the deadline. starmap-cli already ran git through
`crumbkit_process::run`, which starts the child in a process group of its
own, stops the whole group and reaps it.

crumbkit-process depends on no other crumbkit crate, so a library that uses
it adds no path back to crumbkit, and an application that adopts starmap
without the `one-password` feature builds none of it.

Some facts in ADR-0003 have also gone stale. The workspace publishes six
crates: `crumbkit-starmap` is the sixth. `crumbkit-starmap` depends on
crumbkit as well as the CLI. The rule that the crates stay at 0.0.0 ended
with the 0.1.0 release.

## Decision

- starmap-resolve may depend on crumbkit-process. It is an optional
  dependency that the `one-password` feature enables, and starmap-resolve
  runs every process it starts with `crumbkit_process::run` in a process
  group of its own.
- crumbkit-process is the only crumbkit crate that a library crate may
  depend on, apart from `crumbkit-starmap`, whose purpose is to serve
  crumbkit tools. `starmap`, `starmap-derive` and `starmap-test` depend on
  no crumbkit crate.
- starmap-cli enables crumbkit-process's `forward` feature and installs its
  signal forwarder, so SIGINT, SIGTERM or SIGHUP sent to starmap stops the
  process group of a running `op` or git before starmap ends.
- The workspace has six published crates, and both `crumbkit-starmap` and
  the CLI depend on crumbkit. The crates share one version, which
  release-plz publishes.

## Consequences

A lookup that the deadline, the output limit or Ctrl-C stops leaves no
process that `op` started. A run whose `op` left a descendant holding a pipe
ends about two seconds after `op` exits. crumbkit-process copies standard
output through a stack buffer that it does not clear, so a secret's last
chunk can stay in freed stack memory; starmap-resolve names this at the
spot, and a clearing capture in crumbkit-process replaces it.

Considered: keeping starmap-resolve's own runner and adding process groups
to it, which repeats crumbkit-process; waiting for a zeroizing whole capture
in crumbkit-process before adopting it.
