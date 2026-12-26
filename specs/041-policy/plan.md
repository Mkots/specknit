# Implementation Plan: Verification policies

**Branch**: `041-policy` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

`src/policy/` has the rules and their strength for each level. `src/config/` combines the settings, and the gate holds the result of its
evaluation against the effective rules.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`

**Constraints**: offline, and no file of the project is written

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. `specknit trace` does not know policies |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. The policy and the used exemptions are in each report |
| IV. The user's text is safe | Pass |
| V. One binary, no scripts | Pass |
| VI. Scope | Pass. Asked for in issue 100 |
| VII. Scope of responsibility | Pass |

## Decisions

### The default is `basic`

An upgrade must not turn a project red. `basic` adds only warnings to what the gate said before, and the report names it, so nobody takes
it for more.

### The older settings stay

`gate.require_scenarios` asks for a document, and the rule for a scenario of each requirement. As aliases they would fail projects that
pass today, so they stay as they are.

### A profile can only be stricter

`scenarios.require_current_review` is the same in both profiles, because a weaker one would be a way around it. A policy may differ, as
long as no rule is weaker than in the shared tables. That is checked for both profiles whenever the file is read.

### Only what is absent

The evaluators already say what is wrong. The rules look only at what they had nothing to say about, so an exemption can never hide a failure.

### Warnings are a list of their own

`findings` are the reasons against a pass. Scripts rely on that, so warnings do not go there.

### A new rule

A variant of `Rule` with its strengths, a key in `src/config/policy.rs`, and the gap in `src/gate/obligations.rs`.

## Project Structure

```text
src/policy/mod.rs            # rules, levels, exemptions
src/config/policy.rs         # the settings, and how they combine
src/gate/obligations.rs      # the rules held against the evaluation
src/gate/report.rs, assets/reports/gate.html
src/check.rs                 # the effective rules
docs/verification/policies.md
tests/policy.rs
```

## Complexity Tracking

No violations.
