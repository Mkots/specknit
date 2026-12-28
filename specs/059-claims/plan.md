# Implementation Plan: Claims of tasks over plain Git

**Branch**: `059-claims` | **Date**: 2026-12-28 | **Spec**: [spec.md](./spec.md)

## Summary

Three modules. `src/ledger/` has the format and the rules and knows nothing about Git. `src/remote/` is the only one that talks to a remote. `src/claim/` puts both together with the plan of the main branch.
[ADR-0014](../../.specify/memory/adr/0014-keep-claims-on-a-branch-and-let-one-command-use-the-network.md) has the decision about the branch and the network.

## Technical Context

**Language/Version**: Rust, see the [platform](../../.specify/memory/stack.md#platform)

**Primary Dependencies**: none new. `git` from `PATH`, and `ssh-keygen` for signatures

**Testing**: `tests/claims.rs`, with clones of a bare repository in a temporary directory

**Constraints**: All other commands work as before, without a remote

## Constitution Check

| Principle | Result |
|-----------|--------|
| I. Stock flashtrace is the authority | Pass |
| II. Traced requirements | Pass |
| III. No silent failures | Pass. An unreachable remote, a lost answer and an entry that does not count are shown |
| IV. The user's text is safe | Pass. Nothing in the working tree is written |
| V. One binary, no scripts | Pass. It is the only command that does not work offline, because its answer is on the remote |
| VI. Focused and simple | Pass. Asked for in issue 202. Without `specknit claim`, nothing changes. No server, no interface for other backends |
| VII. Scope of responsibility | Pass. The claims are about tasks of the project. Protecting branches is up to the remote |

## Decisions

### An entry for each commit, and not a file with the state

A signature is about one commit. With a file that has the whole state, somebody has to compare each state with the one before to see what a signer changed. With one entry in each commit, the
signature is about just this entry. The tree stays small, and the log of the branch can be read.

### The state is always computed from the start

There is no cache that could be wrong. A retry reads only what is new. A clone keeps the commits under `refs/specknit/`, so that nothing is fetched twice.

### Members are in `specknit.toml`

The settings are already read from a trusted revision elsewhere, and `policy diff` shows their changes. Minisign keys in `approvals` are for files. SSH keys are for commits, because Git can check these itself.

### Whether the ledger moved decides, and not the words of the remote

GitLab says `[remote rejected]` for a lost race and for a missing right. The words only decide whether a refusal is tried again although nothing moved, which happens when two pushes lock the branch at the same moment.

### 60 seconds, with pauses from 100 ms to 3 s

A number of attempts would mean something else on each remote. 64 separate writers need 20 seconds with 100 ms for each push. A pause is a random time up to a limit that doubles.

### The request ID is part of the claim ID

A claim has the ID `REQUEST-1`, so one name is enough to find it after a lost answer.

### A takeover names the claim that it saw first

Otherwise the second of two people who take over the task of a third one would take it from the first one, whom they do not know about.

### `ssh-keygen` checks, whatever program Git is set to

Some machines have a program for `gpg.ssh.program` that can only sign. With it, every signature looks wrong.

### Hooks of the clone do not run

A `pre-push` hook often runs all tests. The push of an entry has no code, so it uses `--no-verify`.

### Generations also count entries that do not count

Otherwise a number would be given twice after a member left.

## Project Structure

```text
src/ledger/          # format, state, rules
src/remote/          # fetch, commit, push, signatures
src/claim/           # the commands, the main branch, the output
src/cli/claim.rs
tests/claims.rs
tests/common/team.rs # people with a clone each
docs/guides/claims.md
```

**Structure Decision**: `ledger` is in the domain, `remote` among the adapters and `claim` in the application layer. The adapter knows members and texts, but not what an entry means.
