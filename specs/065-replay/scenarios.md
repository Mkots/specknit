# Scenarios: Old tests on new code

**Feature**: [spec.md](./spec.md) | **Created**: 2027-01-02

What a user can observe, and which tests show it. `specknit scenarios --feature replay` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Change code, test and helper: the plan names both commits, the test, and both files to bring back | success | yes | FR-001 | | test:replay/fr-001 | | no |
| Move the test, or rename what it imports: the pair is inconclusive with the reason | change | yes | FR-002 | | test:replay/fr-002 | | no |
| Hand in reports without a combination, of another commit, or with another helper: they are refused with the reason | validation | yes | FR-003 | | test:replay/fr-003 | | no |
| Break the code and change the expectation: the pair needs attention. Refactor both: no difference is found | success | yes | FR-004 | | test:replay/fr-004 | | no |
| Evaluate a test that failed before, is flaky, or could not be loaded: it is inconclusive | failure | yes | FR-005 | | test:replay/fr-005 | | no |
| Raise the revision with a new text: the old test may fail, and the answer says why | change | yes | FR-006 | | test:replay/fr-006 | | no |
| Plan and evaluate a change that needs attention: the exit code is 0, and no file changed | success | yes | FR-007 | | test:replay/fr-007 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
