# Scenarios: Impact of a change

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature impact` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Ask for the impact of nothing, or of an unknown ID: it is an error | validation | yes | FR-001 | | test:impact/fr-001 | | no |
| Change a definition, a file with code and a test: what follows is certain, possible and nothing | change | yes | FR-002 | | test:impact/fr-002 | | no |
| Compare with a base in which a requirement was still there: it is included and marked | change | yes | FR-003 | | test:impact/fr-003 | | no |
| Look at the impact of a requirement: its own tests are apart from those of the affected ones | success | yes | FR-004 | | test:impact/fr-004 | | no |
| Change files with and without tags: the features are named, and so are the files with an unknown effect | success | yes | FR-005 | | test:impact/fr-005 | | no |
| Ask for the same impact twice: the answer is the same, and the exit code is 0 | success | yes | FR-006 | | test:impact/fr-006 | | no |
| Read the skill for the implementation: it looks up existing code before a change | success | yes | FR-007 | | test:impact/fr-007 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
