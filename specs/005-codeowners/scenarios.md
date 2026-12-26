# Scenarios: Code Owners in Reports

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature codeowners` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Enable owners without a platform: the settings are refused, and without the setting nobody looks for owners | validation | yes | FR-001 | | test:codeowners/fr-001 | | no |
| Have several `CODEOWNERS` files: the first one in the order of the platform is used | success | yes | FR-002 | | test:codeowners/fr-002 | | no |
| Keep the project below the root of the repository: the patterns still start at the root of the repository | success | yes | FR-003 | | test:codeowners/fr-003 | | no |
| Match a path with several rules for GitHub: the last one gives the owners | success | yes | FR-004 | | test:codeowners/fr-004 | | no |
| Match a path in several sections for GitLab: each section gives its own owners | success | yes | FR-005 | | test:codeowners/fr-005 | | no |
| Break a line of `CODEOWNERS`: it is named, and the owners that the platform would still use are shown | failure | yes | FR-006 | | test:codeowners/fr-006 | | no |
| Look at a finding in the JSON and in the HTML report: its owners are next to it | success | yes | FR-007 | | test:codeowners/fr-007 | | no |
| Switch the owners on: the text output and the exit codes stay the same | success | yes | FR-008 | | test:codeowners/fr-008 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
