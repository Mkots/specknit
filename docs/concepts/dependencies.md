# Dependencies between features

A requirement can rely on one of another feature. That is an ordinary flashtrace reference in its `Needs:` line, next to
the code and test that it needs itself. Here the feature `permissions` relies on `auth`:

```markdown
#### FR-003: Roles

`req:permissions/fr-003#1`

System MUST derive the roles from the session.

Needs: impl, test, req:auth/fr-001#*
```

- **Any revision**, `req:auth/fr-001#*`: the usual choice. The requirement relies on what the other one is about.
- **Revision 2 only**, `req:auth/fr-001#2`: the requirement relies on the exact text, and a person has to look at each
  change of it.
- **No suffix**, `req:auth/fr-001`: takes over the revision of the requirement that has the reference. Do not use it
  across features, because the two revisions have nothing to do with each other.

Everything else that flashtrace accepts, such as `#1.x`, works too. When `auth/fr-001` goes from revision 2 to 3, the
first reference still matches, and the second one is a defect in `specknit trace`. Compare the requirement with the new
text, and change the number when it still holds. Changing the number only to get a clean trace defeats the purpose. Such a
number is no approval, for that see [Approvals](../security/approvals.md).

Nothing is declared in the other feature. `specknit query` shows both directions:

```sh
specknit query billing/fr-008
```

```text
req:billing/fr-008#1 "FR-008: Receipts"  specs/003-billing/spec.md:13  [defective]
    System MUST sign receipts with the session.
  Implementation
    • impl:billing/fr-008#1  src/billing.rs:2
  Tests
    • test:billing/fr-008#1  tests/billing.rs:2
  Relies on
    • req:billing/fr-008#1 needs req:auth/fr-001#2  specs/003-billing/spec.md:17  revision mismatch, requested #2, available #3
```

- `--upstream` walks on to everything that the requirement relies on, `--downstream` to everything that relies on it.
  `--depth 1` stops at the direct ones and says if there is more. Each requirement appears once, also in a cycle.
- `specknit query --file src/session.rs` finds the requirements of all features that a file has code or tests for.
- A reference that matches says nothing about the other requirement's own code and tests. The output tells if they are
  incomplete.
- If the plan forwards a requirement to a design item, only the needs of the design item count. Repeat the reference
  there. The output shows the way through the design.
- A misspelled name is an error with suggestions, never a guess.

With `--mermaid`, the walk is printed as a diagram, for a pull request or an issue. GitHub draws it inside of a fence with
the language `mermaid`:

```sh
specknit query auth/fr-001 --downstream --mermaid
```

```mermaid
flowchart LR
    n0["req:auth/fr-001#35;3<br>FR-001: Session"]
    n1["req:billing/fr-008#35;1<br>FR-008: Receipts"]
    n2["req:permissions/fr-003#35;1<br>FR-003: Roles"]
    n3["req:billing/fr-007#35;1<br>FR-007: Invoices"]
    n3 -->|"needs req:permissions/fr-003#35;#42;"| n2
    n1 -.->|"needs req:auth/fr-001#35;2<br>revision mismatch"| n0
    n2 -->|"needs req:auth/fr-001#35;#42;"| n0
```
