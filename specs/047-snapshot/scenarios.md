# Scenarios: One view of the project

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature snapshot` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Trace a project with a broken report: the trace does not read it and works | success | yes | FR-001 | | test:snapshot/fr-001 | | no |
| Run a command that only reads: it parses no source and no report twice | success | yes | FR-002 | | test:snapshot/fr-002 | | no |
| Compare with a base: a file that did not change is parsed once | success | yes | FR-003 | | test:snapshot/fr-003 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
