# Matrix

`specknit matrix` has one row for each requirement, with its design, code, tests and the results of the last test run:

```text
Requirement               Design  Code    Tests   Results      Executed      Reviewed  Gaps
req:auth/fr-001#3         -       linked  linked  passed       not measured  no
req:permissions/fr-003#1  -       linked  linked  failed       not measured  no        failed test
req:billing/fr-007#1      -       linked  linked  unavailable  not measured  no        unavailable result
req:billing/fr-008#1      -       linked  linked  passed       not measured  no        broken dependency
```

Missing, outdated, failed and unavailable are told apart, and each gap is named: a test that passed does not hide code that
was written for an older revision. Executed and Reviewed are two of the [kinds of evidence](gate.md#what-a-pass-proves), as the gate has them. If [approvals](../security/approvals.md) are enabled, they have a column of their own and are no gap.
`--html-report FILE` writes the table as one file without external assets. The exit code is `0`; `gate` gives the verdict.
