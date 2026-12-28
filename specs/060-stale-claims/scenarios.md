# Scenarios: Stale claims and changes outside of a claim

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-28

What a user can observe, and which tests show it. `specknit scenarios --feature stale-claims` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Raise the revision of a requirement on the main branch: exactly the claim that relies on it is stale. Change something else: none is | change | yes | FR-001 | | test:stale-claims/fr-001 | | no |
| Change a requirement two steps away, a file that is bound to it, and then the link itself: each is listed with the way from the task | success | yes | FR-002 | | test:stale-claims/fr-002 | | no |
| Plan all features while the remote is away: claimed tasks are left out, and the stale one is named. Without claims, nothing is different | success | yes | FR-003 | | test:stale-claims/fr-003 | | no |
| Renew a stale claim: it is current with the same ID. For the claim of somebody else, or with files that somebody has, it is refused | conflict | yes | FR-004 | | test:stale-claims/fr-004 | | no |
| Demand a stricter policy on the main branch: the claim shows it and stays current | change | yes | FR-005 | | test:stale-claims/fr-005 | | no |
| Change a file outside of the claim, the box of another task, or work with a claim that was taken over: the check fails and names it | validation | yes | FR-006 | | test:stale-claims/fr-006 | | no |
| Check the commits of somebody on another machine: they are held against the claims of their author, and with required signatures a commit without one is refused | permission | yes | FR-007 | | test:stale-claims/fr-007 | | no |
| Add a file that the task needs: the check passes, and nobody else gets a task with this file. A specification is refused | validation | yes | FR-008 | | test:stale-claims/fr-008 | | no |
| Read the skills: they ask before each task and at the end, and leave renewals to the user | success | yes | FR-009 | | test:stale-claims/fr-009 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
