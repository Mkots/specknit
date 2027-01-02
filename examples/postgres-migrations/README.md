# A linter as evidence for a requirement

An example for the guide [A linter as evidence](../../docs/guides/linter-as-evidence.md): [Squawk](https://github.com/sbdchd/squawk), a linter for
PostgreSQL migrations, shows that a requirement holds. It works with specknit 0.9.0 as it is.

> A migration MUST create an index concurrently, so that the application can write to the table meanwhile.

That is FR-001 in [`specs/001-migrations/spec.md`](specs/001-migrations/spec.md).

| File | Holds |
|---|---|
| [`migrations/`](migrations) | The migrations |
| [`checks/migrations.test.js`](checks/migrations.test.js) | The tag `test:migrations/fr-001#1`, and an ordinary Vitest test that runs Squawk |
| [`vitest.config.js`](vitest.config.js) | The reporter `@mkots/specknit-vitest`, which writes the report |
| [`checks/squawk.toml`](checks/squawk.toml) | The settings of Squawk |
| [`specknit.toml`](specknit.toml) | Which files the result is about |

## Run it

You need Node.js 22.18 or newer, pnpm and `specknit`.

```sh
pnpm install --ignore-workspace   # the repository around it is another workspace
pnpm test
specknit gate
```

`gate` ends with `PASS`. Now add a migration that breaks the rule:

```sh
echo 'CREATE INDEX orders_by_date ON orders (created_at);' > migrations/0003_index_orders_by_date.sql
specknit gate   # FAIL, tests.outdated: nobody has checked the new file
pnpm test       # names the file and the line
specknit gate   # FAIL, tests.failed
```

## Nothing found is not nothing wrong

Squawk prints only what it found. An empty list can also mean that it did not look. So the test does not trust it:

| What can happen | What Squawk 2.77.0 says | What the test does |
|---|---|---|
| The settings switch the rule off | Nothing | First checks SQL that breaks the rule, and fails if the rule does not find it |
| A `.squawk.toml` in a directory above has other settings | Nothing | Names its own settings |
| The settings exclude the file, or one of several files does not exist | Nothing, if it found another file | Reads the files itself, and hands over their content |
| A comment `squawk-ignore` is in the migration | Nothing | Takes the comment out of force |
| The file has a syntax error | `syntax-error` | Fails |
| There is no migration | An error, with the exit code `1` of findings | Fails |
| Squawk does not run | No JSON | Fails |
| A migration or the settings changed after the test | | `specknit gate` calls the result outdated. `scenarios.inputs` names these files |

An exception for one migration is not possible here. It would need a change of the requirement or of the test, which a review can see.
