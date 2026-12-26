# Scenarios: Technology stack and decisions

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature project-memory` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Set up a project with `--force` that has a stack and decisions: both stay, and neither is created unasked | success | yes | FR-001 | | test:project-memory/fr-001 | | no |
| Set up the stack twice: the second call leaves it as it is | success | yes | FR-002 | | test:project-memory/fr-002 | | no |
| Show a technology whose evidence is a manifest: its current line is shown | success | yes | FR-003 | | test:project-memory/fr-003 | | no |
| Create several decision records at the same moment: each has its own number | success | yes | FR-004 | | test:project-memory/fr-004 | | no |
| List decisions with a superseded and an unreadable one: the successor and the problem are named | validation | yes | FR-005 | | test:project-memory/fr-005 | | no |
| Show a superseded decision: its text and its current successor are there | success | yes | FR-006 | | test:project-memory/fr-006 | | no |
| Use a number twice, or refer to a missing file: the lint names the place | validation | yes | FR-007 | | test:project-memory/fr-007 | | no |
| Write a line into a decision that would define an item: the lint reports it | validation | yes | FR-008 | | test:project-memory/fr-008 | | no |
| Work on a requirement that a decision names: the decision is selected with this reason | success | yes | FR-009 | | test:project-memory/fr-009 | | no |
| Ask for the context of a task: the decisions that apply come with place and status, without their text | success | yes | FR-010 | | test:project-memory/fr-010 | | no |
| Ask for a brief: it quotes the accepted decisions that apply, within its size | success | yes | FR-011 | | test:project-memory/fr-011 | | no |
| Ask for a requirement and for a decision: each leads to the other | success | yes | FR-012 | | test:project-memory/fr-012 | | no |
| Read the skill for the stack: it records evidence, and asks before it changes a text | authorization | yes | FR-013 | | test:project-memory/fr-013 | | no |
| Read the skill for decisions: only the user accepts one | authorization | yes | FR-014 | | test:project-memory/fr-014 | | no |
| Read the other skills: they look up decisions and keep valid ones | success | yes | FR-015 | | test:project-memory/fr-015 | | no |
| Propose and accept the replacement of a decision: the brief has the old one until then, and the new one after it | change | yes | SC-001 | | test:project-memory/sc-001 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
