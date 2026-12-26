# Scenarios: Verification policies

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature policy` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Run the gate with each level: it demands the rules that the table has for it | failure | yes | FR-001 | | test:policy/fr-001 | | no |
| Name a single rule next to a level: it counts instead of the one of the level | success | yes | FR-002 | | test:policy/fr-002 | | no |
| Weaken a rule in a profile: the settings are refused | validation | yes | FR-003 | | test:policy/fr-003 | | no |
| Have a scenario for one of two requirements: the other one has a finding of its own | failure | yes | FR-004 | | test:policy/fr-004 | | no |
| Set a rule to `"warning"`: what is missing is shown and counted, and the verdict stays | success | yes | FR-005 | | test:policy/fr-005 | | no |
| Exempt a requirement without a test: it passes, but a failed test still fails it | success | yes | FR-006 | | test:policy/fr-006 | | no |
| Exempt a requirement that does not exist, or that needs no exemption: both are defects | validation | yes | FR-007 | | test:policy/fr-007 | | no |
| Read the report of the gate: it names the policy and the exemptions with their reasons | success | yes | FR-008 | | test:policy/fr-008 | | no |
| Run `specknit check`: each rule comes with the setting that it is from | success | yes | FR-009 | | test:policy/fr-009 | | no |
| Run the gate without a policy: nothing more is demanded of a requirement than before | empty | yes | FR-010 | | test:policy/fr-010 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
