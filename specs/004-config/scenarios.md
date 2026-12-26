# Scenarios: Project Configuration

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature config` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Run a command in a subdirectory: it uses `specknit.toml` from the root of the project | success | yes | FR-001 | | test:config/fr-001 | | no |
| Run without `--profile`, with `ci`, and with an unknown name: it is `local`, then `ci`, then refused | validation | yes | FR-002 | | test:config/fr-002 | | no |
| Set a value in the shared settings, the profile and an option: the option wins, then the profile | success | yes | FR-003 | | test:config/fr-003 | | no |
| Let the lint fail on warnings: the verdict changes, and the findings stay the same | success | yes | FR-004 | | test:config/fr-004 | | no |
| Enable GitHub Actions for a profile: the report is written without the option | success | yes | FR-005 | | test:config/fr-005 | | no |
| Break `specknit.toml`: the commands that read it exit with 2 and name the line and the column | validation | yes | FR-006 | | test:config/fr-006 | | no |
| Run `specknit check`: it shows the settings file, the profile and what is in effect | success | yes | FR-007 | | test:config/fr-007 | | no |
| Declare the kinds of files in a profile, or with an invalid pattern: both are refused | validation | yes | FR-008 | | test:config/fr-008 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
