# Implementation Plan: Review of assertions

**Branch**: `022-test-review` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

A bundled skill collects the scope with existing commands and hands it to a subagent with a fresh context. A small Rust
project with known gaps in its tests is the material to try it on.

## Technical Context

**Language/Version**: Markdown for the skill, Rust 1.100 for the tests

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`. The answers of a model are compared with the expectation by hand

**Target Platform**: Claude Code on macOS and Linux

**Project Type**: command-line tool with bundled skills

**Constraints**: no model in the CLI, no new syntax for flashtrace

**Scale/Scope**: one skill, one example project

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. No new syntax and no change of the trace |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. Skipped scope, unresolved links and a missing reviewer are named |
| IV. The user's text is safe | Pass. The skill writes nothing |
| V. One binary, no scripts | Pass. The skill is embedded and calls `specknit` and `git` |
| VI. Small and personal | Pass. No new command |

## Decisions

### No new command

`query`, `impact`, `matrix` and `scenarios` have all the data. `impact --base` already names the requirements of a changed
test and the changed files without a tag, which is where a changed helper shows up.

### The reviewer reads its part of the skill

The session that starts the reviewer passes only the scope and the path of the skill. It could not retell the method or the
requirements without adding what it believes about them. The reviewer gets the text of the requirements from
`specknit query`.

### The built-in type `Plan`

It has no tools for editing, and starts without the conversation, `CLAUDE.md` and the last commits, whose messages explain
the change. A fork has all of that, so it is ruled out. The type is a recommendation, because its name belongs to Claude
Code.

### The report stays in the conversation

A file would change the tree and grow old. The report names the commit and the files it read, so that `converge` and other
controllers can tell whether it still holds.

### Mutations check the expectation

The expected findings could be wrong like any other claim. So each has a small defect of the production code that the tests
overlook or notice. That needs no model and runs in CI.

## Project Structure

### Source Code (repository root)

```text
assets/skills/specknit-review-tests/SKILL.md
assets/skills/specknit-converge/SKILL.md     # use of the findings
src/scaffold/skills.rs
tests/fixtures/test-review/                  # project, second step, expected findings
tests/skills.rs
tests/test_review.rs
```

**Structure Decision**: a skill, and tests of its data.

## Complexity Tracking

No violations.
