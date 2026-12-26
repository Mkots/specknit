# Implementation Plan: Weaker checks are visible

**Branch**: `043-policy-diff` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

## Summary

`src/policy_diff/` reads `specknit.toml` of the merge base like that of the working tree and compares both as `Config`. Documents are compared by
their tables. The gate turns what became weaker into findings of a rule.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `cargo nextest run`

**Constraints**: offline, writes nothing

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Only the gate can fail |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. A setting without a comparison is shown as changed |
| IV. The user's text is safe | Pass |
| V. One binary, no scripts | Pass |
| VI. Focused and simple | Pass. Asked for in issue 105, and off in `basic` |
| VII. Scope of responsibility | Pass. Only files of the repository |

## Decisions

### Effective settings, and a remainder

Text says little: a value can move between tables without an effect. So both sides are resolved for both profiles. What has an order is
compared by it. Everything else goes through a comparison of the JSON of the settings, so a new setting shows up without a line of code.

### The merge base for the difference, the tip for the rule

What only `main` changed is no weakening by the branch. But `main` decides now what it demands, so the rule and the approvals come from its tip, as
for `--trusted-base` elsewhere. With several merge bases, all are compared.

### No verdict from the command

`specknit policy diff` is there to look at, like `specknit review`. The gate has the verdict, with the approvals that exist already.

### Off in `basic`, a warning in `standard`

The rule needs `--trusted-base`, and approval needs keys. Only `strict` asks for that.

### The record counts by its effect

`.specify/adoption.json` is compared as what it excuses with the mode of its side, and not line by line. So a project that turns `[adoption]` on is not
told that each of its old files is a weakening, and one that turns it off is told so once, by the setting.

### Another place of the results is weaker

Nobody can tell whether the new file is written by the tests, so a trusted person has to look. An alternative was a list of places that are allowed
without that, such as `.specknit/results/`. It does not fit nextest, whose report is in `target/`, and each runner would need a list of its own.

### Patterns are compared for all paths

Whoever has a rule that fits a path may approve it, so a new rule can add a signer to paths of an old one. The files of both sides would be a simple
way to find that, but a rule for files that come later would look harmless. `src/approval/coverage.rs` asks instead whether a path exists that fits
some patterns and none of the others. It follows all paths at once through the patterns, and stops after a fixed number of steps with the careful
answer. As a result, a rule that is only written differently is no change any more.

## Project Structure

```text
src/policy_diff/mod.rs        # the sides
src/policy_diff/settings.rs   # what is weaker
src/policy_diff/documents.rs
src/approval/coverage.rs      # which paths patterns leave to each other
src/policy_diff/adoption.rs   # what the record of the gaps excuses
src/policy_diff/report.rs
src/gate/mod.rs               # the rule
docs/security/weaker-checks.md
tests/policy_diff.rs
```

## Complexity Tracking

No violations.
