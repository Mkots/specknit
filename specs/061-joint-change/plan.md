# Implementation Plan: Code and test changed together

**Branch**: `061-joint-change` | **Date**: 2026-12-29 | **Spec**: [spec.md](./spec.md)

## Summary

`src/impact/joint/` computes the findings once from the comparison that `gate --base` already has. `specknit impact` and the gate show them, and `src/gate/joint.rs` applies the rule of the policy.
[ADR-0016](../../.specify/memory/adr/0016-show-joint-changes-as-a-question.md) has the decision.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `tests/joint_change.rs`, with projects in TypeScript and Rust in temporary repositories

**Constraints**: without a base, the gate does no more work than before

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. The links are those of the trace, and no tag is new |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. What cannot be told is `joint.unknown`, and a base that cannot be used is named |
| IV. The user's text is safe | Pass. Nothing is written |
| V. One binary, no scripts | Pass |
| VI. Focused and simple | Pass. Asked for in issue 219. Information without a setting, and one rule |
| VII. Scope of responsibility | Pass. It compares files of the project |

## Decisions

### In `impact` and in the gate, not in `review`

`impact` already says which code and tests a change touches, and the gate is what CI runs. `review` is about requirements that changed, and this is about those that did not.

### The declaration where the source allows it, and else the file

Only looking at the declaration would miss a constant below the function. Only looking at the file would name each requirement of a large file. So both count, the output says which it was, and the exact ones come first.

### The base is read without a runner

The declarations of the runners need a workspace that the base may not have. `src/inputs/places.rs` finds the test at a tag by its source alone, on both sides in the same way.

### Inputs are compared by content

A helper that only moved to another file is the same helper. A file that got a tag for code is compared as a whole, because otherwise a tag would hide its change.

### A doubt only counts if something can be hidden

An import that cannot be resolved could lead to a changed file. If no other file changed than the code and the test, it cannot, and there is nothing to report.

### No limit to paths, and no exemption

Nobody asked for either yet. A recorded review is the way out for a single test.

## Project Structure

```text
src/impact/joint/mod.rs        # the pairs and their reasons
src/impact/joint/sides.rs      # what changed in the code and in a test
src/impact/joint/scenarios.rs  # scenarios that are gone
src/impact/joint/report.rs
src/inputs/places.rs           # what is at a tag
src/gate/joint.rs              # the rule
tests/joint_change.rs
```
