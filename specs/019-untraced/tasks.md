# Tasks: Files without a requirement

**Input**: Design documents from `/specs/019-untraced/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Find what nobody asked for (P1)

- [x] T001 [US1] Test the list, the filter and what was left out in tests/untraced.rs (`req:untraced/fr-001#1`, `req:untraced/fr-002#1`, `req:untraced/fr-003#1`)
- [x] T002 [US1] Share the linked tags in src/trace/requirements.rs with src/query/mod.rs (`req:untraced/fr-001#1`)
- [x] T003 [US1] Find the gaps in src/untraced/mod.rs (`req:untraced/fr-001#1`)
- [x] T004 [US1] Read `.specknitignore` in src/untraced/exclude.rs (`req:untraced/fr-002#1`)
- [x] T005 [US1] Name what was left out in src/untraced/walk.rs (`req:untraced/fr-003#1`)

## Phase 2: User Story 2 - No new gaps in CI (P2)

- [x] T006 [US2] Test the base, the exit codes and the reports in tests/untraced.rs (`req:untraced/fr-004#1`, `req:untraced/fr-005#1`, `req:untraced/fr-006#1`)
- [x] T007 [US2] Compare with the merge base in src/untraced/mod.rs (`req:untraced/fr-004#1`)
- [x] T008 [US2] Read `untraced.strict` in src/config/ (`req:untraced/fr-005#1`)
- [x] T009 [US2] Show the result in src/untraced/report.rs and assets/reports/untraced.html (`req:untraced/fr-006#1`)

## Phase 3: Polish

- [x] T010 Look at the files in assets/skills/specknit-converge/SKILL.md (`req:untraced/fr-007#1`)
- [x] T011 Add `.specknitignore` and the check to .github/workflows/ci.yml for this repository
- [x] T012 Describe the command in README.md, SECURITY.md and CONTRIBUTING.md

## Dependencies & Execution Order

Phases run in order.
