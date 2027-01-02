# Implementation Plan: Execution evidence for Rust tests

**Branch**: `013-execution` | **Date**: 2026-12-23 | **Spec**: [spec.md](./spec.md)

## Summary

A recipe runs the tests with LLVM coverage and keeps the profile of each attempt apart. `specknit verify` reads the
exported coverage, finds the function behind each `impl` tag and reports for each test and requirement whether it ran.

## Technical Context

**Language/Version**: Rust 1.89 or newer, edition 2024

**Primary Dependencies**: `syn` with its feature `visit`, no new crate. The recipe needs cargo-nextest 0.9.116 or newer
and the rustup component `llvm-tools`, nothing experimental

**Testing**: `cargo nextest run` on evidence of real runs in `tests/fixtures/evidence/`, and a CI job that collects it
for specknit itself

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: offline, single binary, no other tool unless evidence is collected

**Scale/Scope**: two options, one table of settings

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. No new syntax, and `trace` is unchanged |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. Whatever cannot be measured is unknown, with a reason, and counts in the denominator |
| IV. The user's text is safe | Pass. `verify` writes nothing |
| V. One binary, no scripts | Exception, see Complexity Tracking |
| VI. Small and personal | Pass. Requested in issue 41 |

## Decisions

### A target runner separates the attempts

Cargo's target runner is stable, and nextest passes the run, binary, test and attempt to it in the environment. It sets
`LLVM_PROFILE_FILE` to a directory of the attempt. Child processes inherit it. nextest's wrapper scripts would do the
same but are experimental.

### Only the workspace is instrumented

`RUSTC_WORKSPACE_WRAPPER` adds the flag. Dependencies stay as they are, which keeps the build fast and the reports small.

### The format is LLVM's own

An attempt is a directory with two files: `attempt`, the identity in nextest's own variables, and `coverage.json`, an
export of `llvm-cov` without functions. Its segments have line, column and count of each region. The regions of a
function are found by position, because names in the export are mangled and differ between instances. The first proof was
`refuse_outdated`, which the tests only reach through the program.

### Only the body counts

The region of the signature is left out. An `async fn` that was called and never awaited has a count there and none in
its body. The bodies of functions inside the function are left out too.

### The run is identified by its UUID

nextest writes it into the JUnit report and into the environment. Times would not tell two runs apart safely. The number
of the passing attempt follows from the failed ones that the report lists.

### A pair is about a requirement

If a requirement reaches a test through design items, the pair is the test and the requirement, with all code behind it.
Items of another kind count only for tests that no `req` leads to.

## Project Structure

### Source Code (repository root)

```text
scripts/evidence/collect.sh       # the recipe: run the tests, export the coverage
scripts/evidence/rustc.sh         # instruments the workspace
scripts/evidence/runner.sh        # separates the attempts
scripts/evidence/export.sh        # one attempt, from profiles to JSON
src/verify/execution/mod.rs       # pairs of tests and requirements, and their results
src/verify/execution/function.rs  # from a tag to the body of a function
src/verify/execution/files.rs     # which files the export needs
src/verify/execution/evidence.rs  # reading the evidence
src/verify/execution/percent.rs   # exact percentages
src/verify/execution/report.rs    # the result and how it is shown
tests/execution.rs
tests/fixtures/evidence/          # projects with evidence of real runs
```

**Structure Decision**: `verify` stays as it is. Its caller adds the evidence to the finished report, as with approvals.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| Shell scripts outside of the binary (principle V) | Issue 41 asks to keep collection external | A command that builds and runs tests would tie specknit to a toolchain. No skill and no other command needs the scripts |

## Only the files that matter

An export has every file of a program, mostly with the count 0: 2.8 MB for each test, 3.7 GB for all. `verify` needs 27 MB of that.
Leaving out the files that a test did not run would turn a miss into an unknown result. So specknit, which knows the links,
lists the files for each attempt between the tests and the export, and `llvm-cov` gets them as arguments. The command reads the
report of nextest without a verdict, as the reports of other runners can arrive later. It prints lines with tabs, because the
scripts have no parser for JSON.

## CI collection and memory

The instrumented and ordinary Rust runs produce separate results and fingerprints. Both runners evaluate
the same web reports, checked against the workflow run and commit. Each builds its own gate report.
The CI verification also supplies the child-process assertion. The small gap project has its own collection.

A passing attempt may support several requirements. Read its export once and release the regions after
its final pair, preserving report order and the first error encountered.
