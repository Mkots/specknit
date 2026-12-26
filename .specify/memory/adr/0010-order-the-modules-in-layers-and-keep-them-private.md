# ADR-0010 — Order the modules in layers and keep them private

**Status** Proposed

**Date** 2026-12-26

**Scope** The Rust code in `src/`

**Supersedes** None

## Context

`src/lib.rs` had 49 public modules, although the library is internal. The compiler therefore never said that something is unused, and modules of
commands used the insides of each other: the trace read its rules from the settings of commands, and two commands took functions from the
command line ([issue 111](https://github.com/Mkots/specknit/issues/111)).

Each command prints its own report as text and JSON, next to the code that computes it. This decision leaves that as it is.

## Decision

Every module of `src/lib.rs` is in one of six layers: foundation, adapters, domain, engine, application and presentation. It uses only modules
of its own layer and of lower ones. The headings in `src/lib.rs` are the layers, and a test reads them and the code.

All modules are private except for the program, its errors and the adapters of test runners. `testing` names one by one what the tests
and benchmarks of this repository need besides.

## Alternatives

- **A crate for each layer.** The compiler would check the direction by itself. The issue rules it out for now: it means several versions, more
  to build, and a public interface for each crate.
- **A directory for each layer.** The layers would be visible in each path, but all files, tags and links would move, and the history of the files
  would be harder to follow. The headings say the same.
- **Only a document.** It would be wrong after a few changes, as nobody checks it.
- **Forbid circles inside a layer too.** The commands share a lot: the gate asks most of the others, and the settings know the types of each. That
  would be a rewrite without a known use.
- **Tests without a door of their own.** They would have to go through the command line or move into `src/`, and could no longer show what
  happens with other runners or with a broken report.

## Consequences

- Code that nobody uses is a warning, which CI refuses.
- A new module needs a layer, and a new item for a test needs a line in `src/testing.rs`.
- The application layer has most modules and circles between them. Look at this again if it hurts, or if a second program needs a part of
  the library. Then a crate for the engine can be worth it.
- A stable interface is a question for 1.0.

## Related requirements

The interface is `req:layers/fr-001` and the direction `req:layers/fr-002`, in [specs/056-layers](../../../specs/056-layers/spec.md).

## References

- [ADR-0009](0009-ask-one-snapshot-for-everything-about-a-project.md), which made the engine one thing
- [Module map](../../../CONTRIBUTING.md#find-your-way-around-the-code)
