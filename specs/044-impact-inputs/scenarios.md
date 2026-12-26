# Scenarios: What a change of a file means

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature impact-inputs` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Change Markdown that a package contains, and a README: the first affects the package, and the second does not | change | yes | FR-001 | | test:impact-inputs/fr-001 | | no |
| Declare a file as documentation that would count by its name: the declaration wins | success | yes | FR-002 | | test:impact-inputs/fr-002 | | no |
| Change a global input: the whole project is evaluated | change | yes | FR-003 | | test:impact-inputs/fr-003 | | no |
| Select a requirement because of a declaration: the reason names the setting and its pattern | success | yes | FR-004 | | test:impact-inputs/fr-004 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
