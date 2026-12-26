# Scenarios: Invariants that hold for every command

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature invariants` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Run commands repeatedly with files in another order: the output is the same, byte for byte | success | yes | FR-001 | | test:invariants/fr-001 | | no |
| Use results of another content, a part of the tests or fewer projects: they never count | failure | yes | FR-002 | | test:invariants/fr-002 | | no |
| Make an input unreadable or delete a requirement: no command passes | failure | yes | FR-003 | | test:invariants/fr-003 | | no |
| Change something and evaluate with a base: whatever the full evaluation finds is found | change | yes | FR-004 | | test:invariants/fr-004 | | no |
| Weaken the policy in a branch: a trusted base still demands the approval | authorization | yes | FR-005 | | test:invariants/fr-005 | | no |
| Produce verdicts other than a pass: each has a finding with a code, a message and a source | failure | yes | FR-006 | | test:invariants/fr-006 | | no |
| Evaluate the same commit in another directory, time zone and language: the output is the same | success | yes | FR-007 | | test:invariants/fr-007 | | no |
| Read the formats with a version: no field is lost, and an unknown version is refused | validation | yes | FR-008 | | test:invariants/fr-008 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
