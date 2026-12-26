# Scenarios: A baseline and what became of it

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature baseline` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Take only the file of a baseline to a project without Git: it has all documents and can be compared | success | yes | FR-001 | | test:baseline/fr-001 | | no |
| Freeze requirements of which one is not approved: the baseline is refused | authorization | yes | FR-002 | | test:baseline/fr-002 | | no |
| Change the file of a baseline, or create it again: both are refused | validation | yes | FR-003 | | test:baseline/fr-003 | | no |
| Compare the target with a baseline: each requirement is preserved, modified, added, removed or missing | change | yes | FR-004 | | test:baseline/fr-004 | | no |
| Decide about a removal without a reason: it does not count, and a renamed requirement is followed | validation | yes | FR-005 | | test:baseline/fr-005 | | no |
| Lose a scenario of a preserved requirement: it is reported as a loss | failure | yes | FR-006 | | test:baseline/fr-006 | | no |
| Change a text at the same revision after the baseline: it is marked | change | yes | FR-007 | | test:baseline/fr-007 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
