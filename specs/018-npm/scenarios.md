# Scenarios: Installation from npm

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature npm` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Look at the package `specknit`: it leads to one package for each platform, in exactly its own version | success | yes | FR-001 | | test:npm/fr-001 | | no |
| Install the packages: they have no scripts and no dependencies besides those for the platforms | success | yes | FR-002 | | test:npm/fr-002 | | no |
| Call the installed command: arguments, streams, exit code and signals are those of the executable | success | yes | FR-003 | | test:npm/fr-003 | | no |
| Start the command without an executable for the platform: it names the supported ones and exits with 2 | failure | yes | FR-004 | | test:npm/fr-004 | | no |
| Pack a wrong executable: the check before the release refuses the package | validation | yes | FR-005 | | test:npm/fr-005 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
