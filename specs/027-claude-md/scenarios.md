# Scenarios: Integration with CLAUDE.md

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature claude-md` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Run `init --force` without `--claude-md`: `CLAUDE.md` stays as it is | authorization | yes | FR-001 | | test:claude-md/fr-001 | | no |
| Update the block in a `CLAUDE.md` with other text: that text stays byte for byte | change | yes | FR-002 | | test:claude-md/fr-002 | | no |
| Edit the block or break its markers: it stays as it is, and a warning says so | validation | yes | FR-003 | | test:claude-md/fr-003 | | no |
| Add the block: it imports the constitution, starts with `specknit status` and asks for a brief | success | yes | FR-004 | | test:claude-md/fr-004 | | no |
| Create `CLAUDE.md` next to an `AGENTS.md`: a warning says that it can hide the other file | validation | yes | FR-005 | | test:claude-md/fr-005 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
