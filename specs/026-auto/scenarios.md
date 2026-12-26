# Scenarios: Implementation loop

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature auto` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Start a loop for a feature with gaps in its documents: nothing changes, and each blocker is named | validation | yes | FR-001 | | test:auto/fr-001 | | no |
| Go on with a loop in another session: the former controller is refused | authorization | yes | FR-002 | | test:auto/fr-002 | | no |
| Ask for the next step: only tasks that are ready and in conflict with no running one are offered | success | yes | FR-003 | | test:auto/fr-003 | | no |
| Inspect an attempt in a tree with uncommitted changes: only what the task changed is shown | success | yes | FR-004 | | test:auto/fr-004 | | no |
| Change a file that no task names: the task cannot be accepted | authorization | yes | FR-005 | | test:auto/fr-005 | | no |
| Accept a task without evidence: it is refused, and with evidence only its own box is checked | validation | yes | FR-006 | | test:auto/fr-006 | | no |
| Let a task fail up to the limit: it is set aside, and unrelated tasks go on | failure | yes | FR-007 | | test:auto/fr-007 | | no |
| Resume after an interruption: running attempts end without being counted, and a cut-off acceptance is completed | failure | yes | FR-008 | | test:auto/fr-008 | | no |
| Change the requirement or a file of an accepted task: it is named for another look | change | yes | FR-009 | | test:auto/fr-009 | | no |
| Let the last round of convergence still find a gap: the run ends, and duplicates are refused | failure | yes | FR-010 | | test:auto/fr-010 | | no |
| Finish with a defect in the feature: the run is not complete | failure | yes | FR-011 | | test:auto/fr-011 | | no |
| Read the status after a stop: it lists tasks, attempts, reviews and the reason | success | yes | FR-012 | | test:auto/fr-012 | | no |
| Read the skill for the loop: one controller owns the record, and reviewers are independent | authorization | yes | FR-013 | | test:auto/fr-013 | | no |
| Go through the example with a rejection, an interruption and a gap: the run ends complete | success | yes | FR-014 | | test:auto/fr-014 | | no |
| Start again while a run is unfinished: it is given up only on request | authorization | yes | FR-015 | | test:auto/fr-015 | | no |
| Use a command that does not fit the state of the run: it does not fail silently, and takes `--feature` | failure | yes | FR-016 | | test:auto/fr-016 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
