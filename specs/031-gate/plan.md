# Implementation Plan: One gate for all checks

**Branch**: `031-gate` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

## Summary

The commands that exist already compute what the gate needs. They get their inputs from one shared object, which reads
the project once. `src/gate/` asks them and turns their answers into findings by requirement.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`

**Target Platform**: macOS for use, Linux in CI

**Constraints**: offline, and no file of the project is written

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Its defects are passed on with its wording |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. What could not be evaluated is an error and never a pass |
| IV. The user's text is safe | Pass. The gate writes only the reports that the user names |
| V. One binary, no scripts | Pass |
| VI. Small and personal | Pass. Asked for in issue 68 |
| VII. Scope of responsibility | Pass. Runners stay responsible for running tests |

## Decisions

### Evaluators, not commands

`scenarios`, `edges`, `verify` and `trace` keep their functions, and the gate uses the values that they return. It never parses their
text, and it has no rule of its own for what passed means.

### One shared object

`verify::Shared` holds the trace, the state of each tagged test and the declarations. Each is loaded when it is first needed and
only once, however many features are evaluated.

### Traceability is never partial

Tracing the whole project is cheap, and only the whole shows a duplicate or an orphan. So the trace always counts as a whole, also
when the rest is limited.

### Outdated is a defect, unreadable is an error

`verify` has no verdict for outdated results. The gate can say which test has none that counts, which is a known defect. A
report that cannot be read says nothing, so that is an error.

### A third outcome

A command either returned a report or an error. The gate returns a report whose verdict is an error, so `Outcome` gets a third value
with exit code `2`.

### Evidence before the policy

What is known about a requirement does not depend on what a policy demands. So the kinds of evidence are taken from the results before the
policy marks what it misses. They are no levels, because a level would hide a gap below it.

## Project Structure

```text
src/gate/mod.rs         # the evaluation
src/gate/findings.rs    # from the answers of the evaluators to findings
src/gate/evidence.rs    # kinds of evidence for each requirement
src/gate/report.rs      # verdict, text and JSON
src/verify/shared.rs  # what the evaluators share
src/trace/defects.rs    # defects of flashtrace by requirement
src/config/             # gate.require_scenarios, gate.require_edges
assets/reports/gate.html
tests/gate.rs
```

**Structure Decision**: a command like the others, on top of `scenarios/`, `edges/`, `verify/`, `trace/` and `approval/`.

## Complexity Tracking

No violations.
