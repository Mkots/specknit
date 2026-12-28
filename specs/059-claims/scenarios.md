# Scenarios: Claims of tasks over plain Git

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-28

What a user can observe, and which tests show it. `specknit scenarios --feature claims` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Look at the branch after a claim and a release: it has two commits that say so. Entries that break the rules are listed and do not count, and a replaced ledger or one of a newer version is refused | success | yes | FR-001 | | test:claims/fr-001 | | no |
| Claim one task in 40 clones at once: one gets it, and the others hear who has it. A remote that forbids the push is an error | conflict | yes | FR-002 | | test:claims/fr-002 | | no |
| Claim a task that waits for another feature, one whose file is taken, and one without files: each is refused with its reason | validation | yes | FR-003 | | test:claims/fr-003 | | no |
| Claim five tasks of which one is taken: the other four are claimed with one push, and none with `--all-or-nothing` | success | yes | FR-004 | | test:claims/fr-004 | | no |
| Claim twelve tasks from four controllers of one owner at once with a limit of three: three are claimed | conflict | yes | FR-005 | | test:claims/fr-005 | | no |
| Lose the connection after the push: the result is unknown, and a retry with the same request finds the one claim | failure | yes | FR-006 | | test:claims/fr-006 | | no |
| Take over a task, and use the old claim: the former agent of the same developer is refused | conflict | yes | FR-007 | | test:claims/fr-007 | | no |
| Demand signatures: entries without one or in the name of somebody else are refused by the command, and are shown and do not count if they are in the ledger | permission | yes | FR-008 | | test:claims/fr-008 | | no |
| Change the settings only in the own clone: those on the main branch still hold | validation | yes | FR-009 | | test:claims/fr-009 | | no |
| Plan and lint without a reachable remote: both work as before | failure | yes | FR-010 | | test:claims/fr-010 | | no |
| List the claims: task, owner, generation, worker and paths are there | success | yes | FR-011 | | test:claims/fr-011 | | no |
| Change a requirement that the requirement of a task relies on: a new claim has another digest for it, and the same for all others | change | yes | FR-012 | | test:claims/fr-012 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
