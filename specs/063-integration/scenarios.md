# Scenarios: Integration with an attested verdict

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-28

What a user can observe, and which tests show it. `specknit scenarios --feature integration` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Give a verifier the name or the key of a member: the settings are refused | validation | yes | FR-001 | | test:integration/fr-001 | | no |
| Demand a level without a verifier, or an unknown one: the settings are refused | validation | yes | FR-002 | | test:integration/fr-002 | | no |
| Add a verifier, lower the level and rely on a forge: the policy diff shows each as weaker, and the way back as stronger | change | yes | FR-003 | | test:integration/fr-003 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
