# Scenarios: Where the project stands

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature status` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Compare the status with the gate and the matrix: the numbers are the same | success | yes | FR-001 | | test:status/fr-001 | | no |
| Ask for the status before any test ran: the number of verified requirements is unknown and not zero | empty | yes | FR-002 | | test:status/fr-002 | | no |
| Have several findings: each belongs to a problem with its number and a command for the details | failure | yes | FR-003 | | test:status/fr-003 | | no |
| Change a text at the same revision: the status counts it, and says so if there is no base | change | yes | FR-004 | | test:status/fr-004 | | no |
| Follow the next steps in projects of different states: they fit the state | success | yes | FR-005 | | test:status/fr-005 | | no |
| Ask for the status of a project with defects: it only informs, with exit code 0 | success | yes | FR-006 | | test:status/fr-006 | | no |
| Explain one requirement, and an ID that fits nothing: everything about it, and what to name instead | validation | yes | FR-007 | | test:status/fr-007 | | no |
| Explain a requirement: every check has a reason with a file | success | yes | FR-008 | | test:status/fr-008 | | no |
| Explain an exempted requirement: the exemption and its reason are named | success | yes | FR-009 | | test:status/fr-009 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
