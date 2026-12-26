# Scenarios: Files that belong to a requirement

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature bindings` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Bind files to the requirements of a feature: the file is understood, and a mistake is named with its line | success | yes | FR-001 | | test:bindings/fr-001 | | no |
| Change a bound file: its requirement is selected and shown | change | yes | FR-002 | | test:bindings/fr-002 | | no |
| Bind a file to a requirement without code: the trace and the gate still miss the code | failure | yes | FR-003 | | test:bindings/fr-003 | | no |
| Bind a file to an unknown requirement, or with a pattern without a file: an error and a warning | validation | yes | FR-004 | | test:bindings/fr-004 | | no |
| Compare a binding with a link of the trace: every output says which of the two it shows | success | yes | FR-005 | | test:bindings/fr-005 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
