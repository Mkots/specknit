# Feature Specification: Invariants that hold for every command

**Feature Branch**: `054-invariants`

**Created**: 2026-12-26

**Status**: Draft

**Input**: User description: "Define the invariants for 1.0 and test them against attacks and mistakes" (issue 124)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A green result means what it says (Priority: P1)

A team makes the gate a condition for a release. It wants to know what the gate promises, and that somebody tried to get a wrong
pass out of it.

**Why this priority**: A wrong pass is worse than no gate.

**Independent Test**: Take a project that passes, attack one input at a time, and look for a pass.

**Acceptance Scenarios**:

1. **Given** a project that passes, **When** any input of the gate is damaged, **Then** the result shows it.
2. **Given** a project that passes, **When** an assertion in a helper of several tests gets weaker, **Then** the review of each of them
   is stale.
3. **Given** a policy that demands signatures, **When** a branch takes the rule out, **Then** the trusted base still demands them.
4. **Given** a policy that demands an approval for weaker checks, **When** a branch has a defect and takes out the setting that finds it,
   **Then** the gate with a trusted base fails.

---

### User Story 2 - The fast result agrees with the full one (Priority: P1)

A pull request is checked with `specknit gate --base`. Whatever the full evaluation finds because of the change, this one finds too.

**Independent Test**: Generate workspaces and changes, and compare both evaluations.

**Acceptance Scenarios**:

1. **Given** a workspace with any dependencies, **When** some packages change, **Then** both evaluations have the same findings.

---

### User Story 3 - The maintainer changes a feature (Priority: P2)

The maintainer changes a requirement and wants to know which promise it carries.

**Independent Test**: Run `specknit impact` on a requirement of the gate.

**Acceptance Scenarios**:

1. **Given** a requirement that an invariant relies on, **When** the maintainer asks for its impact, **Then** the invariant is named.

### Edge Cases

- A damaged input is about a requirement that nobody looks at.
- An optional input is not there, which is no damage.
- The clock, the time zone, the language and the place of the project differ between two runs.
- A file has a version that this specknit does not know yet.

## Requirements *(mandatory)*

### Functional Requirements

An invariant relies on the requirements that keep it, so `specknit impact` names it when one of them changes.

#### FR-001: Determinism

`req:invariants/fr-001#1`

The same content of a project MUST give the same output, byte for byte, however often a command runs and in whatever order the
file system lists the files.

Needs: test, req:core/fr-026#*, req:gate/fr-008#*, req:query/fr-004#*

#### FR-002: Integrity of evidence

`req:invariants/fr-002#3`

A result MUST NOT count if it is about another content of the project, whatever the times of the files are, about a part of the tests,
or about fewer projects of the runner than the scenario names. If the settings demand every project, a test MUST NOT count without a
result in each project that applies to it. Without a record of what was tested, a policy that demands one MUST refuse the result. A
review MUST NOT count after a change of what its tests assert, wherever that is written, and with a base, neither MUST the links and
tests of a requirement whose text changed at the same revision, if the policy says so.

Needs: test, req:runners/fr-001#*, req:runners/fr-011#*, req:verify/fr-006#*, req:verify/fr-015#*, req:fingerprint/fr-002#*, req:fingerprint/fr-006#*, req:revision/fr-001#*, req:revision/fr-003#*, req:reporters/fr-007#*, req:reporters/fr-010#*, req:reporters/fr-011#*, req:reporters/fr-019#*, req:reporters/fr-020#*, req:reporters/fr-021#*, req:scenarios/fr-005#*, req:gate/fr-004#*, req:gate/fr-010#*, req:review-inputs/fr-001#*

#### FR-003: No silent degradation

`req:invariants/fr-003#2`

An input that cannot be read MUST NOT lead to a pass, and neither MUST a decision or a review
whose subject has disappeared. With a base in CI, a requirement MUST NOT disappear without a record of what became of it, unless the policy says so.

Needs: test, req:core/fr-030#*, req:verify/fr-008#*, req:config/fr-006#*, req:gate/fr-002#*, req:gate/fr-006#*, req:gate/fr-007#*, req:lifecycle/fr-009#*, req:lifecycle/fr-010#*

#### FR-004: Incremental correctness

`req:invariants/fr-004#1`

Everything that a full evaluation finds because of a change, the evaluation with a base MUST find too, with the same verdict. If a
dependency cannot be resolved, it evaluates more and says why.

Needs: test, req:impact/fr-002#*, req:affected/fr-002#*, req:affected/fr-003#*, req:affected/fr-004#*, req:affected/fr-005#*, req:affected/fr-009#*, req:impact-inputs/fr-001#*, req:impact-inputs/fr-002#*, req:impact-inputs/fr-003#*, req:test-plan/fr-002#*

#### FR-005: Integrity of the policy

`req:invariants/fr-005#3`

With a trusted base, a change that takes a rule, a signer or the whole policy of approvals away MUST NOT make a protected file pass
without the approval that the base demands. If the base or the change demands an approval for weaker checks, a weaker setting, a removed
scenario, a removed source of results or another place of them MUST NOT hide a defect. A report that is part of the change itself MUST NOT count
under any setting.

Needs: test, req:approval/fr-005#*, req:approval/fr-007#*, req:approval/fr-008#*, req:policy-diff/fr-001#*, req:policy-diff/fr-002#*, req:policy-diff/fr-005#*, req:verify/fr-017#*

#### FR-006: Explainability

`req:invariants/fr-006#1`

Every verdict other than a pass MUST have a finding with a code, a message and a source, every failed check of a requirement a finding
about it or about the project, and every selected requirement a reason.

Needs: test, req:gate/fr-002#*, req:gate/fr-008#*, req:affected/fr-003#*

#### FR-007: Reproducibility

`req:invariants/fr-007#1`

Another machine MUST come to the same output from the same commit and the same results of tests, whatever its directory, time zone and
language are.

Needs: test, req:core/fr-002#*, req:gate/fr-008#*, req:reporters/fr-003#*, req:reporters/fr-013#*

#### FR-008: Compatibility

`req:invariants/fr-008#1`

A format with a version MUST keep every field and its type until the version is raised, and a file with an unknown version MUST be refused
and not misread. New fields may come.

Needs: test, req:reporters/fr-001#*, req:scenario-review/fr-009#*, req:baseline/fr-003#*, req:gate/fr-008#*

### Key Entities

- **Invariant**: a promise of all commands, not of one feature.
- **Attack**: a change that would lead to a wrong pass if the invariant did not hold.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- The property tests have a fixed number of cases, and a failure prints the seed and the smallest example.
- Two runners of CI evaluate specknit itself, and their JSON reports are equal.
- No known violation is open when 1.0 is released.

## Assumptions

- Nobody protects specknit from a person who can forge the results of CI.
- No case is known to give a wrong pass. A new one gets its attack in this feature with the pull request that repairs it, or right after.
- Without a trusted base, or without the rule `require_approved_policy`, nobody promises that weaker checks are noticed, and without
  `coverage` in `verify.reports`, a test counts where it ran.
