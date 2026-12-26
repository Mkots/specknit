# Feature Specification: Weaker checks are visible

**Feature Branch**: `043-policy-diff`

**Created**: 2026-12-26

**Status**: Implemented

**Input**: User description: "Show when a change weakens the checks themselves" (issue 105)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See what a change does to the checks (Priority: P1)

An agent has to make a pull request green. It can fix the code, or it can ask for less: remove a source of test results, take a phone out of the
test matrix, call a scenario not applicable. A reviewer sees a line in a file and has to know what it means. specknit says it.

**Why this priority**: Every verdict depends on the rules that it was made with.

**Independent Test**: Weaken a setting on a branch and compare it with `main`.

**Acceptance Scenarios**:

1. **Given** a branch that sets `gate.require_scenarios` to `false`, **When** the policies are compared, **Then** this is listed as weakened,
   with both values.
2. **Given** a branch that only demands more, **When** the policies are compared, **Then** nothing is listed as weakened.

---

### User Story 2 - Nobody weakens the checks alone (Priority: P1)

A team wants a trusted person to agree before a check becomes weaker. The change cannot switch that rule off.

**Why this priority**: A list that nobody reads stops no agent.

**Independent Test**: Run the gate with a trusted base that has the rule, on a branch that removes the rule.

**Acceptance Scenarios**:

1. **Given** the rule on `main`, **When** a branch weakens a setting, **Then** the gate fails until a person whom `main` trusts has signed the
   file.
2. **Given** the rule on `main`, **When** a branch removes the rule, **Then** the gate names that.

### Edge Cases

- The setting only moved from a profile to the shared tables.
- Only one of the profiles became weaker.
- `specknit.toml` was deleted, or did not exist in the base.
- A document cannot be read on one of the sides.
- `main` has moved on since the branch began.
- A new version of specknit has a setting that nobody ordered.
- A new rule of `approvals` has another pattern for paths that an old rule already protects.
- A source of test results keeps its name and gets another file.
- The project starts to use `[adoption]`, with a record of many files.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Settings

`req:policy-diff/fr-001#6`

The comparison MUST take the effective settings of both profiles in the merge base and in the working tree, and tell apart what became weaker, what
became stricter, and what only changed. A setting without a known order MUST be listed as changed. Weaker is:

| Setting | Weaker |
|---|---|
| `lint.fail_on`, `untraced.strict`, `gate.require_scenarios`, `gate.require_edges`, `scenarios.require_current_review`, `verify.require_fingerprint`, rules of `policy` | It demands less |
| `gate.require_evaluation`, `scenarios.inputs`, `impact.global_inputs`, `export.aliases` | An entry less |
| `policy.exemptions`, `impact.documentation` | An entry more |
| `verify.reports` | A report, a project, shards or `coverage` less, or another `results`, `root` or `runner` for a source |
| `verify.matrix` | A project less for a feature, also compared with what `coverage` demands without an entry |
| `verify.evidence` | It is gone, its `path` is another one, or the minimum is lower |
| `verify.retries` | From `fail` to `threshold` to `allow`, or a higher `max_flaky_percent` |
| `adoption.mode` | From `new-and-changed` to `new`, or no `[adoption]` |
| `approvals` | Not enabled, a path that is protected no more, one more signer for a path that was protected, another key for a signer |

A project that names its first reports, and a source that is new, are no weakening. Another place is shown with the old and the new one, also if
one of them is the default.

Rules of `approvals` are compared by the paths that their patterns can fit, not by their text and not only for the files of today: a narrower, a wider
or an overlapping pattern counts for the paths that both sides have. If this cannot be decided, it is a weakening.

Needs: impl, impl:policy-diff/fr-001-approvals, impl:policy-diff/fr-001-paths, test, req:config/fr-003#*

#### FR-002: Documents

`req:policy-diff/fr-002#3`

The comparison MUST also list as weaker: a scenario or an edge case that applied and is gone or no longer applies, a test or a project less for a
scenario, a removed review, and a new pattern in `.gitignore`, `.ignore` or `.specknitignore`, or another order of the patterns if
one of them starts with `!`. So is a file that `bindings.toml` binds to a requirement no more, because its pattern, its requirement or the whole
binding is gone. A new binding is stricter, and another relation is only a change. A new review, a confirmed editorial change
and a new case that was dismissed right away MUST be listed as changed, because nothing shows who did it.

Needs: impl, test, test:policy-diff/fr-002-bindings

#### FR-003: Files that specknit does not understand

`req:policy-diff/fr-003#1`

Of workflows and of the configuration of test runners, the comparison MUST say only that they changed.

Needs: impl, test

#### FR-004: Command

`req:policy-diff/fr-004#1`

`specknit policy diff --base REVISION` MUST list the changes with their file, and in `--json` a stable `code` for each kind of change. It
is no verdict: the exit code is `0`, or `2` if the base cannot be compared.

Needs: impl, test

#### FR-005: Rule of the gate

`req:policy-diff/fr-005#1`

With the rule `require_approved_policy`, each weakening since the trusted base MUST be a finding of `specknit gate`. The rule counts as it is in
the trusted base or in the working tree, whichever demands more, so that a change cannot switch it off. A demanded rule without
`--trusted-base` is an error with the profile `ci`, and a warning otherwise.

Needs: impl, test, req:policy/fr-002#*, req:approval/fr-007#*

#### FR-006: Approved by a trusted person

`req:policy-diff/fr-006#1`

A weakening MUST NOT be a finding if the approvals of the trusted base protect its file and the present content has a valid signature of a signer
whom they allow.

Needs: impl, test, req:approval/fr-005#*

#### FR-007: Record of the gaps

`req:policy-diff/fr-007#1`

The comparison MUST list as weaker what `.specify/adoption.json` excuses in the working tree and did not excuse in the merge base: a file, a recorded
file with another text if the mode is `new-and-changed` on both sides, and a check of a requirement. What is no longer excused is stricter. Without
`[adoption]` the record excuses nothing. The files of a project that starts with it are no weakening, because no file was demanded before. A record that cannot be
read MUST be listed as changed.

Needs: impl, test, req:adoption/fr-002#*, req:adoption/fr-003#*

### Key Entities

- **Weakening**: something counts as good that did not before, or is no longer looked at.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- specknit's own CI compares each pull request with `main`.

## Assumptions

- The text of a requirement and what it needs are part of the specification. `specknit review` and `specknit revision check` show them.
- The settings of GitHub or GitLab are not in the repository, so they are out of scope.
- A file outside of the root of the project is not compared.
