# Changed texts

Code and tests are linked to a revision of a requirement. If the text changes from "at least 8 characters" to "at least 12 characters" and
the ID stays `#1`, they still count for it, although nobody looked at them. `specknit trace` cannot see that, and `specknit gate` can:

```sh
specknit gate --revision-base origin/main
```

```text
FAIL  policy basic not satisfied
full  1 of 1 requirements evaluated

req:auth/fr-001#1  trace=text_changed  tests=not_applicable  scenarios=not_configured  edges=not_configured  review=not_configured
  ✘ revision.unchanged  the text changed, and the revision did not  specs/001-auth/spec.md:5
      - The password MUST have at least 8 characters.
      + The password MUST have at least 12 characters.
```

*Since 0.4.0.*

This is a defect with the rule `require_revision_on_change` of the [policy](../verification/policies.md), and a warning in `basic`. The rule needs something to
compare with: `--revision-base`, or `--base`, which also limits what is evaluated. In a pull request that is its target branch, and on `main` the commit
before (`HEAD^1`) or the last release. Without a base the report
says that texts were not compared, and with `--profile ci` a demanded rule is then an error.

What counts is the title and the text, not whitespace. While nothing is linked to a requirement, its text can change freely. *Since 0.5.0*, that
ends with the branch that adds its first code or test: if it also changes the text, the requirement needs a new revision or a confirmation.

## What to do

| Command | What it does |
|---|---|
| `specknit revision check` | Lists these texts since `origin/main`, or since `--base`. Exit code `1` if there is one |
| `specknit revision bump auth/fr-001` | **The meaning changed.** Raises the revision in the spec and lists the code, tests, references and documents that have to follow. It changes none of them, because a tag says that somebody did the work |
| `specknit revision confirm auth/fr-001` | **The meaning is the same**, as after a typo. Shows both texts and asks on the terminal, so an agent cannot do it by accident. `--preview` only shows them |

A confirmation is recorded in `editorial.json` next to the document. Commit it with the change. It counts for exactly these two texts and ends
with the next change. To accept only signed ones, protect the files with [approvals](../security/approvals.md), for example `specs/**/editorial.json`.
