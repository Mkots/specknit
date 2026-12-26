# Implementation Plan: Core

**Branch**: `001-core` | **Date**: 2026-12-22 | **Spec**: [spec.md](./spec.md)

## Summary

The tool exists already, so this plan records its design, links the existing code and tests to the requirements, and
closes the gaps that the spec reveals. The approach stays: one Rust binary that links the flashtrace crate for the
analysis, and embeds templates and skills.

## Technical Context

**Language/Version**: Rust 1.89 or newer, edition 2024

**Primary Dependencies**: `flashtrace` (pinned to 0.15.1), `clap`, `serde`, `regex`, `sha2`, `jiff`,
`tempfile`

**Storage**: Markdown and JSON files in the project

**Testing**: `cargo test`; conformance tests also run the official `flashtrace` binary when `FLASHTRACE_BIN` is set

**Target Platform**: macOS for use, Linux in CI and for released binaries

**Project Type**: command-line tool with a library target

**Constraints**: works offline, no scripts, no syntax beyond flashtrace's

**Scale/Scope**: personal use, a handful of features for each project

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Conformance fixtures compare both tools; CI also runs `flashtrace` on this repository |
| II. Traced requirements | Pass once every requirement of the spec is tagged |
| III. No silent failures | Gap: a design item without needs satisfied its requirement and nothing reported it. Closed by T022 |
| IV. The user's text is safe | Pass. A manifest of hashes tells edited files from installed ones |
| V. One binary, no scripts | Pass. Templates and skills are embedded |
| VI. Small and personal | Pass. No new command or option |

## Design Items

### Lock for new features

`dsn:core/fr-020#1`

`feature new` holds an operating system lock on `.specify/feature.lock` while it chooses the number and the group,
creates the directory and activates the feature. The empty file is never removed, because two callers could then lock
two different files. The lock is released when the process ends, so a crash leaves nothing to clean up.

Needs: impl, test

`[req:core/fr-020#1 --> dsn:core/fr-020#1]`

### Writing files

`src/files.rs` is the only way to write to a path that specknit chooses. It follows links as far as the path exists,
compares the result with the real project root, and refuses anything outside. The content goes to a temporary file in the
same directory, which is then moved into place. Documents that must not be overwritten are moved without replacing, so
a file that appears in the meantime survives. `feature new` prepares the directory under a hidden name and renames it.

`init` checks all destinations before the first write and saves the manifest last. If it is interrupted in between, the
next run recognizes the new files by their content.

HTML reports and the files of GitHub Actions are named by the user or the runner, may be anywhere, and are written
directly.

`clippy.toml` forbids the functions of the standard library and of `tempfile` that write, for all of `src/` except
`src/files.rs` and the unit tests. Another place that needs one carries an `#[expect]` with the reason, so these attributes are
the list of exceptions, and Clippy also reports one that is no longer needed. Clippy knows the function behind a name, whatever it
is imported as, which a search in the text does not.

## Project Structure

### Documentation (this feature)

```text
specs/001-core/
├── spec.md
├── plan.md
├── tasks.md
└── checklists/requirements.md
```

### Source Code (repository root)

```text
src/
├── cli.rs, output.rs, error.rs   # arguments, output, exit codes
├── project.rs, ident.rs          # project root and paths, IDs and groups
├── trace.rs, lint.rs             # the only users of the flashtrace crate
├── init.rs, check.rs             # scaffolding and project health
├── feature.rs                    # feature lifecycle
├── files.rs                      # writing inside the project
└── templates.rs, skills.rs       # embedded files

assets/                           # sources of the templates and skills
tests/                            # drive the built binary; fixtures/ is hidden from the trace by .ignore
```

**Structure Decision**: The existing single project. A tag sits at the main entry point of a behaviour, and on the test
that shows it best. Requirements that several tests check still carry one tag, because flashtrace reports a second one
as a duplicate.

## Complexity Tracking

No violations.
