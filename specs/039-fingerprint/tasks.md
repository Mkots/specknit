# Tasks: Results tied to the content that was tested

**Input**: Design documents from `/specs/039-fingerprint/`

**Prerequisites**: plan.md, spec.md

**Tests**: Every requirement whose `Needs:` line lists `test` has a test task.

## Phase 1: Foundation

- [x] T001 Read the working tree and the IDs of files in src/git.rs (`req:fingerprint/fr-001#1`)
- [x] T002 Extend the format in schemas/ with examples, and read it in src/runners/tested.rs (`req:fingerprint/fr-001#1`)

## Phase 2: User Story 1 - No pass for code that nobody tested (P1)

- [x] T003 [US1] Record it in packages/reporter-core/src/environment.ts, with tests in packages/reporter-core/test/file.test.ts (`req:fingerprint/fr-003#1`)
- [x] T004 [US1] Record it for nextest in src/verify/fingerprint.rs, and test it in tests/fingerprint.rs (`req:fingerprint/fr-001#1`, `req:fingerprint/fr-004#1`)
- [x] T005 [US1] Compare the content in src/verify/freshness.rs, and test it in tests/fingerprint.rs (`req:fingerprint/fr-002#1`, `req:verify/fr-006#2`, `req:verify/fr-009#2`, `req:runners/fr-008#2`, `req:reporters/fr-013#2`)
- [x] T006 [US1] Warn without a fingerprint in src/verify/report.rs and src/gate/report.rs, and test it in tests/fingerprint.rs (`req:fingerprint/fr-005#1`, `req:fingerprint/fr-007#1`)

## Phase 3: User Story 2 - Demand a proof in CI (P1)

- [x] T007 [US2] Read the setting in src/config/ and refuse what does not prove enough in src/verify/freshness.rs, and test it in tests/fingerprint.rs (`req:fingerprint/fr-006#1`)

## Phase 4: Polish

- [x] T008 Switch it on in specknit.toml and .config/nextest.toml
- [x] T009 Measure the cost with benches/gate.rs, and describe the feature in README.md and schemas/README.md
