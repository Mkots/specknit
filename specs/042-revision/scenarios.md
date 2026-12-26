# Scenarios: Changed requirements need a revision

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature revision` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Change the text of a requirement that has code or gets its first, and of one without any: only the last one needs no new revision | change | yes | FR-001 | | test:revision/fr-001 | | no |
| Check a branch with a changed text: the old and the new lines are shown, and the exit code is 1 | change | yes | FR-002 | | test:revision/fr-002 | | no |
| Change a text at the same revision: the gate fails and shows both texts | failure | yes | FR-003 | | test:revision/fr-003 | | no |
| Raise a revision: only the ID in the document changes, and what still has the old one is listed | success | yes | FR-004 | | test:revision/fr-004 | | no |
| Confirm an editorial change without a terminal: nothing is recorded | authorization | yes | FR-005 | | test:revision/fr-005 | | no |
| Change a confirmed text once more: the confirmation no longer counts | authorization | yes | FR-006 | | test:revision/fr-006 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
