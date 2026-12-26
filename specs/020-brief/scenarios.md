# Scenarios: Brief of a change

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature brief` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Ask for a brief about a feature, a requirement or a comparison: each is possible without tasks | success | yes | FR-001 | | test:brief/fr-001 | | no |
| Ask for a brief with a constitution and without one: its rules are quoted, or named as missing | empty | yes | FR-002 | | test:brief/fr-002 | | no |
| Change a requirement that others rely on: the brief gives the shortest path to each of them | change | yes | FR-003 | | test:brief/fr-003 | | no |
| Have outdated code and missing tests: the brief marks both | change | yes | FR-004 | | test:brief/fr-004 | | no |
| Limit the size of the brief: it is never longer, and counts what it leaves out | success | yes | FR-005 | | test:brief/fr-005 | | no |
| Ask twice for a brief: it is computed anew each time, and nothing is written | success | yes | FR-006 | | test:brief/fr-006 | | no |
| Put Markdown into a requirement: the brief shows it as a quotation | authorization | yes | FR-007 | | test:brief/fr-007 | | no |
| Upgrade specknit in a project with its own `CLAUDE.md` and an edited skill: no edit is lost, and the brief has the latest revision | change | yes | SC-001 | | test:brief/sc-001 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
