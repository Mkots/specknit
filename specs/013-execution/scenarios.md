# Scenarios: Execution evidence for Rust tests

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature execution` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Configure no evidence: the output and the exit codes are as without it | success | yes | FR-001 | | test:execution/fr-001 | | no |
| Put a tag somewhere else than in front of a function: its target is unknown, with the reason | validation | yes | FR-002 | | test:execution/fr-002 | | no |
| Repeat a test until it passes: only the coverage of the passed attempt counts | failure | yes | FR-003 | | test:execution/fr-003 | | no |
| Pass a test that never calls the code of its requirement: the pair is a miss, although the suite covers the code | failure | yes | FR-004 | | test:execution/fr-004 | | no |
| Look at a test and its requirement: every linked target is shown, and each unknown one has a reason | success | yes | FR-005 | | test:execution/fr-005 | | no |
| Demand a minimum that the exact share does not reach: `verify` exits with 1 | failure | yes | FR-006 | | test:execution/fr-006 | | no |
| Remove the directory with the evidence: `verify` exits with 2 | failure | yes | FR-007 | | test:execution/fr-007 | | no |
| Remove from the evidence what `coverage-files` does not list: `verify` shows the same result | success | yes | FR-008 | | test:execution/fr-008 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
