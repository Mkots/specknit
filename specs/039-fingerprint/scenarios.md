# Scenarios: Results tied to the content that was tested

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature fingerprint` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Record a fingerprint in a tree with changes: it has the commit and each file that differs | success | yes | FR-001 | | test:fingerprint/fr-001 | | no |
| Touch a file without changing it, and then change it: the results count, and then they do not | change | yes | FR-002 | | test:fingerprint/fr-002 | | no |
| Run Vitest and Playwright in a repository: the report says what was tested | success | yes | FR-003 | | test:fingerprint/fr-003 | | no |
| Record the fingerprint for a run of nextest: `verify` uses it only for the report of this run | success | yes | FR-004 | | test:fingerprint/fr-004 | | no |
| Verify a report without a fingerprint: the times decide, and a warning gives the reason | validation | yes | FR-005 | | test:fingerprint/fr-005 | | no |
| Require fingerprints and verify a report without one: exit code 2 and how to get one | failure | yes | FR-006 | | test:fingerprint/fr-006 | | no |
| Hold a file that Git ignores against the results: its time decides, and a warning names it | validation | yes | FR-007 | | test:fingerprint/fr-007 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
