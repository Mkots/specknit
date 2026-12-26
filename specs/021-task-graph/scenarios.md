# Scenarios: Task graph

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature task-graph` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Write `(depends on T001)` into a task: it waits for that one, and a shared requirement makes nobody wait | success | yes | FR-001 | | test:task-graph/fr-001 | | no |
| Mix tasks with and without `[P]` in several phases: each waits for those that come before it | success | yes | FR-002 | | test:task-graph/fr-002 | | no |
| Let two tasks depend on each other: the cycle is named with its path, and no task is ready | validation | yes | FR-003 | | test:task-graph/fr-003 | | no |
| Ask for the ready tasks: waiting, blocked and completed ones are listed apart | success | yes | FR-004 | | test:task-graph/fr-004 | | no |
| Have two parallel tasks that name the same file: they are not in one group | success | yes | FR-005 | | test:task-graph/fr-005 | | no |
| Ask for the waves: they have the order in which everything runs if each task succeeds | success | yes | FR-006 | | test:task-graph/fr-006 | | no |
| Show the graph: it has states, reasons and tasks that share a file | success | yes | FR-007 | | test:task-graph/fr-007 | | no |
| Check off a task whose prerequisite is open: the output points it out, and the exit code stays | validation | yes | FR-008 | | test:task-graph/fr-008 | | no |
| Ask in different directories of the project: the answer is the same, and nothing is written | success | yes | FR-009 | | test:task-graph/fr-009 | | no |
| Read the template and the skills for tasks: they explain the order, check it and use it | success | yes | FR-010 | | test:task-graph/fr-010 | | no |
| Print the graph as Mermaid: it shows the same tasks, and their text does not break it | success | yes | FR-011 | | test:task-graph/fr-011 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
