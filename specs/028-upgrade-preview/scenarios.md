# Scenarios: Preview of an upgrade

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature upgrade-preview` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Preview an upgrade and then run it: the upgrade does what the preview said | success | yes | FR-001 | | test:upgrade-preview/fr-001 | | no |
| Show the differences of an upgrade: files that are kept because of an edit are included | success | yes | FR-002 | | test:upgrade-preview/fr-002 | | no |
| Preview with any other option: no file changes | success | yes | FR-003 | | test:upgrade-preview/fr-003 | | no |
| Upgrade a project with a skill of its own: it is neither named nor changed | success | yes | FR-004 | | test:upgrade-preview/fr-004 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
