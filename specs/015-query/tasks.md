# Tasks: Queries over requirements

**Input**: Design documents from `/specs/015-query/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Look a requirement up (P1)

- [x] T001 [US1] Test the lookup in tests/query.rs (`req:query/fr-001#1`, `req:query/fr-002#1`, `req:query/fr-003#1`)
- [x] T002 [US1] Find items and files in src/trace/lookup.rs (`req:query/fr-001#1`, `req:query/fr-003#1`)
- [x] T003 [US1] Show them in src/query/report.rs (`req:query/fr-002#1`)

## Phase 2: User Story 2 - Follow the references (P1)

- [x] T004 [US2] Test walks, cycles and shared items in tests/query.rs (`req:query/fr-004#1`)
- [x] T005 [US2] Walk in src/trace/graph.rs (`req:query/fr-004#1`)

## Phase 3: User Story 3 - Share a diagram (P3)

- [x] T006 [US3] Test and write the diagram in src/query/mermaid.rs (`req:query/fr-005#1`)
- [x] T007 [US3] Render a diagram with Mermaid

## Phase 4: Polish

- [x] T008 Describe the command in README.md, SECURITY.md and CONTRIBUTING.md

## Dependencies & Execution Order

Phases run in order.
