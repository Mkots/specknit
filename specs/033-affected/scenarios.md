# Scenarios: Check only what a change affects

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature affected` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Run the gate with a base: the report names the commits, the scope and how much was not evaluated | change | yes | FR-001 | | test:affected/fr-001 | | no |
| Change a file of a package: the requirements with code or tests in it are evaluated | change | yes | FR-002 | | test:affected/fr-002 | | no |
| Change a requirement that another feature relies on: both are evaluated | change | yes | FR-003 | | test:affected/fr-003 | | no |
| Evaluate everything and only what is affected: each selected requirement has the same findings | success | yes | FR-004 | | test:affected/fr-004 | | no |
| Change a file outside of all packages: the whole project is evaluated, and the report says why | failure | yes | FR-005 | | test:affected/fr-005 | | no |
| Change only a document: the report begins with `NO IMPACT` and does not look like a pass of the project | empty | yes | FR-006 | | test:affected/fr-006 | | no |
| Plan the tests of a change and run the gate on it: every test that the gate needs is in the plan | success | yes | FR-007 | | test:affected/fr-007 | | no |
| Miss the report of a package that is not affected: the gate does not need it | success | yes | FR-008 | | test:affected/fr-008 | | no |
| Delete a file that a test relied on: the requirement of the test is evaluated | change | yes | FR-009 | | test:affected/fr-009 | | no |
| Change a file that has to be evaluated and lead to no requirement: the gate fails and names the file | failure | yes | FR-010 | | test:affected/fr-010 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
