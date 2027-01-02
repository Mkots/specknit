# Feature Specification: Migrations

## Requirements

### FR-001: Create indexes without blocking writes

`req:migrations/fr-001#1`

A migration MUST create an index concurrently, so that the application can write to the table meanwhile.

Needs: test
