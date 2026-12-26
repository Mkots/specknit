# Scenarios: Layers of the code

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature layers` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Look at the interface of the library: it has nothing beyond what it says | success | yes | FR-001 | | test:layers/fr-001 | | no |
| Use a higher layer in a module: the test about the layers names it | validation | yes | FR-002 | | test:layers/fr-002 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
