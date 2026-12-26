# Scenarios: Dependencies between requirements

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-26

What a user can observe, and which tests show it. `specknit scenarios --feature dependencies` puts the results next to it. The policy of
this repository demands at least one scenario for each requirement.

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| Rely on a requirement of another feature: its code and tests are not mixed with one's own | success | yes | FR-001 | | test:dependencies/fr-001 | | no |
| Write references between features: specknit shows those that flashtrace reads, and the trace is the same | success | yes | FR-002 | | test:dependencies/fr-002 | | no |
| Raise the revision of a requirement: a reference with a fixed revision breaks, and one with a wildcard does not | change | yes | FR-003 | | test:dependencies/fr-003 | | no |
| Forward a requirement to a design item: the dependencies are those of the design item | success | yes | FR-004 | | test:dependencies/fr-004 | | no |
| Look at a reference from either end: both show it in the direction in which it is written | success | yes | FR-005 | | test:dependencies/fr-005 | | no |
| Read the skills for specifying and planning: they explain when to fix a revision in a reference | success | yes | FR-006 | | test:dependencies/fr-006 | | no |

The [guide](../../docs/verification/scenarios.md) explains the columns. **Reviewed** stays `no` until a person has read the tests.
