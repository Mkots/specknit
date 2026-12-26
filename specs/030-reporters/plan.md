# Implementation Plan: Reporters

**Branch**: `030-reporters` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

Two npm packages translate what the runners report into one format. One reader in Rust checks a report by itself, and
`src/verify/` checks a set of reports, joins cases to declarations by position and decides.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform), and TypeScript for the packages

**Primary Dependencies**: none new in Rust. In the packages only for development: TypeScript, tsdown, Ajv, Vitest, Playwright

**Testing**: `cargo nextest run`, and Vitest for the packages, verified with their own reporter

**Target Platform**: macOS and Linux. The reporters run where Node.js runs

**Constraints**: verification stays offline and without Node.js

## Stack and decisions

- [ADR-0002](../../.specify/memory/adr/0002-own-the-format-of-test-reports-and-write-it-with-official.md), proposed: the format, its
  owner and the removal of the old readers.
- [ADR-0001](../../.specify/memory/adr/0001-discover-javascript-tests-with-tree-sitter.md) stays: the source is parsed with
  tree-sitter.
- [Test results](../../.specify/memory/stack.md#test-results) and
  [delivery](../../.specify/memory/stack.md#development-and-delivery) in the stack.

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Tags and the trace do not change |
| II. Traced requirements | Pass. The packages have tags and are verified like the Rust code |
| III. No silent failures | Pass. Every way to a partial result has a message |
| IV. The user's text is safe | Pass. Reporters write only their report, and follow no link out of the project |
| V. One binary, no scripts | Pass. The executable needs neither Node.js nor the packages to verify |
| VI. Small and personal | Pass. Asked for in issue 70 |
| VII. Scope of responsibility | Pass. Runners stay responsible for running tests |

## Decisions

### What applies (issue 114)

A project applies if the settings say so. A test that the configuration of Playwright leaves out of a project looks the same to
the reporter as one that somebody forgot, so it is a gap until a person writes the reason down: for a feature in `verify.matrix`,
or for single tests in `scenarios.md`. That is also why the format of the reports does not change. `test.skip` with a condition is
accepted where the project is left out, because then the reason is written already.

One scenario that wants a test in all projects wins over others that leave some out. A table that cannot be read leaves out
nothing, so a mistake in it cannot hide a gap.

Other dimensions, such as locales, can be projects of the runner today. A field of their own waits until somebody needs it.

### Links out of the project (issue 187)

The reporters keep the rule of `req:core/fr-028#2`: a place that is named outside of the project is a choice of the user, a place in
the project has to be there. Each directory on the way is checked before the first one is created, because a link can also lead out
and come back. The check is written again in TypeScript, since the packages run without the executable.

### Exact positions

Both runners take the position of a test from a stack trace, and V8 names one point of a call: the name for `test(...)`, the last
name for `test.only(...)`, and the parenthesis for `test.each(...)(...)`. tree-sitter gives the same point, so a case fits exactly
one declaration or none. Vitest's position behind a table in a template string is wrong by some lines and fits none. If a declared
title is constant and the case has another one, the position is not trusted either.

### Positions of suites

A title does not identify a suite, so a case has the positions of its suites, too. That also covers tests that a helper declares
inside of a tagged suite.

### Extent of a run

Vitest tells its filters in its configuration. It marks filtered tests of a file as skipped. Playwright does not even tell the
reporter about them, so the reporter reads the arguments of the command. An option that it does not know makes the extent unknown,
which is never green.

### Age after a move

A checkout sets new times, so times cannot compare files of two jobs. The reporter records the commit if there were no changes,
and otherwise what differs from it. How files are compared since then is in [039-fingerprint](../039-fingerprint/plan.md).

### Runs

In CI, the ID of the run comes from the environment. Locally it is always `local`: each source has one file, which every run
replaces, and the age check finds the outdated ones.

### Commits of a set (issue 99)

Shards are one result, so they need one commit, and a missing one is a difference as well. Several sources are several results,
each with its own age. Outside of CI they were often run at different commits, also from the cache of Turborepo, so the ID
`local` allows that. With any other ID, two commits mean that the ID was used twice.

### One set of examples

`schemas/examples/` has the valid, malformed and contradictory reports. Rust reads all of them, and TypeScript holds the first two
kinds against the schema.

## Project Structure

```text
schemas/                     # the format: schema, specification, examples
packages/reporter-core/      # types, paths, Git, writing. Not published, bundled in both
packages/vitest/
packages/playwright/
src/runners/specknit.rs      # the reader
src/runners/js_tests/        # from a tag to a declaration and its position
src/verify/reports.rs        # sets, shards, expectations
src/verify/freshness.rs      # the commit
tests/reporters.rs
tests/fixtures/runners/      # projects with reports of real runs
```

**Structure Decision**: The Rust package stays in the root. `pnpm-workspace.yaml` has only `packages/*`; the example keeps a
workspace of its own.

## Complexity Tracking

No violations.
