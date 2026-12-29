# Feature Specification: Verification policies

**Feature Branch**: `041-policy`

**Created**: 2026-12-26

**Status**: Implemented

**Input**: User description: "Add verification policies: basic, standard and strict, with justified exemptions" (issue 100)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Know what a pass demanded (Priority: P1)

A maintainer wants the gate to say when a requirement has no test, no scenario or no review, instead of passing it because nobody
asked. One word selects how much is demanded, and the report repeats it.

**Why this priority**: A missing obligation can be read as a missing problem.

**Independent Test**: Run the gate with each policy on a project that has only links and passing tests.

**Acceptance Scenarios**:

1. **Given** a project without scenarios, **When** the gate runs with the policy `basic`, **Then** it passes and names the policy.
2. **Given** the same project, **When** the gate runs with `standard`, **Then** it fails and names each requirement without a scenario.
3. **Given** a `scenarios.md` that names no scenario for one requirement, **When** the gate runs with `standard`, **Then** this
   requirement fails, and the others do not.

---

### User Story 2 - Leave something out for a reason (Priority: P1)

Some requirements cannot have a test. The maintainer writes down which one, which check and why, so that a reviewer sees it.

**Why this priority**: Without exemptions, one such requirement keeps a team from using a policy at all.

**Independent Test**: Exempt a requirement without a test, and then give it one.

**Acceptance Scenarios**:

1. **Given** a requirement without a test and an exemption with a reason, **When** the gate runs, **Then** it passes and lists the
   exemption.
2. **Given** the same exemption and a requirement whose test fails, **When** the gate runs, **Then** the test still fails it.

### Edge Cases

- A profile selects a weaker policy than the project.
- An exemption names a requirement that does not exist, or a check that passes without it.
- An exemption is needed in one profile only.
- An old setting says the opposite of the policy.
- Only a part of the project is evaluated.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Three policies

`req:policy/fr-001#5`

`policy` in `specknit.toml` MUST select `"basic"`, `"standard"` or `"strict"`, and with it what `specknit gate` demands of each
evaluated requirement:

| Rule | Basic | Standard | Strict |
|---|---|---|---|
| Links, results of the tests that are needed, their age, recorded reviews | always | always | always |
| `require_passing_tests`: at least one test | no | yes | yes |
| `require_revision_on_change`: a new revision for a changed text, see `req:revision/fr-003` | warning | yes | yes |
| `require_removal_record`: a record for a removed requirement, see `req:lifecycle/fr-009`. In the profile `local` a warning at most | yes | yes | yes |
| `require_approved_policy`: a trusted person agreed to weaker checks, see `req:policy-diff/fr-005` | no | warning | yes |
| `require_scenarios`: at least one scenario that applies | no | yes | yes |
| `require_edges`: at least one edge case | no | no | yes |
| `require_current_review`: a current review of each scenario that applies, and at least one | no | no | yes |
| `require_resolved_dependencies`: everything that its tests rely on is known | warning | warning | yes |
| `require_execution_evidence`: evidence that a test ran its code | no | no | no |
| `require_review_on_joint_change`: a current review of a test that changed together with its code, see `req:joint-change/fr-007` | no | no | no |
| `require_exemption_reason`: a reason in each exemption | warning | yes | yes |

Nothing can switch off what always counts.

Needs: impl, test, req:gate/fr-007#*

#### FR-002: Single rules

`req:policy/fr-002#1`

As a table, `policy` MUST accept the `level` and each rule of it with `true`, `false` or `"warning"`. A rule that is named counts
instead of the one of the level.

Needs: impl, test

#### FR-003: A profile only adds

`req:policy/fr-003#1`

A profile MUST be able to select a stricter policy or a stricter rule. If a rule comes out weaker in a profile than in the shared
configuration, or if `gate.require_scenarios`, `gate.require_edges` or `scenarios.require_current_review` is `false` although
the policy demands the same check, the configuration is refused.

Needs: impl, test, req:config/fr-003#*, req:config/fr-006#*

#### FR-004: Each requirement counts

`req:policy/fr-004#1`

What a rule demands MUST be there for each evaluated requirement, whatever the documents of its feature have for others. If
it is absent, the requirement has a finding with a code of its own for each rule. A rule about execution evidence without a
configured directory for it is an error.

Needs: impl, test, req:execution/fr-001#*

#### FR-005: Warnings

`req:policy/fr-005#1`

What a rule with `"warning"` misses MUST be shown apart from the findings, counted, and never change the verdict.

Needs: impl, test

#### FR-006: Exemptions

`req:policy/fr-006#1`

An entry of `policy.exemptions` with a `requirement`, a `check` and a `reason` MUST lift one rule for one requirement, in both
profiles. Without a revision, it is for every revision of the requirement. It covers only what is absent: a failed test, an open
scenario, an unresolved edge case and an outdated review are still defects.

Needs: impl, test

#### FR-007: Exemptions that are wrong

`req:policy/fr-007#1`

An exemption for a requirement that does not exist, or that is not needed because the check has what the rule demands, MUST be a
defect. One without a reason is judged by `require_exemption_reason`. An exemption from a rule that the profile does not have, or
for a requirement that is not evaluated, is not judged as unnecessary.

Needs: impl, test

#### FR-008: The policy in the report

`req:policy/fr-008#1`

The report of the gate MUST name the policy and the exemptions that it used with their reasons, as text, as JSON and in the
HTML file. The JSON also has each rule.

Needs: impl, test, req:gate/fr-008#*

#### FR-009: Effective rules

`req:policy/fr-009#1`

`specknit check` MUST show the effective policy, each rule, and the setting that it comes from, as text and as JSON.

Needs: impl, test, req:config/fr-007#*

#### FR-010: Without a setting

`req:policy/fr-010#2`

Without `policy`, the policy MUST be `basic`, whose verdict is the one that the gate gave before there were policies, except that in the profile
`ci` a removed requirement needs a record. The settings `gate.require_scenarios`, `gate.require_edges` and `scenarios.require_current_review` keep their meaning, next to any policy.

Needs: impl, test

### Key Entities

- **Rule**: something that has to be there for each requirement. It demands it, warns about it, or is off.
- **Policy**: a named set of rules.
- **Exemption**: one requirement, one check, and the reason why the rule does not count for it.

## Success Criteria *(mandatory)*

### Outcomes Checked by Hand

- specknit's own CI uses a policy, with a reason for each exemption.

## Assumptions

- `specknit trace` does not change: it gives the verdict of flashtrace. Policies are about the gate.
- The older settings are about a document for each feature, the rules about each requirement. So the older ones are no aliases.
- A scenario that does not apply is no scenario of the requirement. If none applies, that is what an exemption says.
