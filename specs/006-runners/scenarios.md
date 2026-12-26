# Scenarios: Runners

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature runners` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Name a report by options, and an unknown runner: the first is used, and the second is refused | validation | yes | FR-001 | | test:runners/fr-001 | | no |
| List reports in a profile: they replace the shared list | success | yes | FR-002 | | test:runners/fr-002 | | no |
| Tag a test, a suite or a loop in TypeScript: the tag belongs to the declaration at this place | success | yes | FR-005 | | test:runners/fr-005 | | no |
| Declare a test in a function with several callers: its tag is unresolved, with the reason | validation | yes | FR-006 | | test:runners/fr-006 | | no |
| Verify a repository with a report for each package: tests of the same name do not influence each other | success | yes | FR-007 | | test:runners/fr-007 | | no |
| Change a source after one of several runs: the outdated report is refused | change | yes | FR-008 | | test:runners/fr-008 | | no |
| Register another adapter: the verdict, the age check and the reports work without a change | success | yes | FR-010 | | test:runners/fr-010 | | no |
| Give two nextest reports with different halves of the tests: they are refused, although every test passed in one of them | validation | yes | FR-011 | | test:runners/fr-011 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
