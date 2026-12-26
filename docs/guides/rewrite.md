# From an existing application to a new one

An application is going to be built again, by people who start from an empty repository and know nothing about the old one.
This takes two workspaces that never meet:

| | Analysis workspace | Target workspace |
|---|---|---|
| Has | requirements with their evidence, the baseline, decisions, test results of both systems | the exported documents, later the code |
| Can read | the application that is studied | nothing of the analysis |
| Who | the owner, the analysis session, QA | the implementers and their sessions |

Create the analysis workspace as a repository of its own. Start its Claude Code session with access to the application, and the
sessions of the implementers on another account, machine or container without it: no shared directory, no common
repository, no connector and no memory that knows both. A project on claude.ai shares its memory and files between sessions, so do
not use one for both. specknit checks documents. It cannot enforce who has access to what, and does not certify that a
rewrite respects the rights or rules of others.

1. **Extract.** `/specknit-extract ../shop` reads the application, without changing, installing or running anything, and writes
   requirements by what users can do. The private ledger `.specify/extraction/evidence.md` says where each one comes from:
   observed, documented, inferred or unknown. `inventory.md` next to it lists routes, flows and variants, and what became of them.
   You approve each requirement. `specknit extract` shows what is open. It cannot know what nobody wrote down.
2. **Freeze.** `specknit baseline create original`, see [Baseline](#baseline).
3. **Edit the target** in the same `specs/`. Raise the revision of a requirement whose meaning changes, and give additions new
   numbers. The technology of the target goes into the constitution and into accepted [decisions](stack-and-decisions.md), and
   changes no requirement.
4. **Hand over.** `specknit export --spec-only --out ../handoff`, see [Export](#export).
5. **Implement**, as a separate step in the target workspace: copy the documents there, run `specknit init`, and go on with
   `/specknit-plan`.
6. **Compare** both systems when the new one runs, see [Parity](#parity).

## Baseline

`specknit baseline create original` stores the documents of all features in `.specify/baselines/original.json`. It refuses if the
ledger has requirements without an approval, and never replaces a baseline. The file is all that is needed later, so a rebase or
a deleted branch does no harm. Commit it.

```text
$ specknit baseline diff original
specs/ compared with the baseline original

preserved
  req:registration/fr-001#1  FR-001: Hidden fields

modified
  req:registration/fr-002#1 → req:registration/fr-002#2  FR-002: Password length

added
  req:registration/fr-005#1  FR-005: Referral code

intentionally removed
  req:registration/fr-003#1  FR-003: Fax number
      reason: Nobody sends a fax (Ada)

unexplained
  ✘ req:registration/fr-004#1  FR-004: Required fields is missing without a decision
```

Removals, renames and splits go into the table in `.specify/baselines/original.md`. A removal needs a reason and a name. A scenario that
a preserved requirement had and lost counts as a loss, too. A text that changed at the same revision is marked. The exit code is `1` while
something is unexplained. Requirements and `scenarios.md` are compared, other prose is not.

## Export

```toml
[export]
aliases = ["Acme Shop", "acme.example", "acme-storefront"]
```

```sh
specknit export --spec-only --preview            # every document as it would be handed over, and all findings
specknit export --spec-only --out ../handoff     # the same, then a question to you, then the directory
specknit export check ../handoff                 # without the analysis: are the documents ready?
```

- **What goes along**: `spec.md`, `scenarios.md`, `edges.md` and Markdown contracts of each feature, the constitution, and accepted
  decisions. Plans, tasks, reviews, `stack.md` and other decisions stay, and the output names them. Any other file and every symbolic
  link blocks the export.
- **What is removed**: who asked for a feature and when, clarifications, reviews, who decided what, and cases that do not apply.
  Features, requirements and decisions are numbered anew and every revision becomes `#1`, because a gap or a `#2` would tell that
  something was there before. References and links follow. One that leads outside blocks the export.
- **What is searched for**: the aliases, and the paths and identifiers in backticks in the ledger, in names of files, text,
  comments and links, in any spelling. Phrases such as "the old site" block as well. Words that can be harmless are listed for you.
- **What must be decided**: the baseline has no unexplained loss, and there is no open question, scenario or edge case.
- **What only you can see**: a copied text of the interface, or a description that gives the source away. The export shows everything
  on the terminal and asks. An agent cannot answer, and there is no option to skip it.

The directory has to be new or empty and outside of the repository, and gets all documents or none. Nothing is started
afterwards. `export check` calls the documents ready or not, and does not evaluate an implementation: `trace` and `gate` do that as
always, and fail until there is one.

## Parity

One Playwright suite in the analysis workspace, or in one for QA, runs against both systems as two projects with a different `baseURL`:

```toml
[parity]
baseline = ["original"]
target = ["rewrite"]
```

`specknit parity original` reads the results of [`verify.reports`](../verification/test-results.md#several-reports) and runs no tests.

| Requirement | Has to pass on the first system | Has to pass on the second system |
|---|---|---|
| preserved | the tests of the requirement | the same tests |
| modified | the tests with the revision of the baseline, such as `test:registration/fr-002#1` | those with the current one |
| added | | its tests |
| removed | | the test in the column Absence of the decisions, unless it says `not observable` |

It tells unexpected differences, intended changes, missing decisions and missing evidence apart. Every project that is named needs a
result: a test that is missing, skipped or outdated makes the requirement `unverified`, and the exit code is not `0`. Nothing of this is in
the export, and the gate of the target does not need it. The tests for the old revision look `unwanted` to `specknit trace` in this
workspace, because the target does not want them.
