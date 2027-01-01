# A linter as evidence for a requirement

A trial for [issue 201](https://github.com/Mkots/specknit/issues/201): [Squawk](https://github.com/sbdchd/squawk), a linter for
PostgreSQL migrations, shows that a requirement holds. It works with specknit 0.9.0 as it is.

> A migration MUST create an index concurrently, so that the application can write to the table meanwhile.

That is FR-001 in [`specs/001-migrations/spec.md`](specs/001-migrations/spec.md).

| File | Holds |
|---|---|
| [`migrations/`](migrations) | The migrations |
| [`checks/migrations.checks.mjs`](checks/migrations.checks.mjs) | The tag `test:migrations/fr-001#1`, and which rule of Squawk checks which directory |
| [`checks/squawk.mjs`](checks/squawk.mjs) | The wrapper. Runs Squawk, and writes the report with `@mkots/specknit-reporter-sdk` |
| [`checks/squawk.toml`](checks/squawk.toml) | The settings of Squawk |
| [`specknit.toml`](specknit.toml) | Which files the result is about |

## Run it

You need Node.js 22.18 or newer, pnpm and `specknit`.

```sh
pnpm install --ignore-workspace   # the repository around it is another workspace
pnpm check:migrations
specknit gate
```

```text
✔ require-concurrent-index-creation finds a violation
✔ require-concurrent-index-creation: migrations/0001_create_orders.sql
✔ require-concurrent-index-creation: migrations/0002_index_orders_by_customer.sql
```

`gate` ends with `PASS`. Now add a migration that breaks the rule:

```sh
echo 'CREATE INDEX orders_by_date ON orders (created_at);' > migrations/0003_index_orders_by_date.sql
specknit gate           # FAIL, tests.outdated: nobody has checked the new file
pnpm check:migrations   # finds it
specknit gate           # FAIL, tests.failed
```

## Nothing found is not nothing wrong

Squawk prints only what it found. An empty list can also mean that it did not look. So the wrapper does not trust it:

| What can happen | What Squawk 2.77.0 says | What the wrapper does |
|---|---|---|
| The settings switch the rule off | Nothing | Checks SQL that breaks the rule first. If the rule does not find it, the check fails |
| A `.squawk.toml` in a directory above has other settings | Nothing | Names its own settings |
| The settings exclude the file, or one of several files does not exist | Nothing, if it found another file | Reads the files itself, and hands over their content |
| A comment `squawk-ignore` is in the migration | Nothing | Takes the comment out of force |
| The file has a syntax error | `syntax-error` | The check of this file fails |
| There is no migration | An error, with the exit code `1` of findings | The check fails |
| Squawk does not run | No JSON | The check fails |
| A migration or the settings changed after the check | | `specknit gate` calls the result outdated, because `scenarios.inputs` names these files |

The report has an entry for each rule on each file, and the commit with the content of all files that differ from it.

An exception for one migration is not possible here. It would need a change of the requirement or of the wrapper, which a review can see.
