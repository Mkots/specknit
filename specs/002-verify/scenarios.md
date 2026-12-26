# Scenarios: Verify

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature verify` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Let a tagged test fail, skip it or leave it out: its requirement is reported as not verified | failure | yes | FR-001 | | test:verify/fr-001 | | no |
| Pass all tests while a requirement has no code: `verify` is not clean and counts the defects of the trace | failure | yes | FR-002 | | test:verify/fr-002 | | no |
| Have tests with the same name in several modules and binaries: only the one at the tag decides | success | yes | FR-003 | | test:verify/fr-003 | | no |
| Tag a module and let one of its tests fail: the requirement is not verified | failure | yes | FR-004 | | test:verify/fr-004 | | no |
| Put a test tag where no test follows: it is reported with the reason | validation | yes | FR-005 | | test:verify/fr-005 | | no |
| Change a source file after the run: the results are refused, and the file is named | change | yes | FR-006 | | test:verify/fr-006 | | no |
| Let a test pass only when it is repeated: it counts, and is named as flaky | success | yes | FR-007 | | test:verify/fr-007 | | no |
| Run `verify` before any test ran: it exits with 2 and says how to produce results | empty | yes | FR-008 | | test:verify/fr-008 | | no |
| Make the age of a source impossible to find out: `verify` exits with 2 and names the file, but needs no lock file | failure | yes | FR-009 | | test:verify/fr-009 | | no |
| Leave out the settings for flaky tests, or half of a threshold: they are allowed, and the half one is refused | validation | yes | FR-010 | | test:verify/fr-010 | | no |
| Refuse flaky tests and repeat one until it passes: its requirement and its scenario are not verified | failure | yes | FR-011 | | test:verify/fr-011 | | no |
| Exceed the allowed share of flaky tests: `verify` reports a defect with both numbers | failure | yes | FR-012 | | test:verify/fr-012 | | no |
| Limit flaky tests with a report that does not tell the attempts: the limit is not met, and the output says why | failure | yes | FR-013 | | test:verify/fr-013 | | no |
| Link one test to several requirements: the counts have it once | success | yes | FR-014 | | test:verify/fr-014 | | no |
| Change a JSON file that one test imports: only this test is outdated, in every command | change | yes | FR-015 | | test:verify/fr-015 | | no |
| Let a test read a file whose name is computed: `verify` says that a change of it goes unnoticed | validation | yes | FR-016 | | test:verify/fr-016 | | no |
| Commit a report of passed tests: `verify` and `gate` refuse it and name the file | failure | yes | FR-017 | | test:verify/fr-017 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
