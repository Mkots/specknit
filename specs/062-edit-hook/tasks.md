# Tasks: Requirements before an edit

**Input**: Design documents from `/specs/062-edit-hook/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - The agent knows what a file is for (P1)

- [x] T001 [US1] Test the answer in tests/edit_hook.rs (`req:edit-hook/fr-001#1`, `req:edit-hook/fr-002#1`, `req:edit-hook/fr-003#1`, `req:edit-hook/fr-005#1`)
- [x] T002 [US1] Answer an announced edit in src/hook.rs, src/lib.rs, src/cli/args.rs, src/cli/mod.rs and src/cli/areas.rs (`req:edit-hook/fr-001#1`, `req:edit-hook/fr-002#1`, `req:edit-hook/fr-003#1`, `req:edit-hook/fr-005#1`)

## Phase 2: User Story 2 - Switch it on without losing settings (P1)

- [x] T003 [US2] Test the settings in tests/init_hooks.rs (`req:edit-hook/fr-006#1`, `req:edit-hook/fr-007#1`)
- [x] T004 [US2] Add the entry in src/scaffold/hooks.rs and src/scaffold/init.rs (`req:edit-hook/fr-006#1`, `req:edit-hook/fr-007#1`)

## Phase 3: User Story 3 - Nobody is held up (P1)

- [x] T005 [US3] Run the installed command with a missing, an old and a failing specknit in tests/init_hooks.rs (`req:edit-hook/fr-004#1`)
- [x] T006 [US3] Turn each failure into one that does not block in src/scaffold/hooks.rs (`req:edit-hook/fr-004#1`)

## Phase 4: Polish

- [x] T007 Measure the time, and write docs/guides/edit-hook.md, docs/reference/commands.md, docs/migrations/0.9.md and SECURITY.md
- [x] T008 Switch it on in .claude/settings.json, and compare it in scripts/tasks/dogfood.sh

## Dependencies & Execution Order

Phases run in order.
