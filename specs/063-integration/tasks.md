# Tasks: Integration with an attested verdict

**Input**: Design documents from `/specs/063-integration/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundational

- [x] T001 Add verifiers and levels to `[coordination]` in src/config/file.rs and src/config/mod.rs (`req:integration/fr-001#1`, `req:integration/fr-002#1`)
- [x] T002 Show weaker ones in src/policy_diff/settings.rs (`req:integration/fr-003#1`)
- [x] T003 Test both in tests/integration.rs (`req:integration/fr-001#1`, `req:integration/fr-002#1`, `req:integration/fr-003#1`)

## Dependencies & Execution Order

Tasks run in order.
