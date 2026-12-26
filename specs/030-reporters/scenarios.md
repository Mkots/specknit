# Scenarios: Reporters

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature reporters` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Hold the published examples against the schema: valid ones fit, and invalid ones do not | success | yes | FR-001 | | test:reporters/fr-001 | | no |
| Verify with a report that contradicts itself: exit code 2 and the reason | validation | yes | FR-002 | | test:reporters/fr-002 | | no |
| Move the project to another directory: its report still counts, but not with a path that leaves the workspace | validation | yes | FR-003 | | test:reporters/fr-003 | | no |
| Tag a test with a table of values and let one row fail: the requirement is not verified | failure | yes | FR-004 | | test:reporters/fr-004 | | no |
| Tag a suite and leave out one of its tests: the requirement is not verified | failure | yes | FR-005 | | test:reporters/fr-005 | | no |
| Verify with a report without positions: the tag is unresolved, with the reason | validation | yes | FR-006 | | test:reporters/fr-006 | | no |
| Verify the report of a filtered run: `verify` is not clean and names the reason | failure | yes | FR-007 | | test:reporters/fr-007 | | no |
| Let a hook fail: every tagged test in its scope counts as failed | failure | yes | FR-008 | | test:reporters/fr-008 | | no |
| Mark a test as expected to fail: it is shown as such and verifies nothing | failure | yes | FR-009 | | test:reporters/fr-009 | | no |
| Leave out one shard, or mix shards of two commits: there is no verdict, and the message names the files | failure | yes | FR-010 | | test:reporters/fr-010 | | no |
| Expect a report with two projects and get one: there is no verdict, and the message names what is missing | failure | yes | FR-011 | | test:reporters/fr-011 | | no |
| Verify without settings: the reports in `.specknit/results/` or that of nextest are found | success | yes | FR-012 | | test:reporters/fr-012 | | no |
| Check out the same commit elsewhere, and then change a file: the report counts, and then it does not | change | yes | FR-013 | | test:reporters/fr-013 | | no |
| Use the runner `vitest` or its own JSON: the message names the new package and the guide | validation | yes | FR-014 | | test:reporters/fr-014 | | no |
| Run Vitest with the reporter: every case is recorded with its place, project and attempts | success | yes | FR-015 | | test:reporters/fr-015 | | no |
| Run Playwright with the reporter: every case is recorded for each project, also those that never started | success | yes | FR-016 | | test:reporters/fr-016 | | no |
| Start a run: the old report is replaced by an incomplete one, and a report that cannot be written, or a link out of the project on the way to it, fails the run | failure | yes | FR-017 | | test:reporters/fr-017 | | no |
| Combine two sources of one run with different commits: there is no verdict, and both are named | validation | yes | FR-019 | | test:reporters/fr-019 | | no |
| Demand every project and run a test in one of them: the missing project is a defect | failure | yes | FR-020 | | test:reporters/fr-020 | | no |
| Leave out a project for a feature with a reason: its missing result is no defect, and the report says why | success | yes | FR-021 | | test:reporters/fr-021 | | no |
| Name an unknown project in the matrix: there is a message and no verdict | validation | yes | FR-022 | | test:reporters/fr-022 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
