# Scenarios: Monorepos

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature monorepo` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Run the checks in a package: the settings and the verdict are those of the root | success | yes | FR-001 | | test:monorepo/fr-001 | | no |
| Trace a feature whose code and tests are in several packages: all of its evidence is there | success | yes | FR-002 | | test:monorepo/fr-002 | | no |
| Leave the build output of Turborepo unignored: `check` names the directory, and does not fail | validation | yes | FR-003 | | test:monorepo/fr-003 | | no |
| Let a test fail in one package or one browser: only its requirement is not verified | failure | yes | FR-004 | | test:monorepo/fr-004 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
