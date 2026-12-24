# Tasks: A specification to hand over

**Input**: Design documents from `/specs/036-export/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Hand over documents (P1)

- [x] T001 Test the documents and each reason to refuse in tests/export.rs (`req:export/fr-001#1`, `req:export/fr-002#1`, `req:export/fr-003#1`, `req:export/fr-004#1`, `req:export/fr-005#1`, `req:export/fr-006#1`, `req:export/fr-007#1`)
- [x] T002 Collect the documents in src/export/collect.rs (`req:export/fr-001#1`)
- [x] T003 Rewrite IDs and links in src/export/rewrite.rs (`req:export/fr-002#1`)
- [x] T004 Remove the history in src/export/clean.rs (`req:export/fr-003#1`)
- [x] T005 Search for private names in src/export/private.rs (`req:export/fr-004#1`)
- [x] T006 Refuse anything but text in src/export/form.rs (`req:export/fr-005#1`, `req:export/fr-006#1`)
- [x] T007 Test the preview, the confirmation and the directory in tests/export.rs (`req:export/fr-008#1`, `req:export/fr-011#1`, `req:export/fr-009#1`)
- [x] T008 Show, ask and write in src/export/report.rs and src/export/mod.rs (`req:export/fr-008#1`, `req:export/fr-011#1`, `req:export/fr-009#1`)

## Phase 2: User Story 2 - Check it before there is code (P2)

- [x] T009 Test the check in tests/export.rs (`req:export/fr-010#1`)
- [x] T010 Check documents by themselves in src/export/check.rs (`req:export/fr-007#1`, `req:export/fr-010#1`)

## Phase 3: Polish

- [x] T011 Test the example of issue 80 in tests/export.rs (`req:export/fr-002#1`, `req:export/fr-007#1`)
- [x] T012 Describe the export and the boundary of the workspaces in README.md

## Dependencies & Execution Order

Phases run in order.
