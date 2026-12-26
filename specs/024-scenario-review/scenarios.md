# Scenarios: Detect stale reviews of scenarios

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature scenario-review` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Approve a scenario without a terminal: nothing is recorded, and at a terminal what was shown is recorded | authorization | yes | FR-001 | | test:scenario-review/fr-001 | | no |
| Name a scenario that exists twice: it is refused with the lines, and an ID tells them apart | validation | yes | FR-002 | | test:scenario-review/fr-002 | | no |
| Look at a recorded review: it holds the requirement, the scenario and the tests, and no results or line numbers | success | yes | FR-003 | | test:scenario-review/fr-003 | | no |
| Tag a test whose source cannot be isolated: there is a reason, and the scenario cannot be approved | validation | yes | FR-004 | | test:scenario-review/fr-004 | | no |
| Weaken the assertion of a reviewed test: the review is stale and names the test | change | yes | FR-005 | | test:scenario-review/fr-005 | | no |
| Require current reviews: the word "yes" in the table no longer counts | success | yes | FR-006 | | test:scenario-review/fr-006 | | no |
| Protect `reviews.json`: its reviews count only after it is signed | authorization | yes | FR-007 | | test:scenario-review/fr-007 | | no |
| Read the skills that deal with scenarios: an agent may not record a review | authorization | yes | FR-008 | | test:scenario-review/fr-008 | | no |
| Give `reviews.json` an unknown version or two reviews of one scenario: it is an error that names the file | validation | yes | FR-009 | | test:scenario-review/fr-009 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
