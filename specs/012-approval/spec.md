# Feature Specification: Approval of specifications with Minisign

**Feature Branch**: `012-approval`

**Created**: 2026-12-23

**Status**: Implemented

**Input**: User description: "Support opt-in approval of specifications with Minisign" (issue 37)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Nothing changes without protection (Priority: P1)

Most projects do not want approvals. They get the same output and exit codes as before and need no keys.

**Why this priority**: The feature must not cost anything where it is not used.

**Independent Test**: Run `check` and `verify` in a project without `[approvals]`, with a stray signature in it.

**Acceptance Scenarios**:

1. **Given** no `[approvals]` table or a disabled one, **When** the user runs `init`, `check` or `verify`, **Then** output
   and exit codes do not mention approvals.
2. **Given** a stray `spec.md.minisig` in such a project, **When** `check` runs, **Then** it is ignored.

---

### User Story 2 - A reviewer approves a spec (Priority: P1)

An agent that has to make a failing check pass can weaken the requirement instead of the code. The maintainer wants a
trusted person to approve the text.

**Why this priority**: It is the purpose of the feature.

**Independent Test**: Protect `specs/*/spec.md`, approve one spec, change one word, run `specknit check`.

**Acceptance Scenarios**:

1. **Given** a protected spec, **When** the reviewer runs `specknit approve specs/001-auth/spec.md`, **Then** a signature
   is written next to it, the spec stays as it was, and `check` and `verify` accept it with the public key alone.
2. **Given** an approved spec, **When** someone changes it, **Then** both commands fail and name the path and the reason.
3. **Given** two specs with the same text, **When** the signature of one is copied to the other, **Then** it is refused.

---

### User Story 3 - A change cannot switch the protection off (Priority: P1)

The policy is in the repository, so a pull request can change it. CI should hold the change against the policy of the
branch it goes to.

**Why this priority**: Without it, the protection ends where an agent edits `specknit.toml`.

**Independent Test**: On a branch, disable the approvals or replace a key, and run `check --trusted-base main`.

**Acceptance Scenarios**:

1. **Given** a protected base, **When** a change disables the approvals, replaces a key or drops a pattern, **Then**
   `check --trusted-base` fails, even if every document still has its signature.
2. **Given** a protected base, **When** a change deletes a document together with its signature, **Then** the check names
   the deleted document.

### Edge Cases

- A protected document is a symbolic link, or is in a linked directory.
- `.gitignore` hides a protected document. It is still protected.
- The branch is behind its base. What only the base changed is not blamed on the branch.
- A tag has the same name as the trusted branch.
- A change adds a second project root below the first one.
- A signature is left over from a deleted document.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Off by default

`req:approval/fr-001#1`

Approvals MUST only be enforced if `approvals.enabled` is `true` in `specknit.toml`, or in that of the trusted base.
Otherwise, output, JSON and exit codes of all commands MUST be as without the feature, whatever signatures the project
has. No command needs an installed Minisign.

Needs: impl, test

#### FR-002: The policy

`req:approval/fr-002#1`

The table `approvals` MUST hold an identifier of the project, named public keys, and rules. A rule gives the signers for
patterns of paths, where `*` matches within a name and `**` any number of directories. The policy is the same for all
profiles. An enabled policy that is incomplete, names an unknown signer, or has an invalid key or pattern MUST be refused
with exit code `2`.

Needs: impl, test

#### FR-003: Explicit approval

`req:approval/fr-003#1`

Only `specknit approve FILE...` MUST sign. It asks for the password of the secret key on the terminal, and has no other
way to get it. It MUST refuse a key without a password, a key inside the repository, a key that the policy does not allow
for each of the files, and a file that is not protected. If it refuses one file, it signs none. The document is not
changed.

Needs: impl, test

#### FR-004: Standard signatures bound to their place

`req:approval/fr-004#1`

An approval MUST be a detached Minisign signature of the bytes of the file, stored as `FILE.minisig`. Its trusted comment
MUST name the project and the path from the root of the repository. A signature that the `minisign` tool makes with this
comment counts as well.

Needs: impl, test

#### FR-005: What is refused

`req:approval/fr-005#1`

`check` and `verify` MUST accept a protected file with one valid signature of a signer that a matching rule allows, and
fail for every other one. They name the path and the reason, and tell apart: no signature, one that cannot be read, one
that does not fit the content, one of a key without permission, and one made for another place or project. They MUST work
offline and without a secret key.

Needs: impl, test

#### FR-006: No protected file is overlooked

`req:approval/fr-006#1`

Protected files MUST be found also if ignore rules hide them. A link at a protected path or to a directory that may hold
protected files is a failure, except below `node_modules`. So is a signature that is a link or has no document. `check` MUST name
patterns that match nothing.

Needs: impl, test

#### FR-007: The policy of a trusted base

`req:approval/fr-007#1`

With `--trusted-base REVISION`, `check` and `verify` MUST enforce the policy of that revision and the one in the working
tree. A change of the base's policy MUST fail, unless the base protects `specknit.toml` and the new one is approved. A
policy that the change did not touch is no change. If the revision is missing or ambiguous, has no common history with
`HEAD`, or has another project root, the exit code is `2`.

Needs: impl, test

#### FR-008: Deleted documents

`req:approval/fr-008#1`

With `--trusted-base`, a file that the policy of the base protects and that the change deleted or moved MUST be a failure
of its own, so that a person looks at it.

Needs: impl, test

#### FR-009: Reports

`req:approval/fr-009#1`

If approvals are enforced, `check` and `verify` MUST show them as text and in `--json`, and `verify` also in its HTML
report and the run summary.

Needs: impl, test

### Key Entities

- **Policy**: who may approve which files, with which public keys.
- **Approval**: a signature next to a document.
- **Trusted base**: the revision whose policy a change cannot influence.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- The `minisign` tool accepts a signature of `specknit approve`, and `specknit check` one of the tool.

## Assumptions

- A valid signature says that the text was approved once. It does not say that it is the latest approved text, so going
  back to an older approved version is not noticed.
- CI runs a workflow and a specknit that the change cannot replace. Protecting them is up to the repository.
- One signature is enough. Approval by several people, remote storage and write protection are out of scope.
