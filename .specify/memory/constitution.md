# specknit Constitution

## Core Principles

### I. Stock flashtrace Is the Authority

Every file specknit generates MUST be understood by an unmodified `flashtrace`, and `specknit trace` MUST give the
same verdict on the same tree. specknit MUST NOT add ID or tag syntax of its own. A project stays usable when specknit
is removed.

### II. Traced Requirements

Every requirement that needs code or a test MUST be linked to it by a flashtrace ID. A feature is done only when the
tests, `specknit lint` and `specknit trace` pass. A tag marks work that exists: a stub or an empty test MUST NOT carry
one.

### III. No Silent Failures

What flashtrace skips without a word, specknit MUST report. A command that could not run MUST NOT look like a clean
result: exit codes are `0` clean, `1` defects found, `2` could not run.

### IV. The User's Text Is Safe

No command may overwrite text a person wrote unless they ask for it explicitly. The constitution is never overwritten.

### V. One Binary, No Scripts

Everything a project needs MUST be embedded in the binary and work offline. Skills call `specknit` commands, never
shell or Python scripts.

### VI. Focused and Simple

specknit serves one developer as well as several teams that share a repository. What a team needs MUST NOT be a burden for a
single developer: it is optional, and the way to a first trace stays short. The core, which checks requirements, code and
tests, comes before the parts that help to plan, build or migrate, and MUST work without them. Features outside the current
specs SHOULD wait until somebody needs them, and the simplest solution that meets the requirement SHOULD win.

### VII. Scope of Responsibility

Specknit manages requirements whose fulfillment can be traced to implementation or verification artifacts within the
project. External systems remain responsible for their own configuration, behavior and operational state. Integration
contracts are within scope when the project implements or tests them.

## Technical Constraints

- The `flashtrace` crate MUST be pinned to an exact version, and only `src/trace/` and `src/lint/` may use it. The
  tests may use it too.
- Raising the pin MUST come with regenerated conformance fixtures, reviewed as a diff.
- Text adapted from Spec Kit MUST keep its MIT notice.

## Development Workflow

- CI runs on Linux and MUST pass formatting, clippy without warnings, all tests, `specknit lint` and `specknit trace`.
- Skills and templates are edited in `assets/`. The installed copies under `.claude/skills/` and `.specify/templates/`
  are written by `specknit init` and MUST NOT be edited by hand.

## Governance

This constitution takes precedence over other project documents. An amendment is a change to this file with a new
version: MAJOR when a principle is removed or redefined, MINOR when one is added or expanded, PATCH for wording. Each
plan checks its feature against the principles, and records any exception with its reason.

**Version**: 2.0.0 | **Ratified**: 2026-12-22 | **Last Amended**: 2026-12-26
