# Edge cases: One gate for all checks

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-28

What was decided about edge cases, and what is still open. `/specknit-edges` proposes the cases, and `specknit edges` shows
where each one stands. The tests of an accepted case are in `scenarios.md`, on a line with the same name and requirement.

| Case | Requirement | Decision | Expected | Source | Reason | Decided by | Checked against |
|------|-------------|----------|----------|--------|--------|------------|-----------------|
| Damage the scenarios of one feature while a test of another one fails | FR-002 | accepted | The verdict is `error`, and the failed test is still named at its requirement | spec.md FR-002 | | | 1-90e0e6d5 |
| Remove the approvals from a branch while the trusted base demands them | FR-003 | accepted | The missing approval is a defect with `--trusted-base` | spec.md FR-003 | | | 1-b7759d09 |
| Leave the tag of a test in front of something that is no test | FR-004 | accepted | The requirement has a defect, and the other tests still count | spec.md FR-004 | | | 1-d72c7f20 |
| Pass a test on the desktop, and fail or skip it on the phone | FR-004 | accepted | The requirement has a defect that names the phone | spec.md FR-004 | | | 1-d72c7f20 |
| Demand 50 and then 51 percent of execution evidence from a project that has 50 | FR-004 | accepted | 50 passes, and 51 is a defect | spec.md FR-004 | | | 1-d72c7f20 |
| Name FR-009 in a scenario and in an edge case, and have no such requirement | FR-005 | accepted | Each line is a defect of the project that names FR-009 | spec.md FR-005 | | | 1-29106e40 |
| Remove a reviewed test and leave its tag | FR-006 | accepted | The review is no longer current, which is a defect | spec.md FR-006 | | | 1-d5a4fc82 |
| Delete scenarios.md and keep reviews.json | FR-006 | accepted | Each recorded review is a defect that names reviews.json | spec.md FR-006 | | | 1-d5a4fc82 |
| Name a directory as the file of the HTML report | FR-009 | accepted | A clean result becomes exit code `2`, defects keep `1`, and the other destinations are written | ../003-reports/spec.md FR-006 | | | 1-90000bc5 |
| Damage specknit.toml when there is an HTML report of an earlier run | FR-009 | accepted | Each destination has the error, and nothing of the earlier report is left | ../003-reports/spec.md FR-005 | | | 1-90000bc5 |
| Change the test data and run the tests again, but renew no review | FR-010 | accepted | The new result counts, and the review is outdated | spec.md FR-010 | | | 1-81deafc6 |

- **Case**: the input or the sequence of events, such as `Withdraw $9.99 with sufficient funds`. Do not rename it, because
  `scenarios.md` and `tasks.md` refer to it by this name.
- **Requirement**: one number such as `FR-001`.
- **Decision**: `accepted` if the expected result is defined, `open` until somebody decides, `dismissed` if the case is
  left out on purpose, `not applicable` if it cannot happen.
- **Expected**: the result that can be observed, or the question while the case is open.
- **Source**: the document that defines the result, such as `spec.md#clarifications` or `contracts/api.md`. An accepted
  case needs it.
- **Reason**: why a case is dismissed or not applicable. Both need it.
- **Decided by**: the person, with a date if you like. A dismissed case needs it.
- **Checked against**: the fingerprint of the requirement that `specknit edges` shows. If the requirement changes
  afterwards, the case needs another look.
