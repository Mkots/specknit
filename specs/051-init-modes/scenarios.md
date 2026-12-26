# Scenarios: Modes of init

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature init-modes` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Set up a project with a mode and without one: only the mode writes settings | success | yes | FR-001 | | test:init-modes/fr-001 | | no |
| Set up a project in each mode: a larger mode has the skills of the smaller ones | success | yes | FR-002 | | test:init-modes/fr-002 | | no |
| Update a project without naming a mode: it keeps its mode | change | yes | FR-003 | | test:init-modes/fr-003 | | no |
| Choose a mode in a project with settings: they get its policy and stay otherwise | success | yes | FR-004 | | test:init-modes/fr-004 | | no |
| Change to a smaller mode: no file is deleted, and the surplus skills are named | change | yes | FR-005 | | test:init-modes/fr-005 | | no |
| Read the next steps after `init`: they name nothing that the mode leaves out | success | yes | FR-006 | | test:init-modes/fr-006 | | no |
| Preview a mode: it shows what would change, and writes nothing | success | yes | FR-007 | | test:init-modes/fr-007 | | no |
| Trace a new project of each mode: the first result needs no further settings | success | yes | FR-008 | | test:init-modes/fr-008 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
