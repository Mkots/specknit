# Scenarios: Registration

**Feature**: [spec.md](./spec.md) | **Created**: 2026-12-24

| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |
|----------|------|---------|-------------|----------|-------|----------|----------|
| A disabled field is absent | success | yes | FR-001 | | test:registration/fr-001 | before, after | yes, Ada |
| An empty field is named | validation | yes | FR-004 | contracts/registration.md | test:registration/fr-004 | | no |
| The input is kept after an error | validation | yes | FR-004 | | test:registration/fr-004-keeps-input | | no |
| How it works on a small screen | mobile | no | | | | | no |

- **Reviewed**: `yes` when a person has read the tests.
