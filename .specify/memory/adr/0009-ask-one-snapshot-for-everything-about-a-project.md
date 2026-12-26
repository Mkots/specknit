# ADR-0009 — Ask one snapshot for everything about a project

**Status** Proposed

**Date** 2026-12-26

**Scope** All commands that evaluate requirements, code, tests or reviews

**Supersedes** None

## Context

Each command had its own way to load the project: `gate` shared some parts, while `matrix`, `status` and `explain` called several evaluators
that each ran flashtrace and read the reports again. In this repository, the gate opened one configuration 235 times. Two loaders can also come to
read the same file differently ([issue 109](https://github.com/Mkots/specknit/issues/109)).

A run of specknit is short, has one thread and does not see changes of files while it works. This decision rests on that.

## Decision

A command makes one `Snapshot` of the project and gives it to the evaluators. They ask it for the requirements, the results, the tests and what
these rely on, and load nothing themselves. Each part is loaded on first use and kept until the end of the command. Parsed source files are
kept one level below, in `Sources`, which the snapshots of both sides of a comparison share.

## Alternatives

- **A struct with all indexes, filled at the start**, as the issue sketched it. It is simpler to read, but `specknit trace` would read reports,
  and would fail because of a broken one.
- **Keep the loaders and add a cache below each of them.** Less code changes, but every evaluator could still assemble its own view.
- **A framework for incremental computation**, such as Salsa. It finds out by itself what to compute again, which only pays off in a process
  that keeps running. It is a large dependency for a command that ends after a second.
- **Change nothing.** Each new command would load the project once more.

## Consequences

- Two parts of a command cannot disagree about a file, and a new command gets everything from one place.
- What was parsed stays in memory. The size Large needs up to 200 MB instead of 120 MB, and about half of the time or less.
- A command that writes files has to make a new snapshot before it looks at them. Nothing reminds the author of the command.
- The parts use `Rc` and cells, so a snapshot stays in one thread. Look at this again if the work should be spread over several.
- Look at it again for a process that keeps running, such as a server for an editor. It would have to notice changes.

## Related requirements

The model is specified in [specs/047-snapshot](../../../specs/047-snapshot/spec.md). That the commands agree is
`req:gate/fr-011` in [specs/031-gate](../../../specs/031-gate/spec.md).

## References

- [Results of the benchmark](../../../benches/README.md)
- [ADR-0003](0003-read-javascript-and-typescript-with-oxc.md), whose parser gives the trees that are kept
