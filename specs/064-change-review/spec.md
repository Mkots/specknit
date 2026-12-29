# Feature Specification: Signed independent review of a change

**Feature Branch**: `064-change-review`

**Created**: 2026-12-29

**Status**: Implemented

**Input**: User description: "Demand a signed independent review of a change" (issue 207, step E of issue 202)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Nobody merges a change that only its author has seen (Priority: P1)

A team lets agents write code. Before a change reaches the main branch, somebody else has to look at it, and for the payment code that has to be a person. The team has no forge that could demand this, so the gate does.

**Why this priority**: The gate proves that tests passed and links are complete. The same agent can write the code, the tests and the record that says that everything is fine.

**Independent Test**: Demand a review for a path, change a file there, and run the gate before and after somebody else signs a verdict.

**Acceptance Scenarios**:

1. **Given** a path that needs a review, **When** a change has a file there and no verdict, **Then** the gate fails and names the file and who may review.
2. **Given** the same change, **When** a colleague accepts it, **Then** the gate passes, and the report says whose key signed and what that does not prove.
3. **Given** a critical path, **When** only an AI accepted the change, **Then** the gate fails.

---

### User Story 2 - A verdict counts only for what was looked at (Priority: P1)

The author goes on after the review, or somebody changes the requirement on the main branch. The verdict was about something else, so it no longer counts, and the reviewer hears what is different.

**Independent Test**: Accept a change, then change a line, a requirement and the settings one at a time, and something unrelated on the main branch.

**Acceptance Scenarios**:

1. **Given** an accepted change, **When** one more line changes, **Then** the verdict is outdated and the report names the file.
2. **Given** an accepted change, **When** the main branch gets an unrelated commit and the branch takes it over, **Then** the verdict still counts.

### Edge Cases

- The reviewer commits the verdict to the branch and so has a commit in the change.
- Several people have commits in the change, or one that Git attributes to a merge.
- The author adds their own name to the list of reviewers in the same change.
- A verdict of another change is copied into this one.
- One reviewer accepts and another one rejects.
- Files are not committed, so nobody knows who made them.
- The clone has only a part of the history.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Who may review what

`req:change-review/fr-001#1`

`[[coordination.reviews]]` MUST say which changed files need a review: `paths`, optional `reviewers`, and `require_person`, which is `false` by default. Reviewers are names of `coordination.members` or `coordination.verifiers`, and without a list all members. `coordination.agents` MUST name those of them whose key a program uses.
With `require_person`, these may not review. A rule without paths, with an unknown name, with an agent although it needs a person, or without anybody who may review is refused with exit code `2`, and so is a path that two rules have. If several rules fit a file, each of them has to be satisfied.

Needs: impl, test, req:integration/fr-001#1, req:claims/fr-009#1

#### FR-002: Weaker settings are shown

`req:change-review/fr-002#1`

`specknit policy diff` MUST show as weaker a path that needs no review any more, each new reviewer of a path, a path that needs no person any more, and a name that is no agent any more. The opposite of each is shown as stronger.

Needs: impl, test, req:policy-diff/fr-001#*

#### FR-003: What a verdict is about

`req:change-review/fr-003#1`

A verdict MUST be bound to

- each file of the project that differs between the merge base and `HEAD`, with its content and mode on both sides
- the revision and text of each requirement that a changed file defines, is linked to or is bound to, and of those that these rely on
- the settings in `specknit.toml` of the trusted base

If one of these is different, the verdict is outdated, and the report names what changed. Comments and line breaks in the settings, and everything else on the main branch, leave it valid. Records of reviews are no part of the change. If there are several merge bases, or a changed file has a name that is not UTF-8, the change cannot be reviewed, exit code `2`.

Needs: impl, test, impl:change-review/fr-003-requirements, impl:change-review/fr-003-reasons, req:bindings/fr-001#*, req:dependencies/fr-005#*

#### FR-004: The record of a verdict

`req:change-review/fr-004#1`

A verdict MUST be a file in `.specify/change-reviews/` with a signature beside it, so that it needs no network and no forge. `ssh-keygen -Y verify` MUST accept the signature with the namespace `specknit-change-review`. No signature that Git makes for a commit counts as one of a verdict, and the other way round.
`specknit claim check` MUST NOT count these files as a part of the change.

Needs: impl, test, impl:change-review/fr-004-signature, impl:change-review/fr-004-purpose, impl:change-review/fr-004-claims, req:stale-claims/fr-006#1

#### FR-005: Accept or reject a change

`req:change-review/fr-005#1`

`specknit review accept` and `specknit review reject --reason` MUST record the verdict of whose SSH key Git is configured to use. Unless the settings call this name an agent, specknit shows what the verdict is about and asks on the terminal, so that an agent cannot use the key of a person by accident. Without a terminal, it refuses.
It also refuses if the caller may not review any changed file, is an author of the change, or if a file is not committed. Every refusal has exit code `2` and records nothing. A new verdict of the same reviewer about the same state replaces the old one.

Needs: impl, test, impl:change-review/fr-005-sign, req:scenario-review/fr-001#*

#### FR-006: The authors of a change

`req:change-review/fr-006#1`

The authors MUST be all who signed, made, committed or co-authored a commit that the trusted base does not have, whatever became of it. A commit with nothing but records of reviews does not count, and neither does a merge that Git would make in the same way. A name stands for all keys that are listed for it. With `coordination.require_signatures`, a commit
without the signature of a listed key fails the check, and so does a wrong signature in any case. Otherwise the report MUST say that the authors are unconfirmed. If the history is incomplete, the exit code is `2`.

Needs: impl, test, req:claims/fr-008#1

#### FR-007: When a verdict counts

`req:change-review/fr-007#1`

A verdict MUST count for a file if its signature is good, its reviewer is the one whose key signed it, a rule of the trusted base for this file allows them, they are no author of the change, and it is about the present state. It has to be new since the trusted base. Each verdict that does not count is shown with the reason. A verdict that counts and rejects the change
MUST fail the check, even if others accepted it.

Needs: impl, test, req:change-review/fr-003#1, req:change-review/fr-006#1

#### FR-008: The gate demands reviews

`req:change-review/fr-008#1`

With a trusted base whose settings have `coordination.reviews`, `specknit gate` MUST fail if a changed file does not have the reviews that the rules there demand, with the files and who may review. Rules, names and keys of the change itself do not count, so rules that only the change has demand nothing yet. If the settings have rules and no trusted base is named, the profile `ci` fails with exit code `2`, and `local`
warns. A file with changes that are not committed counts as not reviewed. The report MUST say whose key signed each accepted verdict, and that this proves neither that the verdict is right nor that the reviewer was independent. Without the setting, the result is the same as before.

Needs: impl, test, impl:change-review/fr-008-report, req:gate/fr-001#*, req:change-review/fr-007#1

#### FR-009: Show where the reviews stand

`req:change-review/fr-009#1`

`specknit review check` MUST show the authors, the files that need a review, who may review them, and each verdict with its state. It exits with `1` in the same cases in which the gate would fail because of reviews. `specknit review` without a command does the same as before.

Needs: impl, test, impl:change-review/fr-009-command, req:review/fr-001#*

### Key Entities

- **Verdict**: accepted or rejected, with a reason, about one state of a change.
- **Reviewer**: a name with keys in the trusted base. A person, or an agent if `coordination.agents` has the name.
- **Author**: everybody who has a part in the commits of the change.

## Assumptions

- A signature shows whose key was used. It cannot show who used it. An AI that reviews needs a key and a context of its own, and the keys of agents that somebody starts belong under the name of this person. Only the environment can provide that.
- Whoever can push can also remove a verdict, for example a rejection. Git shows that, and specknit does not.
- specknit calls no model. A person or an agent forms the verdict.
- Files outside of the project in its repository are not covered.
