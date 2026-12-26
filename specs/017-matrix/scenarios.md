# Scenarios: Traceability matrix

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature matrix` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Show the matrix of a project: each requirement has one row, together with its design | success | yes | FR-001 | | test:matrix/fr-001 | | no |
| Have links that are missing, outdated and broken: each row names all of them | failure | yes | FR-002 | | test:matrix/fr-002 | | no |
| Have tests that passed, failed, were skipped or are outdated: the rows tell them apart and hide no gap | failure | yes | FR-003 | | test:matrix/fr-003 | | no |
| Enable the approvals: each row shows that of its document, apart from the gaps | success | yes | FR-004 | | test:matrix/fr-004 | | no |
| Show the matrix as text, JSON and HTML: all have the same rows | success | yes | FR-005 | | test:matrix/fr-005 | | no |
| Look at a requirement in the matrix and in the gate: the kinds of evidence are the same | success | yes | FR-006 | | test:matrix/fr-006 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
