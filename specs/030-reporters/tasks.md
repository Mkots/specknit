# Tasks: Reporters

**Input**: Design documents from `/specs/030-reporters/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundational - the format

- [x] T001 Describe the format in schemas/test-report.v1.schema.json and schemas/README.md, with examples in schemas/examples/ (`req:reporters/fr-001#1`)
- [x] T002 Set up the workspace in pnpm-workspace.yaml, package.json, mise.toml, .gitignore and .specknitignore
- [x] T003 Read and check a report in src/runners/specknit.rs, and test it in tests/reporters.rs with all examples (`req:reporters/fr-002#1`, `req:reporters/fr-003#1`)

## Phase 2: User Story 1 - Verify what a runner really executed (P1)

- [x] T004 [US1] Find declarations with their positions in src/runners/js_tests/ (`req:runners/fr-005#2`, `req:runners/fr-006#2`)
- [x] T005 [US1] Join cases with declarations and suites in src/runners/mod.rs and src/verify/matching.rs, and test it in tests/reporters.rs (`req:reporters/fr-004#1`, `req:reporters/fr-005#1`, `req:reporters/fr-006#1`)
- [x] T006 [US1] Show expected failures and errors outside of tests in src/verify/report.rs, and test it in tests/reporters.rs (`req:reporters/fr-008#1`, `req:reporters/fr-009#1`)
- [x] T007 [US1] Write paths, Git state and files in packages/reporter-core/src/, with tests next to them (`req:reporters/fr-001#1`, `req:reporters/fr-017#2`)
- [x] T008 [P] [US1] Write and test the reporter for Vitest in packages/vitest/ (`req:reporters/fr-015#1`)
- [x] T009 [P] [US1] Write and test the reporter for Playwright in packages/playwright/ (`req:reporters/fr-016#1`)
- [x] T010 [US1] Generate the reports in tests/fixtures/runners/ with the packed reporters and use them in tests/runners.rs

## Phase 3: User Story 2 - Trust a green result (P1)

- [x] T011 [US2] Refuse incoherent sets in src/verify/reports.rs, and test them in tests/reporters.rs (`req:reporters/fr-010#2`, `req:reporters/fr-011#1`)
- [x] T012 [US2] Count partial runs as defects in src/verify/report.rs, and test it in tests/reporters.rs (`req:reporters/fr-007#1`)
- [x] T013 [US2] Compare the commit in src/verify/freshness.rs, and test it in tests/reporters.rs (`req:reporters/fr-013#2`)
- [x] T014 [US2] Find reports without settings in src/cli/overrides.rs, and test it in tests/reporters.rs (`req:reporters/fr-012#1`)

## Phase 4: User Story 3 - Migrate (P2)

- [x] T015 [US3] Remove src/runners/vitest.rs and src/runners/playwright.rs, explain it in src/runners/mod.rs, and test it in tests/reporters.rs (`req:reporters/fr-014#1`)
- [x] T016 [US3] Write docs/migrations/0.2.md and update README.md, CONTRIBUTING.md and examples/turborepo/

## Phase 5: Polish

- [x] T017 Build, check and publish the packages in npm/verify-reporters.mjs, npm/bootstrap.sh, scripts/tasks/ and .github/workflows/ (`req:reporters/fr-018#1`)
- [x] T018 Record the technologies in .specify/memory/stack.md
- [x] T019 Raise the version to 0.2.0 in Cargo.toml and the packages, and run the tests, `specknit lint`, `specknit trace` and `specknit verify`

## Phase 6: One commit (issue 99)

- [x] T020 [US2] Refuse shards of different commits in src/verify/reports.rs, and test it in tests/reporters.rs (`req:reporters/fr-010#2`)
- [x] T021 [US2] Refuse different commits of one run in src/verify/reports.rs, and test it in tests/reporters.rs (`req:reporters/fr-019#1`)

## Phase 7: The matrix (issue 114)

- [x] T022 [US2] Demand each project in src/verify/projects.rs and src/verify/matching.rs, and test it in tests/projects.rs (`req:reporters/fr-020#1`)
- [x] T023 [US2] Leave projects out with a reason in src/verify/projects.rs, and test it in tests/projects.rs (`req:reporters/fr-021#1`)
- [x] T024 [US2] Check the matrix in src/config/mod.rs, and test it in tests/projects.rs (`req:reporters/fr-022#1`)
- [x] T025 [US2] Inherit the projects in src/scenarios/mod.rs, and test it in tests/projects.rs (`req:scenarios/fr-005#3`)

## Phase 8: Links out of the project (issue 187)

- [x] T026 [US1] Refuse a link out of the project in packages/reporter-core/src/file.ts, with tests next to it (`req:reporters/fr-017#2`)

## Dependencies & Execution Order

Phases run in order. T008 and T009 can run in parallel.
