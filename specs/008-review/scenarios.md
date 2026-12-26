# Scenarios: Review of requirement changes

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature review` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Review a branch: the working tree is compared with the merge base, and a missing base comes with the command to fetch it | success | yes | FR-001 | | test:review/fr-001 | | no |
| Review with ignored and uncommitted files: both sides follow their own ignore rules, and nothing is changed | success | yes | FR-002 | | test:review/fr-002 | | no |
| Link code through a design item: the review shows it as evidence of the requirement | success | yes | FR-003 | | test:review/fr-003 | | no |
| Change a text, raise a revision, move or remove a requirement: the review tells these changes apart | change | yes | FR-004 | | test:review/fr-004 | | no |
| Remove a test of a requirement: the review names it as gone, and leaves out what was missing before | change | yes | FR-005 | | test:review/fr-005 | | no |
| Review a change: the output says what to decide, and the exit code is 0 | success | yes | FR-006 | | test:review/fr-006 | | no |
| Enable `CODEOWNERS`: the review names the owners of the changed requirements and their evidence | success | yes | FR-007 | | test:review/fr-007 | | no |
| Change a requirement that others rely on: the review names them and their references | change | yes | FR-008 | | test:review/fr-008 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
