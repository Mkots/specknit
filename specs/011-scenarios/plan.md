# Implementation Plan: Acceptance scenarios for the web

**Branch**: `011-scenarios` | **Date**: 2026-12-23 | **Spec**: [spec.md](./spec.md)

## Summary

An optional Markdown table in the feature names outcomes, requirements and test IDs. The command joins it with the
requirements and the state of the tests that the focused test plan already uses.

## Technical Context

**Language/Version**: Rust 1.89 or newer, edition 2024

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`, on a checkout with an API, a shared UI and a browser test

**Target Platform**: macOS for use, Linux in CI

**Project Type**: command-line tool with a library target

**Constraints**: no new syntax for flashtrace

**Scale/Scope**: one document and one command

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Test IDs are ordinary needs. The table has no items |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. Undecided and unclear lines are not clean |
| IV. The user's text is safe | Pass. An existing document is kept |
| V. One binary, no scripts | Pass. The template is embedded |
| VI. Small and personal | Pass. The document is optional |

## Decisions

### A table instead of tags

flashtrace has no notion of an outcome. A table that refers to IDs can be removed without a trace, and the need for each
test stays in the spec, where flashtrace checks it.

### IDs without a revision

A cell that has only a full ID in backticks is a problem for flashtrace. Without the revision it is text, and it does not
become outdated.

### Every test with the ID

A scenario names a test without its revision, and several tests can have this ID. Taking the first one made the answer depend on the names of
the files (issue 174). Now each of them is shown and has to pass. One that was made for another revision keeps the scenario open and is
named as such, but its result is left out: it says nothing about the present text. The review of such a scenario is `unverifiable`, in whatever order the
tests come.

### Exit code 1 for an open scenario

The author has agreed on the scenarios that apply, so an open one is a defect, unlike the hints of the review.

## Project Structure

### Source Code (repository root)

```text
assets/templates/scenarios-template.md
src/scenarios/               # table, evidence and report
src/feature/mod.rs           # scenarios setup
assets/skills/               # planning and convergence
tests/scenarios.rs
```

**Structure Decision**: a module of its own, on top of `trace/` and `verify/`.

## Complexity Tracking

No violations.
