# Feature Specification: Registration

**Feature Branch**: `001-registration`

**Created**: 2026-12-24

**Status**: Draft

**Input**: User description: "The sign-up of Larkspur,
as it is today"

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Create an account (Priority: P1)

A visitor creates an account with an e-mail address and a password.

**Acceptance Scenarios**:

1. **Given** valid input, **When** the visitor submits the form, **Then** the account exists.

## Clarifications

### Session 2026-12-24

- Q: Is the fax number needed? → A: Larkspur never used it.

## Requirements *(mandatory)*

### Functional Requirements

#### FR-001: Hidden fields

`req:registration/fr-001#1`

The form MUST NOT show fields that are disabled.

Needs: impl, test

#### FR-002: Password length

`req:registration/fr-002#1`

Passwords must contain at least 8 characters.

Needs: impl, test

#### FR-003: Fax number

`req:registration/fr-003#1`

The form MUST accept an optional fax number.

Needs: impl, test

#### FR-004: Required fields

`req:registration/fr-004#1`

The form MUST name each required field that is empty, as [the contract](contracts/registration.md#errors) says.

Needs: impl, test, test:registration/fr-004-keeps-input
