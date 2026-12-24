# Tasks: Integration with CLAUDE.md

**Input**: Design documents from `/specs/027-claude-md/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Every session knows the rules (P1)

- [x] T001 [US1] Test the block and the text around it in tests/claude_md.rs (`req:claude-md/fr-001#1`, `req:claude-md/fr-002#1`, `req:claude-md/fr-004#1`)
- [x] T002 [US1] Write the block in assets/claude-md.md (`req:claude-md/fr-004#1`)
- [x] T003 [US1] Insert and update it in src/scaffold/claude_md.rs (`req:claude-md/fr-001#1`, `req:claude-md/fr-002#1`)

## Phase 2: User Story 2 - Keep what a person wrote (P1)

- [x] T004 [US2] Test edited blocks, markers and AGENTS.md in tests/claude_md.rs (`req:claude-md/fr-003#1`, `req:claude-md/fr-005#1`)
- [x] T005 [US2] Warn in src/scaffold/claude_md.rs (`req:claude-md/fr-003#1`, `req:claude-md/fr-005#1`)

## Phase 3: Polish

- [x] T006 Enable it in CLAUDE.md of this repository, and keep it current in .github/workflows/ci.yml


## Dependencies & Execution Order

Phases run in order.
