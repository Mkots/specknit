# Scenarios: Review of assertions

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature test-review` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Set up a project: the skill `/specknit-review-tests` is installed | success | yes | FR-001 | | test:test-review/fr-001 | | no |
| Change a test and not its requirement: the skill still takes the requirement into the review | change | yes | FR-002 | | test:test-review/fr-002 | | no |
| Read the skill for the review of tests: the reviewer has a fresh context and starts from the requirement | success | yes | FR-003 | | test:test-review/fr-003 | | no |
| Read the skill for the review of tests: it looks for each condition in all linked tests and their helpers | success | yes | FR-004 | | test:test-review/fr-004 | | no |
| Read the skill for the review of tests: a condition gets one of five verdicts | success | yes | FR-005 | | test:test-review/fr-005 | | no |
| Read the skill for the review of tests: it names the ways in which an assertion proves nothing | success | yes | FR-006 | | test:test-review/fr-006 | | no |
| Read the skill for the review of tests: it changes no file and runs no test | authorization | yes | FR-007 | | test:test-review/fr-007 | | no |
| Read the skill for the convergence: a gap in the tests becomes a task once | success | yes | FR-008 | | test:test-review/fr-008 | | no |
| Break a behaviour of the example project: its tests notice what the expected findings call covered, and nothing else | failure | yes | FR-009 | | test:test-review/fr-009 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
