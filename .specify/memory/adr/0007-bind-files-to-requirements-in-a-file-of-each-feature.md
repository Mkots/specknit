# ADR-0007 — Bind files to requirements in a file of each feature

**Status** Proposed

**Date** 2026-12-26

**Scope** What a change affects: `gate --base`, `tests`, `impact`, `review` and `context --brief`

**Supersedes** None

## Context

A tag marks the main place of an implementation. A feature also has files that no tag and no import leads to: a schema that another
language reads, texts that are compiled into the binary, the configuration of a service ([issue 112](https://github.com/Mkots/specknit/issues/112)).
A change of such a file did not lead to the requirement.

Two ways to say something about files exist. `[impact]` says what a file is, for every feature. `[[scenarios.inputs]]` says which files the
source of a test relies on, so that a review and a result become too old. Neither names a requirement.

The constitution forbids ID or tag syntax of our own, and a project has to stay usable without specknit.

## Decision

A feature can have a `bindings.toml` next to its `spec.md`. Each binding names requirements and patterns of files, apart for the
implementation and for what it relies on. A binding is a claim: it is a reason to look at a requirement after a change, and never evidence.
flashtrace does not read it as anything.

## Alternatives

- **Several named items for the implementation**, such as an `impl` item for the form and one for the schema, with explicit `Needs`. This works
  today, stays visible to flashtrace, and is better wherever a tag fits, because a missing part is then a defect. It does not fit files
  without comments, such as JSON, generated files and directories whose content changes. The structure of the code would get into the
  specification, and a command would have to maintain both sides.
- **A table in `specknit.toml`.** All teams would edit one file, and each change of it evaluates the whole project, because it can
  change every answer.
- **A part of `plan.md`.** The plan is history after the implementation. Prose cannot be checked for dead patterns.
- **Requirements as the left side of `[[scenarios.inputs]]`.** One table fewer, but a changed input there makes reviews stale and results
  too old. A claim must not do that.
- **Change nothing.** The user would have to know which requirement a schema belongs to.

## Consequences

- There are three places, each with one question: what is this file (`[impact]`), what does this test rely on
  (`[[scenarios.inputs]]`), and what belongs to this requirement (`bindings.toml`).
- Nothing finds out that a binding is missing. `specknit lint` finds those that lead nowhere.
- A binding adds to the selection and never makes it smaller. A file outside of all packages still evaluates everything.
- Look at this again if flashtrace gets a way to link files without comments.

## Related requirements

The file is specified in [specs/045-bindings](../../../specs/045-bindings/spec.md). It extends the selection in `req:affected/fr-002`.

## References

- [Issue 112](https://github.com/Mkots/specknit/issues/112) and [issue 104](https://github.com/Mkots/specknit/issues/104)
- [The settings for files](../../../specs/044-impact-inputs/plan.md)
