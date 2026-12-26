# Scenarios: Approval of specifications with Minisign

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature approval` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Leave approvals off: no command mentions them, and nothing is demanded | success | yes | FR-001 | | test:approval/fr-001 | | no |
| Name an unknown signer or an invalid key in the policy: it is refused with exit code 2 | validation | yes | FR-002 | | test:approval/fr-002 | | no |
| Approve a document: only the holder of a protected key at a terminal can sign it, and it stays as it is | authorization | yes | FR-003 | | test:approval/fr-003 | | no |
| Approve a document: Minisign accepts the signature, and its comment names the project and the path | success | yes | FR-004 | | test:approval/fr-004 | | no |
| Change a signed document, or sign without permission: `check` and `verify` fail and name the reason | authorization | yes | FR-005 | | test:approval/fr-005 | | no |
| Hide a protected file with ignore rules or a link: it is found, and the link is a failure | authorization | yes | FR-006 | | test:approval/fr-006 | | no |
| Disable the approvals in a branch: the check against the trusted base fails | authorization | yes | FR-007 | | test:approval/fr-007 | | no |
| Delete a protected document in a branch: the check against the trusted base names it | change | yes | FR-008 | | test:approval/fr-008 | | no |
| Look at the text, the JSON, the HTML report and the summary: each shows the approvals | success | yes | FR-009 | | test:approval/fr-009 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
