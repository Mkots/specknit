# Scenarios: Code and test changed together

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-29

What a user can observe, and which tests show it. `specknit scenarios --feature joint-change` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Break the code and invert the expectation, use another amount, or move it to a helper: the pair is named. Change only one side: nothing is named | success | yes | FR-001 | | test:joint-change/fr-001 | | no |
| Change the function at the tag, a constant beside it, a bound file, or only a comment: the output says which it was, and the comment is nothing | validation | yes | FR-002 | | test:joint-change/fr-002 | | no |
| Change a helper or a file with data instead of the test: the pair is named with the way from the test | change | yes | FR-003 | | test:joint-change/fr-003 | | no |
| Remove a tag or a scenario, or change the text or the revision as well: each has a reason of its own | change | yes | FR-004 | | test:joint-change/fr-004 | | no |
| Change the code while an import of the test leads nowhere, or name a base that does not exist: it is unknown, with the reason | failure | yes | FR-005 | | test:joint-change/fr-005 | | no |
| Ask `impact` and the gate about the same change: both show the same, and the gate still passes | success | yes | FR-006 | | test:joint-change/fr-006 | | no |
| Demand reviews in the policy: the gate fails until the review of the scenario with this test is current | permission | yes | FR-007 | | test:joint-change/fr-007 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
