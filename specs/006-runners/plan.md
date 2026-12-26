# Implementation Plan: Runners

**Branch**: `006-runners` | **Date**: 2026-12-23 | **Spec**: [spec.md](./spec.md)

## Summary

The Rust adapter of `002-verify` moves behind an interface with two jobs: from a place in the source to test names, and
from a report to normalized cases. Vitest and Playwright become two more adapters, which share the discovery of tests in
JavaScript and TypeScript. The core checks each tag against any number of reports.

## Technical Context

**Language/Version**: Rust 1.89 or newer, edition 2024

**Primary Dependencies**: new: `tree-sitter` and `tree-sitter-typescript` (parse JavaScript and TypeScript)

**Testing**: `cargo nextest run`, on reports of real Vitest and Playwright runs; the tests need no Node.js

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: works offline; starts no test runner; what nextest users have stays the same

**Scale/Scope**: three adapters

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Tags keep flashtrace's syntax, and `trace` is unchanged |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. A title that is not constant, a report of another place or without a start is reported |
| IV. The user's text is safe | Pass. The command writes nothing |
| V. One binary, no scripts | Pass. The parser is linked in, Node.js is not needed |
| VI. Small and personal | Pass. The interface has three users now, and no plugins are loaded at run time |

## Decisions

### tree-sitter as the parser

oxc needs a newer Rust than 1.89 and swc brings a very large tree of dependencies. tree-sitter is small, and flashtrace
already needs a C compiler for the static binaries. Version 0.26 is the last one for Rust 1.89. A file with a syntax
error is not used, although tree-sitter could go on: a test might be missing.

### Titles, not lines

Playwright reports lines, Vitest only if `includeTaskLocation` is set. Titles are in both reports, so the same rule works
for both. The price is that a title has to be a constant. A declaration in a loop or a function counts as unknown,
because the source does not show how often it runs. Declarations in an `if` are accepted: if it was not taken, the test
did not run.

### Which report a tag belongs to

Vitest and Playwright understand the same files, and both often work in the same directory. A tag is checked against the
reports that have a case from its file. If there is none, the tests are missing, whichever runner was meant. If several
reports have the file, all executions count.

### Configuration

The list `verify.reports` belongs to the layers of `004-config`, and a profile replaces it as a whole, because entries
have no names by which they could be merged. The registry is passed to the configuration and the command line, so that
tests can use one of their own.

### Options choose a configured report

An option that replaced the settings also dropped `projects`, `shards`, `coverage` and the matrix, so `verify` passed where it fails
without the option (issue 163). Now an entry has to fit `--runner`, `--source` and `--root`. `--results` is compared with the place of
each entry first, and is a new place only if one entry is left. The report itself then has to be from the source and the workspace of
the entry, as always. Nothing is chosen by reading the reports, because the answer would depend on files that a run left behind.
`--source` is new: without it, nothing tells two sources in the default directory apart.

### One nextest run for a workspace

nextest gives each run a `uuid`, also with `--partition`, and its report says nothing about parts. So nobody can tell whether a part is
missing, and `shards` as for our own format would promise what cannot be checked. A workspace therefore needs one run of all its tests
(issue 167). The comparison is made for each `workspace_root` of `cargo metadata`: nextest and our reporters cannot share the ID of a
run, and neither can two workspaces.

### JSON output

`results` stays when there is one report. `sources` lists all reports, and a test can have a `context`, the project.

## Project Structure

### Source Code (repository root)

```text
src/
├── verify.rs            # verdict, choice of reports, age check, output
├── config.rs            # verify.reports
└── runners/
    ├── mod.rs           # the interface, normalized results, the registry
    ├── nextest.rs       # cargo-nextest
    ├── rust_tests.rs    # from a tag to Rust tests
    ├── junit.rs         # the JUnit format
    ├── vitest.rs        # Vitest's JSON
    ├── playwright.rs    # Playwright's JSON
    └── js_tests/        # from a tag to JavaScript and TypeScript tests

tests/
├── runners.rs
├── common/adapter.rs    # what every adapter has to do
└── fixtures/runners/    # two projects with reports of real runs
```

**Structure Decision**: `src/junit.rs` and `src/rust_tests.rs` move into `src/runners/`.

## Complexity Tracking

No violations.
