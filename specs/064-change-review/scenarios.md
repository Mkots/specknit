# Scenarios: Signed independent review of a change

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-29

What a user can observe, and which tests show it. `specknit scenarios --feature change-review` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Write a rule with an unknown name, for a person with an agent, or with nobody who may review: the settings are refused | validation | yes | FR-001 | | test:change-review/fr-001 | | no |
| Take a path out, add a reviewer, stop asking for a person: the policy diff shows each as weaker, and the way back as stronger | change | yes | FR-002 | | test:change-review/fr-002 | | no |
| Change a line, a requirement or the settings after the review: the verdict is outdated, with the reason. Change something else on the main branch: it still counts | change | yes | FR-003 | | test:change-review/fr-003 | | no |
| Check the record with `ssh-keygen` alone: the signature is good. Change a letter: it is not. The claim of the author does not need the record | success | yes | FR-004 | | test:change-review/fr-004 | | no |
| Accept as a person without a terminal, as the author, or with files that are not committed: refused, and nothing is recorded | permission | yes | FR-005 | | test:change-review/fr-005 | | no |
| Work together on a change: nobody who has a commit in it can review it, also not with a second key | permission | yes | FR-006 | | test:change-review/fr-006 | | no |
| Use an unknown key, the name of somebody else, or the verdict of another change: none of them counts, and one rejection outweighs an acceptance | validation | yes | FR-007 | | test:change-review/fr-007 | | no |
| Run the gate without a review, with that of an AI on a critical path, and with that of a person: only the last one passes. A reviewer that the change adds does not count | success | yes | FR-008 | | test:change-review/fr-008 | | no |
| Look at the state before and after a review: files, reviewers and verdicts are listed, and the exit code follows | success | yes | FR-009 | | test:change-review/fr-009 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
