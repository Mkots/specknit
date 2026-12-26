# Scenarios: Reporters for other test runners

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature conformance` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Validate a directory with a broken report: it says what is wrong, and exits with 1 | validation | yes | FR-001 | | test:conformance/fr-001 | | no |
| Validate a report without positions: it is valid, and a note names the limit | success | yes | FR-002 | | test:conformance/fr-002 | | no |
| Leave out the reports of a case: the suite fails, and refuses a directory that is no case | failure | yes | FR-003 | | test:conformance/fr-003 | | no |
| Leave out a case with a reason: it is shown, but the essential cases cannot be left out | validation | yes | FR-004 | | test:conformance/fr-004 | | no |
| Check the right and the broken example of each case: the first passes, and the second does not | validation | yes | FR-005 | | test:conformance/fr-005 | | no |
| Run the suite with real reports of Playwright: they are there for every case | success | yes | FR-006 | | test:conformance/fr-006-playwright | | no |
| Run the suite with real reports of Vitest: they are there for every case | success | yes | FR-006 | | test:conformance/fr-006-vitest | | no |
| Follow the guide for the test runner of Node.js: the example makes real reports for the suite | success | yes | FR-008 | | test:conformance/fr-008 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
