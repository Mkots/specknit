# Scenarios: Integration with an attested verdict

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-28

What a user can observe, and which tests show it. `specknit scenarios --feature integration` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Give a verifier the name or the key of a member: the settings are refused | validation | yes | FR-001 | | test:integration/fr-001 | | no |
| Demand a level without a verifier, or an unknown one: the settings are refused | validation | yes | FR-002 | | test:integration/fr-002 | | no |
| Add a verifier, lower the level and rely on a forge: the policy diff shows each as weaker, and the way back as stronger | change | yes | FR-003 | | test:integration/fr-003 | | no |
| Submit work: its files stay taken, and nobody can take it over or change the claim until it is withdrawn | success | yes | FR-004 | | test:integration/fr-004 | | no |
| Finish a claim: the main branch and the ledger move together. If the claim or the main branch changes while a hook runs, neither moves | conflict | yes | FR-005 | | test:integration/fr-005 | | no |
| Finish without being a verifier, or bring the own key along in the change: the settings of the base count, and it is refused | permission | yes | FR-006 | | test:integration/fr-006 | | no |
| Ask the doctor about a remote without a hook, with half of it, with a whole one, and without rights: each is named | validation | yes | FR-007 | | test:integration/fr-007 | | no |
| Merge work whose claim was taken over: the audit shows the merge | validation | yes | FR-008 | | test:integration/fr-008 | | no |
| Finish a task without checking its box: a task of another feature that waits for it can be claimed | success | yes | FR-009 | | test:integration/fr-009 | | no |
| Push the main branch alone, or with a verdict of a developer, about another commit or an older base: the server refuses it | permission | yes | FR-010 | | test:integration/fr-010 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
