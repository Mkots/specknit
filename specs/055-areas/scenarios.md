# Scenarios: Areas of the product

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature areas` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Read the help: the commands are listed in three areas | success | yes | FR-001 | | test:areas/fr-001 | | no |
| Look for a command in the areas: it is in exactly one | success | yes | FR-002 | | test:areas/fr-002 | | no |
| Compare the help with the documentation: the areas are the same | success | yes | FR-003 | | test:areas/fr-003 | | no |
| Check a project with documents written by hand: the core commands work without skills | success | yes | FR-004 | | test:areas/fr-004 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
