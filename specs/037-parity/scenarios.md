# Scenarios: Two systems compared

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature parity` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Name the environments by the projects of the runner: they are told apart, and a missing or shared name is refused | validation | yes | FR-001 | | test:parity/fr-001 | | no |
| Preserve, modify and add behaviour: each is held against the tests that it needs in each environment | failure | yes | FR-002 | | test:parity/fr-002 | | no |
| Remove behaviour without a test of its absence: it is reported, unless it cannot be observed | failure | yes | FR-003 | | test:parity/fr-003 | | no |
| Skip a test in one environment: the requirement is unverified | failure | yes | FR-004 | | test:parity/fr-004 | | no |
| Read the report: differences, intended changes, missing decisions and missing evidence are apart | success | yes | FR-005 | | test:parity/fr-005 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
