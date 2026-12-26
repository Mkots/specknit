# Scenarios: Weaker checks are visible

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature policy-diff` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Weaken, tighten and change settings in a branch: the comparison tells them apart | change | yes | FR-001 | | test:policy-diff/fr-001 | | no |
| Remove a scenario or ignore more files: the comparison lists it as weaker | change | yes | FR-002 | | test:policy-diff/fr-002 | | no |
| Remove a binding of a file: the comparison lists it as weaker, and the gate demands an approval | change | yes | FR-002 | | test:policy-diff/fr-002-bindings | | no |
| Change a workflow: the comparison says only that it changed | change | yes | FR-003 | | test:policy-diff/fr-003 | | no |
| Compare the policy with a base: the changes have stable codes, and the exit code is 0 | success | yes | FR-004 | | test:policy-diff/fr-004 | | no |
| Switch off the rule about approved policies in a branch: the gate still demands it | failure | yes | FR-005 | | test:policy-diff/fr-005 | | no |
| Let a trusted person sign the weaker settings: the gate accepts them | authorization | yes | FR-006 | | test:policy-diff/fr-006 | | no |
| Add a file to the record of the gaps: the comparison lists it as weaker | change | yes | FR-007 | | test:policy-diff/fr-007 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
