# Tasks: Impact of a change

**Input**: Design documents from `/specs/016-impact/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Before the edit (P1)

- [x] T001 [US1] Test requirements and files in tests/impact.rs (`req:impact/fr-001#1`, `req:impact/fr-002#1`, `req:impact/fr-004#1`, `req:impact/fr-005#1`, `req:impact/fr-006#1`)
- [x] T002 [US1] Follow the consumers in src/impact/mod.rs (`req:impact/fr-001#1`, `req:impact/fr-002#1`, `req:impact/fr-004#1`, `req:impact/fr-005#1`)
- [x] T003 [US1] Show them in src/impact/report.rs (`req:impact/fr-006#1`)

## Phase 2: User Story 2 - In the review (P1)

- [x] T004 [US2] Test the comparison in tests/impact.rs (`req:impact/fr-003#1`)
- [x] T005 [US2] Join both sides in src/trace/graph.rs (`req:impact/fr-003#1`)
- [x] T006 [US2] Use the links in src/review/, src/test_plan/ and src/context/ (`req:review/fr-008#1`, `req:test-plan/fr-002#3`, `req:context/fr-008#1`)

## Phase 3: Polish

- [x] T007 Let the agent ask before a change in assets/skills/specknit-implement/SKILL.md (`req:impact/fr-007#1`)
- [x] T008 Describe the command in README.md, SECURITY.md and CONTRIBUTING.md

## Dependencies & Execution Order

Phases run in order.
