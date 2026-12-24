# Inventory

**Private**: this file stays in the analysis workspace. `specknit export` never takes it along.

**Scope**: [WHAT WAS LOOKED AT, AND WHERE THE ENTRIES COME FROM]

What the application offers, whether or not a requirement describes it. An entry that nobody wrote down is not missed by any
command, so this list says what was looked at and not that everything was found.

| Entry | Kind | State | Requirements | Reason |
|-------|------|-------|--------------|--------|

- **Entry**: a route, a flow or a variant of the configuration, such as `GET /register` or `sign-up closed`.
- **Kind**: `route`, `flow` or `variant`.
- **State**: `covered`, `excluded`, `unresolved` or `unexamined`.
- **Requirements**: IDs without a revision, separated by commas. A covered entry needs one.
- **Reason**: why it is excluded, or what is unresolved.
