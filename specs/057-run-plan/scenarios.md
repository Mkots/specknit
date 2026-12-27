# Scenarios: A plan that CI can run

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-27

What a user can observe, and which tests show it. `specknit scenarios --feature run-plan` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Plan a changed requirement: the JSON has a unit for each suite of the package with its tests, and says why | success | yes | FR-001 | | test:run-plan/fr-001 | | no |
| Leave open which of several tasks writes a report: there are no units, and a problem names the setting | validation | yes | FR-002 | | test:run-plan/fr-002 | | no |
| Plan a task that Turborepo knows, one that it does not know, and one with shards: each has the fitting command | success | yes | FR-003 | | test:run-plan/fr-003 | | no |
| Run the gate with the reports of all units, and then without one of them: it has all that it needs, and then no verdict | failure | yes | FR-004 | | test:run-plan/fr-004 | | no |
| Change the lock file: every suite has a unit, although no task is called `test` | change | yes | FR-005 | | test:run-plan/fr-005 | | no |
| Pass only the affected part: the run summary says so, and how many requirements nobody looked at | success | yes | FR-006 | | test:run-plan/fr-006 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
