# Scenarios: Focused test runs

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature test-plan` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Plan the tests with a workspace, without one, and with a broken one: packages, none, and an error | validation | yes | FR-001 | | test:test-plan/fr-001 | | no |
| Change the code of a shared package: the plan selects the packages behind it, each with its reasons | change | yes | FR-002 | | test:test-plan/fr-002 | | no |
| Change a file outside of all packages: the plan recommends the full suite and says why | failure | yes | FR-003 | | test:test-plan/fr-003 | | no |
| Plan the tests with pnpm and with Turborepo: the commands have the real names and scripts | success | yes | FR-004 | | test:test-plan/fr-004 | | no |
| Run only a part of the tests: the plan shows which ones have no result or an outdated one | success | yes | FR-005 | | test:test-plan/fr-005 | | no |
| Pass every selected test: the plan still calls itself partial and refers to `specknit verify` | success | yes | FR-006 | | test:test-plan/fr-006 | | no |
| Keep build output that Git ignores next to the packages: it is not searched, and a package that a pattern names is found | success | yes | FR-007 | | test:test-plan/fr-007 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
