# Edge cases: Registration

| Case | Requirement | Decision | Expected | Source | Reason | Decided by | Checked against |
|------|-------------|----------|----------|--------|--------|------------|-----------------|
| A field with spaces only | FR-004 | accepted | It counts as empty | spec.md#clarifications | | Ada | 1-00000000 |
| A password of a megabyte | FR-002 | dismissed | | | Larkspur limits requests | Ada | 1-00000000 |
