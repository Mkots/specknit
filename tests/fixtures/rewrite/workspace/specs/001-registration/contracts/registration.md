# Registration

A request has an e-mail address and a password.

## Errors

The answer has the status 422 and the names of the fields, for example:

```json
{ "errors": { "email": "required" } }
```

See FR-004 in [the specification](../spec.md#fr-004-required-fields).
