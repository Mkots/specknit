# Implementation Plan: Integration with an attested verdict

**Branch**: `063-integration` | **Date**: 2026-12-28 | **Spec**: [spec.md](./spec.md)

## Summary

`[coordination]` gets the list of verifiers and the lowest level of enforcement. This is the part that issue 207 needs as well, so it comes first.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `tests/integration.rs`

**Constraints**: Projects without `[coordination]` see no difference

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Nothing about IDs changes |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. A level that nobody can reach is refused |
| IV. The user's text is safe | Pass. Nothing is written |
| V. One binary, no scripts | Pass |
| VI. Focused and simple | Pass. Asked for in issue 202, and optional |
| VII. Scope of responsibility | Pass. The rights on a forge stay a statement of its administrator |

## Decisions

### Verifiers are a list of their own

A mark on a member would allow one key for both, and then an agent of this member could attest its own work. Two lists without a common key or name make that a mistake that is found when the file is read.

### Who relies on a forge says so

`enforced` can mean a hook, which specknit can try out, or rights on a forge, which it cannot see. Without `enforced_by`, a wrong setting on a forge would look the same as one that was tried.

## Project Structure

```text
src/config/file.rs           # what is refused
src/config/mod.rs            # the settings
src/policy_diff/settings.rs  # what is weaker
tests/integration.rs
```
