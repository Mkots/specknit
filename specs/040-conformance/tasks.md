# Tasks: Reporters for other test runners

**Input**: Design documents from `/specs/040-conformance/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: User Story 1 - Check what a reporter writes (P1)

- [x] T001 [US1] Validate reports in src/reporter/mod.rs, and test it in tests/reporter.rs (`req:conformance/fr-001#1`, `req:conformance/fr-002#1`)
- [x] T002 [US1] Write the cases in src/reporter/cases.rs with examples in schemas/conformance/, and test them in tests/reporter.rs (`req:conformance/fr-003#1`, `req:conformance/fr-005#1`)
- [x] T003 [US1] Leave cases out in src/reporter/mod.rs, and test it in tests/reporter.rs (`req:conformance/fr-004#1`)
- [x] T004 [US1] Report the cases with real runners in packages/vitest/test/conformance.test.ts and packages/playwright/test/conformance.test.ts, and check them in scripts/tasks/dogfood.sh (`req:conformance/fr-006#1`)

## Phase 2: User Story 2 - Build on what exists (P2)

- [x] T005 [US2] Build, pack, check and publish packages/reporter-core in npm/verify-reporters.mjs, scripts/tasks/reporters-pack.sh and .github/workflows/release.yml (`req:conformance/fr-007#1`)
- [x] T006 [US2] Write packages/reporter-core/examples/node-test.mjs and docs/guides/writing-a-reporter.md, and test the example in packages/reporter-core/test/conformance.test.ts (`req:conformance/fr-008#1`)
