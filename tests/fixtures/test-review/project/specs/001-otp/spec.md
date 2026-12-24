# Feature Specification: One-time password

### FR-001: Lockout

`req:otp/fr-001#1`

After the first and after the second invalid code the visitor MUST be able to enter another one. The third invalid code
in a row MUST disable the input for 60 seconds. At 60 seconds the input MUST be available again.

Needs: impl, test
