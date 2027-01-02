# Scenarios: Large repositories

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature scale` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Measure a size, a project and an unknown name: the last is refused with the list of sizes | validation | yes | FR-001 | | test:scale/fr-001 | | no |
| Generate a size twice: the workspace is the same, and the gate passes | success | yes | FR-002 | | test:scale/fr-002 | | no |
| Measure the same project twice: the counts are the same | success | yes | FR-003 | | test:scale/fr-003 | | no |
| Measure the size Small: every count is within the budget | success | yes | FR-004 | | test:scale/fr-004 | | no |
| Stop a run at its limit: the result says that it was not completed and why | failure | yes | FR-005 | | test:scale/fr-005 | | no |
| Measure a project of four times the size: the work grows no faster than the project | success | yes | FR-006 | | test:scale/fr-006 | | no |
| Tag several tests with one ID, and one test with several: all of them count | success | yes | FR-007 | | test:scale/fr-007 | | no |
| Change every requirement of a feature four times as large: the work grows no faster than the feature | success | yes | FR-008 | | test:scale/fr-008 | | no |
| Plan four times as many tasks that wait for each other: the work grows no faster than the plan | success | yes | FR-009 | | test:scale/fr-009 | | no |
| Compare partitioned and complete runs with incomplete or duplicated results | validation | yes | FR-010 | | test:scale/fr-010 | | no |
| Join the results of several machines: every outcome is there once, and a missing, repeated or foreign part is refused | validation | yes | FR-011 | | test:scale/fr-011 | | no |
| Join the evidence of several machines: every attempt keeps its coverage and its run, and missing, repeated or foreign evidence is refused | validation | yes | FR-012 | | test:scale/fr-012 | | no |
| Compare the gate reports of two runs: a changed, failed, empty or missing one is refused | failure | yes | FR-013 | | test:scale/fr-013 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
