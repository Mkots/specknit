# Scenarios: Context for agents

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature context` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Name another feature with `--feature`: the command uses it, and the active one stays | success | yes | FR-001 | | test:context/fr-001 | | no |
| Ask for the context of single tasks in any directory: only their requirements, code and tests are there | success | yes | FR-002 | | test:context/fr-002 | | no |
| Ask for the context of a feature: all open tasks come with phase, story, marker and paths | success | yes | FR-003 | | test:context/fr-003 | | no |
| Read the context of a task: it names only the sections of the plan and the contracts that mention its work | success | yes | FR-004 | | test:context/fr-004 | | no |
| Select tasks that name the same file or an outdated requirement: the context warns about both | validation | yes | FR-005 | | test:context/fr-005 | | no |
| Leave a clarification marker in the spec: the context lists it, together with the next checks | success | yes | FR-006 | | test:context/fr-006 | | no |
| Read the skills that work on a feature: each passes on the feature that the user names | success | yes | FR-007 | | test:context/fr-007 | | no |
| Ask for the context of a requirement with dependencies: it shows them without their code and tests | success | yes | FR-008 | | test:context/fr-008 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
