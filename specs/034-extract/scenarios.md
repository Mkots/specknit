# Scenarios: Requirements of an existing application

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature extract` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Read the skill for the extraction: it only reads the application | authorization | yes | FR-001 | | test:extract/fr-001 | | no |
| Read the skill for the extraction: it describes behaviour, and keeps the decisions of people | success | yes | FR-002 | | test:extract/fr-002 | | no |
| Set up the extraction twice: both documents are created once and then left alone | success | yes | FR-003 | | test:extract/fr-003 | | no |
| Change the text of an approved requirement: its approval no longer counts | authorization | yes | FR-004 | | test:extract/fr-004 | | no |
| List routes and flows in the inventory: each is covered, excluded, unresolved or unexamined | success | yes | FR-005 | | test:extract/fr-005 | | no |
| Leave an entry unresolved, and then break a table: the exit codes are 1 and 2 | failure | yes | FR-006 | | test:extract/fr-006 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
