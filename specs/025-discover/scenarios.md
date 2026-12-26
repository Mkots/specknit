# Scenarios: Find the specification for a change

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature discover` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Set up a project: the skill for finding the specification of a change is there, and needs no active feature | success | yes | FR-001 | | test:discover/fr-001 | | no |
| Ask about the files of a directory or a branch: files without a tag, without a requirement and linked ones are told apart | success | yes | FR-002 | | test:discover/fr-002 | | no |
| Read the skill for finding specifications: it recommends one of seven outcomes with its evidence | success | yes | FR-003 | | test:discover/fr-003 | | no |
| Read the skill for finding specifications: it writes nothing, and the convergence refers to it | authorization | yes | FR-004 | | test:discover/fr-004 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
