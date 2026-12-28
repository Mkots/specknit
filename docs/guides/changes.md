# Before and after a change

`specknit impact` names the requirements that rely on something, and the tests that deserve a look:

```sh
specknit impact --requirement auth/fr-001   # before a change of the requirement
specknit impact --file src/session.rs       # before a change of the code
specknit impact --base origin/main          # what the current change can affect
```

- An effect is **explicit** if the definition of a requirement changes and references lead to it. It is only
  **possible** if a file changes that has code for the requirement.
- With `--base`, a requirement with `#*` is found although its reference still matches. References and requirements that
  only the base has count too, and are marked.
- Changed code without a tag is listed, because nothing can be said about it.
- *Since 0.9.0.* With `--base`, it names tests that [changed together with the code](../verification/joint-changes.md) while the requirement stayed the same.
- It is advice. The exit code is `0` whatever is affected.

`review`, `context` and `tests` use the same links: a changed requirement names those that rely on it, a task shows what
its requirements rely on, and the packages with tests of affected requirements are listed as possibly affected.

## Review a change

The trace compares revisions. If the text of a requirement changes and its revision does not, the trace stays green.
`specknit review` shows such changes:

```sh
specknit review --base origin/main
```

```text
req:greeting/fr-001#1 "FR-001: Greet by name": edited at the same revision
    at specs/001-greeting/spec.md:7
    before: The page MUST greet the visitor by the name in the query. Spaces around the name are dropped.
    after:  The page MUST greet the visitor by the name in the query. Spaces around the name are preserved.
    • impl:greeting/fr-001#1  apps/web/src/index.ts:5  linked, file not changed
    • test:greeting/fr-001#1  packages/greeting/src/index.test.ts:4  linked, file not changed
    • test:greeting/fr-001-page#1  apps/web/src/index.test.ts:6  linked, file not changed
    Did the meaning change? If so, raise the revision and revisit the code and tests. If not, nothing is left to do.
```

- The working tree is compared with the merge base of `HEAD` and `--base`. Uncommitted and untracked files count, ignored
  ones do not. Nothing is written.
- Requirements and design items are matched by ID, also if they moved to another file. The review names added, removed
  and revised ones, changed texts, changed needs, and evidence that is gone. Whitespace does not count.
- *Since 0.4.0.* A split, a merge, a move, a replacement or a withdrawal is one entry if it is [recorded](history.md).
  Since 0.5.0, `specknit gate` demands that in CI.
- It is no verdict. The exit code is `0` whatever changed, and defects that were there before are left to `trace`.
- In CI, `actions/checkout` needs `fetch-depth: 0`. If the base is missing, the message says how to fetch it.

With `reports.codeowners`, it also names the owners of the requirements and of the linked files.
