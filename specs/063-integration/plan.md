# Implementation Plan: Integration with an attested verdict

**Branch**: `063-integration` | **Date**: 2026-12-28 | **Spec**: [spec.md](./spec.md)

## Summary

`[coordination]` gets the list of verifiers and the lowest level of enforcement. This is the part that issue 207 needs as well, so it came first.
`src/claim/finish.rs` judges the work and sends it, `src/claim/hook.rs` refuses everything else on a server, and `src/claim/reading.rs` decides for both which entries count.
[ADR-0018](../../.specify/memory/adr/0018-move-the-main-branch-only-together-with-a-verdict.md) has the decision.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new

**Testing**: `tests/integration.rs`, `tests/claim_finish.rs` and `tests/claim_hook.rs`, with clones of a bare repository in a temporary directory

**Constraints**: Projects without `[coordination]` see no difference

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass. Nothing about IDs changes |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. A level that nobody can reach is refused, and an entry that does not count is listed |
| IV. The user's text is safe | Pass. Nothing in the working tree is written, and branches only move forward |
| V. One binary, no scripts | Pass. A hook is one line that calls `specknit` |
| VI. Focused and simple | Pass. Asked for in issue 202, and optional |
| VII. Scope of responsibility | Pass. The rights on a forge stay a statement of its administrator |

## Decisions

### Verifiers are a list of their own

A mark on a member would allow one key for both, and then an agent of this member could attest its own work. Two lists without a common key or name make that a mistake that is found when the file is read.

### Who relies on a forge says so

`enforced` can mean a hook, which specknit can try out, or rights on a forge, which it cannot see. Without `enforced_by`, a wrong setting on a forge would look the same as one that was tried.

### The gate runs in the same process

`finish` calls the gate with the settings of the base as text, the profile `ci`, and the base as trusted revision. So the verdict is that of `specknit gate --trusted-base`, and no report of it can be forged between two programs.

### When the main branch moved

`finish` stops and says so. It does not merge or rebase, because the reports of the tests are about another commit then.

### Who may speak for the commits

The owner who submits work signs an entry with its commit, so the commits themselves need no signature. In CI, without such an entry, they still do.

### The key of the verifier

specknit cannot see where a key is. It refuses one that is a member's too, and the [guide](../../docs/guides/integration.md#keep-the-key-of-the-verifier-away-from-agents) says where to keep it: a protected secret in a team, and a key that needs a touch for a developer alone.

### GitLab without a paid plan

A deploy key can be the only one that pushes to the main branch. GitLab gives the same right to the account that added it, so this account must be one that nobody works with.

### A member who left

Entries of somebody whose key was removed do not count for claims. The finish entry names the settings of its base, where they still did, so their finished tasks stay finished.

## Project Structure

```text
src/config/file.rs           # what is refused
src/config/mod.rs            # the settings
src/policy_diff/settings.rs  # what is weaker
src/ledger/finish.rs         # the entry, and who may submit, withdraw and finish
src/claim/reading.rs         # which entries count
src/claim/finish.rs          # submit and finish
src/claim/doctor.rs          # try the remote
src/claim/audit.rs           # commits without an entry
src/claim/hook.rs            # what a bare repository refuses
src/remote/push.rs           # atomic pushes and probes
src/remote/history.rs        # what continues what
tests/integration.rs
tests/claim_finish.rs
tests/claim_hook.rs
```
