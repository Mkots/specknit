# Feature Specification: Claims of tasks over plain Git

**Feature Branch**: `059-claims`

**Created**: 2026-12-28

**Status**: Implemented

**Input**: User description: "Claim tasks through a ledger in Git" (issue 204, step B of issue 202)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Nobody starts what somebody else does (Priority: P1)

Several developers, each with several agents, implement one specification. They share a Git remote and nothing else. Before an agent starts a task, it claims the task,
and everybody else gets another one.

**Why this priority**: Without it, two machines do the same work, or change the same file.

**Independent Test**: Let 40 clones claim one task at the same moment, and count the winners.

**Acceptance Scenarios**:

1. **Given** a task that is ready on the main branch, **When** 40 clones claim it at once, **Then** one gets it, and the others hear who has it.
2. **Given** a claim for a file, **When** somebody claims another task with this file, **Then** the claim is refused.
3. **Given** a controller with five agents, **When** it claims five tasks of which one is taken, **Then** it gets the other four with one push.

---

### User Story 2 - A claim that can be trusted after a failure (Priority: P1)

An agent hangs, or the connection breaks in the middle of a claim. Nobody works on a task by mistake because of that.

**Independent Test**: Let the remote die after it accepted a push and before it said so.

**Acceptance Scenarios**:

1. **Given** a push without an answer, **When** the remote cannot be asked either, **Then** the result is "unknown" and not a claim, and a retry with the same request finds the claim.
2. **Given** a task that was taken over, **When** the former agent of the same developer uses its claim, **Then** it is refused.

---

### User Story 3 - Know who it is (Priority: P2)

A team wants only its members to claim tasks, each in their own name.

**Independent Test**: Write an unsigned entry, and one that is signed by somebody else, into the ledger without specknit.

**Acceptance Scenarios**:

1. **Given** a policy with signatures, **When** an entry has none or a foreign one, **Then** it does not count, and the list shows it.

### Edge Cases

- The remote refuses the push because of missing rights, in nearly the same words as after a lost race.
- The ledger was deleted or replaced with force.
- The clone is shallow, so that a part of the ledger is missing.
- An entry was written by a newer version, or by hand.
- `ssh-keygen` is not installed, or Git is set to a program that can only sign.
- Two people take over the task of a third one at the same moment.
- A task names no files.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: The ledger

`req:claims/fr-001#1`

The claims MUST be on the ordinary branch `specknit/claims` of the remote, with one commit for each change and one file, `entry.json`, that has a version. The state follows from all
entries in their order. An entry that breaks the rules or is none has no effect and is listed. One of an unknown version or kind ends each command with exit code `2`, and so do a
ledger that does not continue what the clone has seen and a clone that has only a part of it. Working tree, index and branches of the clone stay as they are.

Needs: impl, test, impl:claims/fr-001-fold, impl:claims/fr-001-entry, impl:claims/fr-001-commit

#### FR-002: One winner

`req:claims/fr-002#1`

A claim MUST be a push without force on top of the ledger that it was decided with, so that at most one of several succeeds. After a lost race, `specknit claim` decides again with the new ledger, after a pause that
grows, until the time of `--wait` is over. It tells a lost race from a refusal of the remote by whether the ledger moved. A refusal is an error with the words of the remote, exit code `2`. A push that
changed nothing is no claim.

Needs: impl, test, impl:claims/fr-002-push, req:claims/fr-001#1

#### FR-003: What can be claimed

`req:claims/fr-003#1`

A task MUST be ready on the main branch of the remote to be claimed: not done, with nothing open that it needs, in a feature whose plan has no problems. It is refused if one of its paths overlaps
with one of another claim. A task that names no files, or has a prerequisite in words, is claimed only while there is no other claim, and keeps all others away. A claim whose task is done on the main branch keeps nobody
away. The refusal names the reason and who is in the way. `[P]` does not matter for claims, because paths and prerequisites say more.

Needs: impl, test, impl:claims/fr-003-planned, req:project-plan/fr-002#*, req:project-plan/fr-005#*

#### FR-004: Several tasks at once

`req:claims/fr-004#1`

`specknit claim take` MUST accept several tasks and write their claims with one push. It takes those that it can get, gives a reason for each other one, and exits with `1` if there is one. With `--all-or-nothing`, it takes all or none.

Needs: impl, test, req:claims/fr-003#1

#### FR-005: A limit for each owner

`req:claims/fr-005#1`

With `coordination.max_active`, no owner MUST get more active claims than that, also with several commands at once. A task that is done on the main branch does not count.

Needs: impl, test, req:claims/fr-009#1

#### FR-006: A lost connection

`req:claims/fr-006#1`

Each command that writes MUST have a request ID, which the user can choose with `--request`, and a request never has two entries. If the remote does not answer after a push, specknit asks it whether the entry is there. If that
is not possible either, the result is "unknown" with exit code `2` and the ID. The same command with this ID finds the entry, and says what holds now. A remote that cannot be asked before anything was sent is an error with exit code `2`.

Needs: impl, test, impl:claims/fr-006-answer, impl:claims/fr-006-request, req:claims/fr-002#1

#### FR-007: The end of a claim

`req:claims/fr-007#1`

Each claim MUST have an ID of its own and a generation, which is higher for each further claim of a task. `specknit claim release` needs the ID and works only for the owner of an active claim. `specknit claim takeover` needs a
reason, ends the claim of somebody and makes a new one. If the claim changes in the meantime, the takeover is refused. Whoever uses an ID that was taken over is refused, also if the owner is the same. Claims do not expire.

Needs: impl, test, impl:claims/fr-007-takeover, req:claims/fr-001#1

#### FR-008: Who the owner is

`req:claims/fr-008#1`

The owner MUST be the member whose SSH key signed the commit. An entry in the name of somebody else does not count. With `coordination.require_signatures`, one without the signature of a member does not count either, and the command refuses to write one.
Otherwise the owner is the name in Git and is shown as unconfirmed. If a signature cannot be made or checked, for example because `ssh-keygen` is missing, that is an error and never an unsigned claim.

Needs: impl, test, impl:claims/fr-008-signer, impl:claims/fr-008-check, req:claims/fr-009#1

#### FR-009: The settings of a team

`req:claims/fr-009#1`

`[coordination]` in `specknit.toml` MUST have `require_signatures`, `max_active` and `members`, a list of public SSH keys for each name. `specknit claim` uses only the settings on the main branch of the remote. Invalid names and keys, a key of two members,
and required signatures without members are refused with exit code `2`. `specknit policy diff` shows as weaker that signatures are no longer required or that a member has another key.

Needs: impl, test, impl:claims/fr-009-settings, impl:claims/fr-009-weaker, req:config/fr-001#*, req:policy-diff/fr-001#*

#### FR-010: One command uses the network

`req:claims/fr-010#1`

Only `specknit claim` MUST ask a remote, and only when it is called. One module runs `git fetch`, `git ls-remote` and `git push`, with the configuration of the user, and the rules for claims know nothing about Git. All other commands work without a remote.

Needs: impl, test, impl:claims/fr-010-command

#### FR-011: The list

`req:claims/fr-011#1`

`specknit claim list` MUST show each active claim with task, ID, generation, owner, age, paths, and the worker and session that the owner stated, and each entry that does not count with the reason. `--all` adds the claims that ended. The age comes from
clocks that nobody checked.

Needs: impl, test, req:claims/fr-001#1

#### FR-012: What a claim relies on

`req:claims/fr-012#1`

A claim MUST keep digests of what the work relies on, as the main branch had it: the text of the task, its prerequisites, the requirements that it names and all that these rely on, and the files that are bound to one of them. Line breaks and indentation do not
matter.

Needs: impl, test, req:dependencies/fr-005#*

### Key Entities

- **Ledger**: all entries on the branch `specknit/claims`.
- **Entry**: one change, such as a take with several claims.
- **Claim**: the right of one owner to work on one task. It is active, released or superseded.
- **Request**: what one command wants. Its ID makes a retry safe.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- With 100 ms for each push, 4 workers have their claims after 2 seconds, 16 after 6 and 64 after 20. With one controller for each of four developers, 128 tasks are claimed after 2 seconds. See the [guide](../../docs/guides/claims.md#how-many-can-take-part).
- A race of 40 clones on gitlab.com has one winner. This was tried with scripts and not with specknit.

## Assumptions

- Whoever can push to the remote can bypass the protocol. A protected branch keeps the ledger from being deleted or replaced.
- `submitted` and `finished` come with the integration (issue 206), `stale` and `renew` with issue 205. Until then, a checked box on the main branch ends the effect of a claim.
