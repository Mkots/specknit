# Scenarios: Start in an existing project

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature adoption` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Record the gaps on two computers: the files are the same | success | yes | FR-001 | | test:adoption/fr-001 | | no |
| Change a recorded file without a requirement: with `new-and-changed` it is no longer excused | change | yes | FR-002 | | test:adoption/fr-002 | | no |
| Add a file without a requirement: the gate fails, also with a base | failure | yes | FR-003 | | test:adoption/fr-003 | | no |
| Close a recorded gap: the gate asks to take it out of the record, which never grows unasked | change | yes | FR-004 | | test:adoption/fr-004 | | no |
| Ask how far the project is: files, requirements and tests are counted, and nothing changes | success | yes | FR-005 | | test:adoption/fr-005 | | no |
| Look at a percentage: it comes with its number and the whole, and is rounded down | success | yes | FR-006 | | test:adoption/fr-006 | | no |
| Set the mode of the adoption to an unknown value: it is refused, and without one the default counts | validation | yes | FR-007 | | test:adoption/fr-007 | | no |
| Set up an existing project: the adoption is on, and the next step is to record | success | yes | FR-008 | | test:adoption/fr-008 | | no |
| Follow the guide in an existing repository: it ends with a check that works | success | yes | FR-009 | | test:adoption/fr-009 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
