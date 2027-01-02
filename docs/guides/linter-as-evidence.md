# A linter as evidence

Some requirements are hard to test and easy to lint. An ordinary test that runs the linter can show that such a requirement holds, and `specknit gate` counts it like any other test.

Examples are migrations that do not block writes, licenses of dependencies, the size of a bundle, accessibility, and the contract of an API. [`examples/postgres-migrations`](../../examples/postgres-migrations) is a whole project with [Squawk](https://github.com/sbdchd/squawk), a linter for PostgreSQL migrations. This page uses parts of it.

## When it fits

| You want to | Do this |
|---|---|
| show that one requirement holds, and a rule of a linter checks just that | Write a test that runs this rule, as below |
| see all findings of a linter | Run it as its own step in CI. Findings without a requirement do not belong in the gate |

specknit does not read the output of linters, and needs no reporter of its own for them. The test runner reports the result.

## Write the test

The requirement asks for a test, and for code only if there is some:

```markdown
### FR-001: Create indexes without blocking writes

`req:migrations/fr-001#1`

A migration MUST create an index concurrently, so that the application can write to the table meanwhile.

Needs: test
```

The tag goes in front of a suite with two tests. The first one shows that the rule works, the second one uses it:

```js
// checks/migrations.test.js, Vitest
// [test:migrations/fr-001#1]
describe('An index is created without blocking writes', () => {
  test('the rule is on', () => {
    expect(violations('CREATE INDEX by_customer ON orders (customer_id);', 'sample.sql')).toHaveLength(1);
  });

  test('no migration breaks it', () => {
    const files = globSync('migrations/**/*.sql').sort();
    expect(files).not.toHaveLength(0);
    expect(files.flatMap((file) => violations(readFileSync(file, 'utf8'), file))).toEqual([]);
  });
});
```

`violations` starts the linter and returns what the rule found, as `file:line message`. It is in the
[whole test](../../examples/postgres-migrations/checks/migrations.test.js). Vitest needs the reporter and `includeTaskLocation`, see
[Vitest and Playwright](../verification/vitest-and-playwright.md).

Give the tests constant titles if a person should confirm them with a [review](../verification/scenarios.md#reviews-of-scenarios). With a
test for each file, in a loop or with `test.each`, such a review is not possible. The settings of the next section work for these tests as
well. *Before 0.10.0* they had no effect there, and the gate only warned.

## Name the files it reads

The result has to be about the files as they are now. specknit compares all files that it can search for tags, such as SQL, TOML and source
code. It does not notice a change in others, such as JSON, because the source of the test does not say that the linter reads them. So name
the files and the settings of the linter, whatever their type:

```toml
[[scenarios.inputs]]
of = ["checks/migrations.test.js"]
paths = ["migrations/**", "checks/squawk.toml"]
```

If one of them is added, changed or removed after the test, `specknit gate` calls the result outdated until the test runs again. More about this is in
[What a test relies on](../verification/scenarios.md#what-a-test-relies-on).

## Nothing found is not nothing wrong

A linter reports only violations. An empty list can also mean that it did not look, so the test has to make sure that it did:

| What can happen | What the test does |
|---|---|
| The rule is switched off, or was renamed | Checks a sample that breaks the rule, and fails if nothing is found |
| No file was checked | Lists the files itself, and fails without any |
| Settings exclude a file, or settings in a directory above apply | Hands over the content of each file, and names the settings |
| A comment in a file silences the rule | Takes the comment out of force, or fails if there is one |
| A file has a syntax error, and the linter skips the rest | Counts the syntax error as a violation |
| The linter does not start, or fails | Fails if there is no result that can be read. The exit code is not enough: Squawk uses `1` for violations and for some failures |

Linters differ in what they pass over in silence. Try each case once: break it on purpose, and see whether `specknit gate` fails.

## What you do not see

- **The gate names the test, and not the violation.** The file and the line are in the output of the test runner.
- **The tag has to be at a test** in JavaScript, TypeScript or Rust. It cannot be in the settings of a linter.
- **A passed rule is not the whole requirement.** Write the requirement so that it says what the rule checks, and give what is left a
  requirement and a test of its own.
