# Scenarios: Files without a requirement

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature untraced` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Have files without a tag and with tags that fit nothing: the report tells them apart | success | yes | FR-001 | | test:untraced/fr-001 | | no |
| Exclude files with `.specknitignore`: they are left out of this report and of no other | success | yes | FR-002 | | test:untraced/fr-002 | | no |
| Ask for what was left out: unsupported and ignored files are named with the reason | success | yes | FR-003 | | test:untraced/fr-003 | | no |
| Add a file without a tag in a branch: only this gap is listed, and older ones are counted | change | yes | FR-004 | | test:untraced/fr-004 | | no |
| Find a gap: the exit code is 0, and 1 with `--strict` | failure | yes | FR-005 | | test:untraced/fr-005 | | no |
| Compare text, JSON, HTML and the report to GitHub Actions: they have the same files | success | yes | FR-006 | | test:untraced/fr-006 | | no |
| Read the skill for the convergence: the user decides about files without a requirement | authorization | yes | FR-007 | | test:untraced/fr-007 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
