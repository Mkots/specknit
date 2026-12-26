# Files without a requirement

The trace starts at the requirements, so it is clean although nobody asked for some of the files. `specknit untraced` lists
the source and test files that lead to no requirement:

```sh
specknit untraced                                # the whole project
specknit untraced --path src/                    # a part of it
specknit untraced --base origin/main --strict    # only what the current change adds
```

```text
Files without a tag
  src/legacy.rs

Files whose tags fit no requirement
  src/export.rs
    • impl:reports/fr-012#1  line 4

Summary
  inspected         4
  linked            2
  untagged          1
  unlinked          1
```

- One tag that fits a requirement is enough for a file, whatever its revision. Outdated and defective tags are up to
  `trace`. Documents, `specs/`, `.specify/`, `.claude/` and, *since 0.4.0,* `specknit.toml` do not count.
- The numbers count files, not lines. A linked file can still have code that nobody asked for.
- It is advice, exit code `0`. `--strict` or `untraced.strict` in [`specknit.toml`](../reference/configuration.md) turns it into a check.
- `--include-unsupported` names files that flashtrace cannot read, and `--show-ignored` what was ignored and why.

**Leave files out.** Some files need no requirement. Name them in `.specknitignore` in the root of the project, with the
syntax of `.gitignore`:

```gitignore
# .specknitignore
**/*.generated.ts
/tests/common/
!/src/checkout.generated.ts
```

It applies to this report only. `trace`, `verify`, `query` and `impact` still read the tags in these files. What
`.gitignore`, `.ignore` or the exclude file of Git hides stays hidden, `!` cannot bring it back.

*Since 0.4.0.* To demand requirements for new code from a certain day on, [record what has none yet](existing-project.md). That needs no history
and does not forget a gap after a merge.

**Look at one change.** With `--base`, only new files and files that lost their last link count. A file that had none
before can be edited freely, and is only counted. A renamed file is new. So an existing project can check each change now, and
work on the full list later:

```toml
[profiles.ci.untraced]
strict = true
```

```yaml
- uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
  with:
    fetch-depth: 0
    persist-credentials: false
- if: github.event_name == 'pull_request'
  run: specknit --profile ci untraced --base "origin/$GITHUB_BASE_REF"
```

When it fails, there are three honest answers: tag the file for a requirement that it really serves, write the missing
requirement, or add it to `.specknitignore`. `/specknit-converge` proposes one for each file, and `/specknit-discover --path FILE` looks for the
requirement in all features.
