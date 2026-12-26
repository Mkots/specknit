# Scenarios: The history of requirements

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature lifecycle` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Record that a requirement was split: the record is understood, and a mistake is named with its line | validation | yes | FR-001 | | test:lifecycle/fr-001 | | no |
| Decide about a baseline with the wrong number of requirements: it is refused like in a record | validation | yes | FR-002 | | test:lifecycle/fr-002 | | no |
| Review a branch that splits a requirement: it is one change with the old and the new texts | change | yes | FR-003 | | test:lifecycle/fr-003 | | no |
| Replace a tested requirement: the successor has no evidence until it has its own | failure | yes | FR-004 | | test:lifecycle/fr-004 | | no |
| Ask for a requirement that is gone: the query shows what became of it | success | yes | FR-005 | | test:lifecycle/fr-005 | | no |
| Record a change of a requirement that never existed: the lint reports it | validation | yes | FR-006 | | test:lifecycle/fr-006 | | no |
| Lint in a shallow clone: it warns that the history is unknown and names the command to fetch it | validation | yes | FR-007 | | test:lifecycle/fr-007 | | no |
| Deprecate a requirement: it still needs its code and tests, and the query names the replacement | success | yes | FR-008 | | test:lifecycle/fr-008 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
