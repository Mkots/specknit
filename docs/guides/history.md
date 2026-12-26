# History of requirements

A requirement that only gets a new text keeps its ID and gets a new [revision](revisions.md). One that is split, merged, moved to another
feature, replaced or withdrawn loses its ID. `changes.toml` next to the `spec.md` of the feature records what became of it.

*Since 0.4.0.*

```toml
# specs/001-auth/changes.toml
[[changes]]
type = "split"
from = ["req:auth/fr-001#3"]
to = ["req:auth/fr-008#1", "req:auth/fr-009#1"]
reason = "Length and expiry are tested apart"
decided_by = "Ada"
```

`from` and `to` have whole IDs, with the revisions at the time of the change.

| `type` | From | To | |
|---|---|---|---|
| `split` | one | several | |
| `merged` | several | one | |
| `moved` | one | one | The same requirement with another ID, for example in another feature |
| `replaced` | one or several | one or several | Something else took over |
| `withdrawn` | one or several | none | Needs `reason` and `decided_by` |
| `deprecated` | one or several | any number | It stays in force. `to` says what to use instead |

- **One part can keep the old ID** if its revision is raised: `to = ["req:auth/fr-001#4", "req:auth/fr-008#1"]`. The same is true for a merge into a
  requirement that exists.
- **A deprecated requirement** stays in the specification and needs its code and tests, until another record ends it.
- **The records can be in any feature.** If you delete a feature, move its records to another one.
- **You need no record** for a requirement that never got into the main branch. If a branch is squashed, `main` has never seen it, and
  `specknit lint` says so.

## Nothing is inherited

A record says where to look, and proves nothing. The new requirement needs its own tags, test results and reviews, also if its text is the same.
`trace`, `verify` and `matrix` do not read the file, and `gate` only looks for the records of requirements that are gone. specknit does not change tags:
look at the old code and tests, and tag what fits.

## The gate demands a record

*Since 0.5.0.*

If a requirement is deleted together with its tags, nothing is left that could fail. So `specknit gate` compares the requirements with its base, and
one that is gone needs a record of any type but `deprecated`:

```sh
specknit --profile ci gate --base origin/main
```

```text
FAIL  policy basic not satisfied
affected  0 of 1 requirements evaluated

Removed requirements
  req:auth/fr-001#3  has no record

req:auth/fr-001#3  removed
  ✘ removed.unrecorded  it was removed, and no record says what became of it  specs/001-auth/spec.md
```

With a record, the gate passes and shows it with its reason. If nothing else is affected, the report begins with `ONLY REMOVED`.

- **In CI it is a defect, and on your computer a warning.** That is the profile, `ci` or `local`. The rule `require_removal_record` of the
  [policy](../verification/policies.md) can be `"warning"` or `false`.
- **A new ID is a removal**, with the record `moved`. A new revision or another file is none.
- **The record has to fit:** it has the revision that the base has, or a later one, and the new requirements exist or have records themselves.
- **The gate needs a base**, `--base` or [`--revision-base`](revisions.md). Without one it says that nobody looked.
- **To have each removal signed**, protect `specs/**` with [approvals](../security/approvals.md). That includes `changes.toml`.

| Code | Meaning |
|---|---|
| `removed.unrecorded` | No record ends the requirement |
| `removed.no_successor` | The record leads to a requirement that does not exist |
| `removed.no_base` | The project chose the rule, and in CI there is nothing to compare with |
| `removed.unusable` | A `changes.toml` or the base cannot be read |

## Where it is shown

`specknit review --base origin/main` shows a recorded change as one entry, with the old and the new requirements:

```text
req:auth/fr-001#3 was split into req:auth/fr-008#1, req:auth/fr-009#1
    recorded in specs/001-auth/changes.toml:3
    because: Length and expiry are tested apart (Ada)
```

`specknit query` shows the records that lead to a requirement and on from it, and also answers for an ID that is gone:

```sh
specknit query auth/fr-001
```

```text
req:auth/fr-001 does not exist any more.

History, as it was recorded
  • req:auth/fr-001#3 was split into req:auth/fr-008#1, req:auth/fr-009#1  specs/001-auth/changes.toml:3
      because: Length and expiry are tested apart (Ada)
```

## What `specknit lint` finds

| Rule | What it finds |
|---|---|
| `broken-change` | A file or an entry that breaks the rules above, an ID that never existed, a circle, or two records that end the same requirement |
| `reused-id` | An ID that was ended and is defined. An ID is not used again |
| `unknown-history` | A warning: nobody can tell whether an old ID existed, because the checkout is shallow or there is no Git. In CI, `actions/checkout` needs `fetch-depth: 0` |

For the step from one application to its successor there is a private table with the same rules, see [Baseline](rewrite.md#baseline).
