# One gate

`specknit gate` answers the question before a merge or a release: do the requirements still hold? It brings together what
`trace`, `verify`, `scenarios`, `edges` and the recorded reviews say, and names everything that is wrong, not only the first
thing. It runs no tests, records nothing and changes no file.

```text
FAIL  policy basic not satisfied
full  2 of 2 requirements evaluated
Changed texts were not looked for, because there is no --revision-base
Removed requirements were not looked for, because there is no --revision-base

req:checkout/fr-002#1  trace=pass  tests=failed  scenarios=open  edges=covered  review=stale
  ✘ tests.failed  test:checkout/fr-002#1 failed  test/pay.test.ts:4
  ✘ scenarios.open  "The card is declined" is open  specs/001-checkout/scenarios.md:5
      test:checkout/fr-002: failed
  ✘ review.stale  the review of "The card is declined" is about something else than now  specs/001-checkout/scenarios.md:5
      Look at the changes, and renew the review if the tests still check the outcome.
      `expectDeclined` in test/expect.ts changed  test/expect.ts:1
        test/pay.test.ts → test/expect.ts
```

| Verdict | Exit code | Meaning |
|---|---|---|
| `PASS` | `0` | All required checks passed |
| `FAIL` | `1` | There is a known defect |
| `ERROR` | `2` | Something could not be evaluated, for example because a report is missing. Known defects are still listed |

- **What counts.** Broken links and missing approvals in the whole project. For each requirement its tests, the outcomes that
  apply in `scenarios.md`, the cases in `edges.md`, and reviews that are no longer current. A missing review is a defect only with
  [`scenarios.require_current_review`](scenarios.md#reviews-of-scenarios).
- **How much is demanded.** `policy = "standard"` or `"strict"` asks for tests, scenarios and more for each requirement, see
  [Policies](policies.md).
- **What is gone.** With a base, a requirement that was removed needs a [record of what became of it](../guides/history.md#the-gate-demands-a-record), or
  the gate fails with the profile `ci`. *Since 0.5.0.*
- **What is optional.** With the default policy, a feature without `scenarios.md` or `edges.md` passes, and the check is shown as `not_configured`.
  To demand the documents, set `gate.require_scenarios` or `gate.require_edges`, for both profiles or for one. If a feature has recorded reviews,
  the review of a requirement without a scenario that applies is `not_applicable`. *Since 0.9.0.*
- **Covered is not passed.** An edge case can be covered while its test fails. Both are shown.
- **Results have to be newer** than everything that the test [relies on](scenarios.md#what-a-test-relies-on), test data included.
- `lint` and `untraced` are about documents and files and stay commands of their own.

`--json` has every evaluated requirement with the state of each check, and a stable `code` for each finding. `--html-report` and
`--github-actions` work as for `verify`, see [Reports](../integrations/reports.md).

## What a pass proves

*Since 0.4.0.*

A pass means that the [policy](policies.md) is satisfied, and nothing else. A test with the right tag and the assertion `expect(true).toBe(true)`
passes, too. So the report shows what is known about the requirements, one kind of evidence at a time:

| Kind | Proven | Not proven |
|---|---|---|
| `traced` | The requirement is linked to all that it needs | That the code does what the requirement says |
| `tests passed` | The linked tests passed, and nothing that they rely on is newer | That they check the requirement |
| `execution confirmed` | One of the tests ran the linked code, see [Execution evidence](rust.md#execution-evidence) | That it looked at the result |
| `reviewed` | A person confirmed that the tests check each scenario, and nothing changed since, see [Reviews of scenarios](scenarios.md#reviews-of-scenarios) | That the person was right |

```text
Evidence
  traced               2
  tests passed         1, 1 not
  execution confirmed  not measured
  reviewed             0, 2 not
```

These are no levels: a review is possible without knowing what the test ran. Evidence that nobody measured is called that, and is no zero. The
policy decides what is demanded, and does not change these numbers. `--json` has them in `summary.evidence` and for each requirement, and so has the HTML
report (for each requirement *since 0.9.0*). The run summary shows the numbers, and [`specknit matrix`](matrix.md) has the kinds for each requirement.

## Tests that changed with the code

*Since 0.9.0.*

With `--base` or `--revision-base`, the report names requirements whose code and test both changed while the requirement stayed the same. This changes no verdict, unless
a rule of the policy asks for a review, see [Joint changes](joint-changes.md).

## Only what a change affects

In a large workspace, a pull request should not wait for the tests of every package:

```sh
specknit tests --base origin/main   # which packages to test, and the commands. Run them
specknit gate --base origin/main    # evaluates the affected requirements
```

The working tree is compared with the merge base. A requirement is evaluated, in full, if one of these changed:

- its definition or its links, the scenarios, edge cases or reviews of its feature, or the contract of one of its scenarios
- the package with its code or tests, or a package that this one depends on
- a file that its code or tests import, directly or through others, before or after the change
- a requirement that it relies on

The output gives the reason for each one. Reports of other packages are not needed and not looked at. The links are always checked
for the whole project.

**In doubt, everything is evaluated,** and the output says why:

| Reason | What to do |
|---|---|
| A file outside of all packages changed that is no document, such as the lock file or a workflow | Nothing, it can affect everything |
| The project is no pnpm workspace, and more than documents changed | Nothing. A Rust project is one unit, because its tests start programs that the source does not name |
| The base cannot be compared | Fetch it, in CI with `fetch-depth: 0` |
| A file of `impact.global_inputs` changed | Nothing |

*Since 0.4.0.*

Markdown in a package counts like its code, because the application may show it or load it, except for names such as `README.md` and
`CHANGELOG.md`. Markdown elsewhere is a document. Say it if that is wrong:

```toml
[impact]
documentation = ["apps/web/notes/**"]     # affects nothing
runtime_inputs = ["apps/web/public/**"]   # affects its package and what depends on it
global_inputs = ["pnpm-lock.yaml"]        # affects everything
```

If several lists have a file, the lowest one here counts. The reasons in the output name the pattern.

An import that cannot be resolved selects its requirement with every change that is not only one of documents. If a change affects
nothing, such as a corrected README, the gate passes and says `no_impact`.

*Since 0.4.0.*

The gate then begins with `NO IMPACT` instead of `PASS`. In the JSON and the step outputs, `evaluation` is `no_impact` and not
`evaluated`. A change that removes requirements and affects no other one begins with `ONLY REMOVED`, and `evaluation` is `only_removed`
(*since 0.5.0*). Set `gate.require_evaluation` to refuse that for files that always need a requirement.

**A part is not the whole.** The output gives the number of requirements that were left out. *Since 0.7.0*, the run summary and the HTML report call a pass "clean in the affected
part". Still, what nobody declares is not found: a test
that needs another package without an import or a dependency in `package.json`. Run all tests and `specknit gate` without `--base`
on `main`, on a schedule and before a release. The [example](../../examples/turborepo#in-ci) has a workflow with both.

Each entry of [`verify.reports`](test-results.md#several-reports) needs its `root`. Without it, a missing report could be about any package, and
the gate asks for it.

**What it saves.** `mise run benchmark` generates a workspace with 40 packages, 200 requirements and 2,000 tests, 10 packages
of which share a test helper. These are the counts, with the times of one machine:

| Run | Requirements | Reports | Files parsed | Time |
|---|---|---|---|---|
| Everything | 200 | 40 | 42 | 1.7 s |
| One package changed | 5 | 1 | 82 | 0.7 s |
| The shared helper changed | 50 | 10 | 82 | 1.0 s |

With a base, imports are followed on both sides, so more files are parsed. The larger gain is that the tests of the other packages do
not have to run. For the limits, see the
[results for up to 50,000 requirements](https://github.com/Mkots/specknit/blob/main/benches/README.md).

### Files that no tag reaches

*Since 0.4.0.*

A schema, the texts of a CMS or a script can belong to a requirement although no tag and no import says so. Bind such files in
`bindings.toml` next to the `spec.md` of the feature:

```toml
# specs/001-registration/bindings.toml
[[bindings]]
requirements = ["FR-001"]                               # or a whole ID, without a revision
implementation = ["apps/web/src/registration/**"]       # a part of it
inputs = ["schemas/bootstrap.json"]                     # it relies on this
```

A change of such a file selects the requirement in `gate --base` and `tests`, and counts in `impact`, `review` and `context --brief`. So does
another binding (since 0.5.0), and [`specknit policy diff`](../security/weaker-checks.md) lists one that is gone as a weaker check. It is
a claim and no evidence: the requirement still needs its tags. `specknit lint` finds bindings that lead nowhere.

The `kind` of a reason in the JSON says how sure it is:

| Relation | `kind` |
|---|---|
| Link of the trace | `definition`, `removed_link`, `file` with a single step, `relies` |
| Ownership, a claim | `bound` with the relation `ownership` |
| Another binding than before | `binding` with `change`, which is `added` or `removed` |
| Dependency | `file` with a longer way, `package`, `unresolved`, and `bound` with the relation `dependency` |
| What was executed | never a reason, see [Execution evidence](rust.md#execution-evidence) |
