# Feature Specification: Stale claims and changes outside of a claim

**Feature Branch**: `060-stale-claims`

**Created**: 2026-12-28

**Status**: Implemented

**Input**: User description: "Notice stale claims and changes outside of a claim" (issue 205, step C of issue 202)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Notice that the ground moved (Priority: P1)

An agent works on a task that it claimed. In the meantime somebody changes a requirement on the main branch that the task relies on. The agent hears that before its next step, and why it concerns the task.

**Why this priority**: Otherwise the work is finished for a text that no longer holds, and the review finds that out late or not at all.

**Independent Test**: Claim two tasks, change a requirement that one of them needs through another requirement, and list the claims.

**Acceptance Scenarios**:

1. **Given** two claims, **When** a requirement gets a new revision on the main branch, **Then** exactly the claim that relies on it is stale, and the answer names the way from the task to the requirement.
2. **Given** a stale claim, **When** its owner has read the new text and renews it, **Then** the claim is current with the same ID, and the answer lists what was accepted.

---

### User Story 2 - Stay in the claim (Priority: P1)

Before a change is integrated, a developer or CI wants to know whether it only touches what its author has claimed.

**Independent Test**: Change a file of the claim, one of somebody else, and the box of another task, and check the change.

**Acceptance Scenarios**:

1. **Given** a claim for one file, **When** the change has another one, **Then** the check fails, and names the file and who has it.
2. **Given** a claim that was taken over, **When** its former owner checks the change, **Then** the check fails.
3. **Given** a task that needs one more file, **When** its owner adds the file with a reason, **Then** the check passes, and nobody else can claim a task with this file.

### Edge Cases

- The requirement or the link to it is gone, so that nothing on the main branch leads to it any more.
- The plan of the feature is broken on the main branch, so nobody can compare the task.
- The new text of the task names a file that somebody else has claimed.
- The clone has a branch with the name of the main branch that already contains the change.
- The project is in a directory of the repository, and the change is outside of it.
- CI has no name of its own, and its tests have written files.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: When a claim is stale

`req:stale-claims/fr-001#1`

An active claim MUST be stale if one of its inputs differs from the main branch of the remote: the text of the task, its files or its prerequisites, the revision or text of a requirement that it names or that one of these relies on, the set of these
requirements, or a file that is bound to one of them. Any other change leaves it current, such as one of another task, of a box, or of a line break. If the task cannot be compared, because the plan of its feature is broken or it belongs to another project, the
claim is `unknown` with the reason, and never current.

Needs: impl, test, impl:stale-claims/fr-001-assess, req:claims/fr-012#1

#### FR-002: The way to the input

`req:stale-claims/fr-002#1`

For each changed requirement and bound file, specknit MUST name the shortest way that leads there from the task. If the main branch has none any more, it is the one in the commit that the claim was made for or renewed on.

Needs: impl, test, impl:stale-claims/fr-002-graph, req:dependencies/fr-005#*, req:bindings/fr-001#*

#### FR-003: Where stale claims are shown

`req:stale-claims/fr-003#1`

`specknit claim list`, `specknit claim check` and `specknit tasks ready --all` MUST name stale claims with their changed inputs. `tasks ready --all` asks no remote: it uses what the last `specknit claim` in this clone has seen, and says so. It leaves out claimed tasks, and those that
are in conflict with them wait. Without a claim, its answer is the same as before.

Needs: impl, test, impl:stale-claims/fr-003-seen, impl:stale-claims/fr-003-plan, req:claims/fr-010#1, req:claims/fr-011#1, req:project-plan/fr-004#*

#### FR-004: Renew a claim

`req:stale-claims/fr-004#1`

`specknit claim renew` MUST accept the current inputs for a claim of the caller, and list each one that changed. ID and generation stay. It is refused for a claim that ended or belongs to somebody else, for a task that is done or cannot be compared, and if the new files of the task overlap with another
claim. A claim that is current gets no entry. A repeated request has one entry.

Needs: impl, test, impl:stale-claims/fr-004-command, req:claims/fr-003#1, req:claims/fr-006#1, req:claims/fr-007#1

#### FR-005: A changed policy

`req:stale-claims/fr-005#1`

Settings that differ between the commit of the claim and the main branch MUST be shown with the claim. They do not make it stale, because the verdict about the work always uses the settings of the main branch.

Needs: impl, test, req:policy-diff/fr-001#*

#### FR-006: Compare a change with its claims

`req:stale-claims/fr-006#1`

`specknit claim check` MUST compare everything that differs from the merge base with the main branch of the remote, in the whole repository, with the claims whose IDs it gets, or with those of the owner that the change is about. It exits with `1` if a claim is missing, ended, stale, unknown or of somebody else, if its task is done on
the main branch, if a file is not in the paths of the claims, or if a `tasks.md` has another change than the boxes of the claimed tasks. A claim without paths allows all files except specifications, `.specify/`, settings and permissions. Each finding
has the file or claim, and who has the file. Main branch, settings and ledger come from the remote and never from the clone or the change. `--base` names the main branch. If the remote cannot be asked, the exit code is `2`.

Needs: impl, test, impl:stale-claims/fr-006-tasks, req:claims/fr-009#1, req:claims/fr-010#1

#### FR-007: The same check in CI

`req:stale-claims/fr-007#1`

With `--commits`, `specknit claim check` MUST look at the commits of `HEAD` that the main branch does not have, without merges, and not at the working tree. The owners are the members who signed them, or their authors if signatures are not required. With `coordination.require_signatures`,
a commit without the signature of a member is a finding, and so is always one with a wrong signature.

Needs: impl, test, impl:stale-claims/fr-007-commits, req:claims/fr-008#1

#### FR-008: Files that a task does not name

`req:stale-claims/fr-008#1`

`specknit claim widen` MUST add files or directories to a claim of the caller, with a reason that others see. They count as paths of the claim for everybody, are kept when it is renewed, and are no changed input. It is refused if another claim has
one of them. Specifications, `.specify/`, settings and permissions, paths out of the repository and patterns are refused with exit code `2`.

Needs: impl, test, req:claims/fr-003#1

#### FR-009: The skills ask

`req:stale-claims/fr-009#1`

`/specknit-implement` and `/specknit-auto` MUST run `specknit claim check` with the IDs of the claims before each task, before a box is checked and before they report the work as finished, if the tasks are claimed. They stop if it fails, and do not renew, widen or take over a claim without the
consent of the user.

Needs: impl, test, req:core/fr-025#*, req:auto/fr-013#*

### Key Entities

- **Input**: something that the work on a task relies on, see `req:claims/fr-012`.
- **Freshness**: `current`, `stale`, `unknown` or `done`.
- **Way**: the names from a task to an input, such as `billing/T001`, `req:billing/fr-001#1`, `req:login/fr-001#2`.

## Assumptions

- specknit can tell an agent that its claim is stale. It cannot stop one that does not ask. That a stale claim cannot be finished comes with the integration (issue 206).
- A change without a task, such as a new specification, has no claim. So the check is for changes that carry out tasks.
- Which prerequisites follow from phases is no input, only those that the task names.
