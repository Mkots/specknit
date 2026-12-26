# Implementation Plan: Verify

**Branch**: `002-verify` | **Date**: 2026-12-22 | **Spec**: [spec.md](./spec.md)

## Summary

A new command, `specknit verify`, combines the trace with the JUnit report of a test run. The verdict and the output
know nothing about Rust; the Rust adapter links tags to test names.

## Technical Context

**Language/Version**: Rust 1.89 or newer, edition 2024

**Primary Dependencies**: new: `syn` with `proc-macro2` (find the test behind a tag), `roxmltree` (read JUnit XML)

**Testing**: `cargo nextest run`; the tests write small Cargo projects and reports, and do not need nextest

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: works offline; `cargo metadata` is the only program that is called

**Scale/Scope**: one adapter

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. `trace` is unchanged, and tags keep flashtrace's syntax |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. A tag without a result is a defect; missing or old results give exit code `2` |
| IV. The user's text is safe | Pass. The command writes nothing |
| V. One binary, no scripts | Pass. Cargo is needed only by projects that have Rust tests |
| VI. Small and personal | Pass. One command, one option, no adapter interface before there is a second adapter |

## Decisions

### Results from cargo-nextest

The JSON output of `cargo test` is unstable, and parsing its text would break without notice. nextest writes JUnit XML
on stable Rust. Vitest and Playwright can write JUnit too, so the reader can be shared later.

### Names, not lines

The report contains the test binary and the path of the test, but no file or line. The adapter goes the other way. It
asks `cargo metadata` for the targets, follows the `mod` declarations of each target from its root file, and so knows
the binary and the module path of every file. In the tagged file, `syn` finds the function or module at the tag.

### Tests that are missing from the report

nextest leaves out ignored tests and tests that a filter excluded. The adapter therefore lists the test functions it
finds in the source and reports each one without a result. A parameterized
test needs a result for each `#[case]` or `#[test_case]`. Tests that other macros generate are not visible in the
source, so the documented configuration tells nextest to list skipped tests too (`report-skipped = "all"`).

### Age of the results

The start of the run, as recorded in the report, is compared with the modification time of every file flashtrace reads,
and of Cargo's manifests and lock file. Documents in `specs/`, `.specify/` and `.claude/` are left out, because
ticking off a task does not change a test.

An adapter tells the files that have to exist from those that need not. Only a missing file of the second kind is
skipped. Any other failure to read a modification time ends the command, because a file that cannot be looked at could
be newer than the results.

Times decide only for results without a fingerprint. With one, the contents are compared, as
[the plan of the fingerprint](../039-fingerprint/plan.md) says.

### What a single test relies on (issue 165)

The gate knew that test data had changed, and `verify`, `matrix` and the scenarios inside the gate did not. Now `src/verify/relying.rs`
answers for all of them, and the snapshot has what the settings declare, so no command can forget to pass it on.

A changed source file leaves no verdict (exit code `2`), because the whole run was about other code. A changed input is about the tests that
rely on it, and the others still count. So `verify` reports the tag, with exit code `1` as the gate.

`verify` parses the tests for that. In the generated workspace `medium` (10,000 tests) it takes 0.12 s instead of 0.06 s, and the gate as
long as before.

### Flaky tests (issue 103)

`allow` stays the default. `fail` is about single requirements, so flaky tests without one do not matter. `threshold` is about the
health of the whole run, so it counts all tests that ran, and says how many. A report without attempts cannot meet a limit. nextest always
tells them.

### Results in Git (issue 162)

A report in a commit was written by whoever made the commit, so it is refused for everybody and not only by a policy: nobody has a use for a
verdict from it, and a project with reports as fixtures does not name them as its own results. Git is asked for the directories of the
reports, once for all of them. Without `.git` above a directory, Git is not asked, so a project without it needs no program.

## Project Structure

### Source Code (repository root)

```text
src/
├── verify.rs       # verdict, age check, output
├── junit.rs        # reads the report
├── rust_tests.rs   # the Rust adapter: from a tag to test names
└── trace.rs        # hands out the test tags and the number of defects

tests/verify.rs
.config/nextest.toml
```

**Structure Decision**: Only `src/trace/` touches flashtrace, as the constitution demands.

## Complexity Tracking

No violations.
