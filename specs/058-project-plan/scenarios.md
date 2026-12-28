# Scenarios: One plan for all features

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-28

What a user can observe, and which tests show it. `specknit scenarios --feature project-plan` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Name a task of another feature as a prerequisite: `specknit context` shows it, and names without a group still mean the own feature | success | yes | FR-001 | | test:project-plan/fr-001 | | no |
| Check off a task that another feature waits for: the waiting task becomes ready, with `--all` and in the plan of its own feature | change | yes | FR-002 | | test:project-plan/fr-002 | | no |
| Let the tasks of three features depend on each other in a circle: the path is named, and only a fourth feature is planned | validation | yes | FR-003 | | test:project-plan/fr-003 | | no |
| Break the list of one feature: its problems are shown, the tasks of the others are still offered, and the exit code is 1 | failure | yes | FR-004 | | test:project-plan/fr-004 | | no |
| Name the same file in two features: only the task of the first one is ready, and the other one says why it waits | validation | yes | FR-005 | | test:project-plan/fr-005 | | no |
| Ask for the waves of three features with shared files and prerequisites: each file is in a wave only once | success | yes | FR-006 | | test:project-plan/fr-006 | | no |
| Ask in another directory, without Git and with another active feature: the answer is the same, and nothing is written | success | yes | FR-007 | | test:project-plan/fr-007 | | no |
| Let the last task of a run need another feature: the run stops with the name of that task, and goes on once it is done | failure | yes | FR-008 | | test:project-plan/fr-008 | | no |
| Read the template and the skill: both show the form, and the skill checks the common plan | success | yes | FR-009 | | test:project-plan/fr-009 | | no |
| Plan 25 and 100 features: the work grows in proportion | success | yes | FR-010 | | test:project-plan/fr-010 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
