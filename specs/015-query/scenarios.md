# Scenarios: Queries over requirements

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature query` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Ask for an ID with a mistake: similar IDs are suggested, and none is chosen | validation | yes | FR-001 | | test:query/fr-001 | | no |
| Ask for a requirement: its text, code, tests, gaps and dependencies are shown with their places | success | yes | FR-002 | | test:query/fr-002 | | no |
| Ask for a file: its requirements in all features are shown, or the reason why there are none | success | yes | FR-003 | | test:query/fr-003 | | no |
| Follow the references up or down to a limit: each item is listed once, and the output says if there is more | success | yes | FR-004 | | test:query/fr-004 | | no |
| Print a walk as a Mermaid diagram: it has the same items and links | success | yes | FR-005 | | test:query/fr-005 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
