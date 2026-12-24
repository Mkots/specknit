# Feature Specification: Authentication

People with an account sign in and stay signed in.

## Requirements

#### FR-001: Session

`req:auth/fr-001#2`

After a person has proved who they are, System MUST create a session for their existing account that ends after 30 days.

Needs: impl, test

#### FR-002: Password

`req:auth/fr-002#1`

System MUST accept the password of the account as a proof.

Needs: impl, test

## Assumptions

- Accounts exist before anyone signs in. Creating them is up to the registration.
