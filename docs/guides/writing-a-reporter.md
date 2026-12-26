# Writing a reporter

specknit learns from a reporter which tests ran and what came out. There is one for
[Vitest and one for Playwright](../verification/vitest-and-playwright.md), and Rust tests need none. For another runner you can
write your own: it is a program that writes a JSON file in [a documented format](../../schemas/README.md).

*Since 0.4.0.*

## Whether it is possible

A report is only half of what specknit needs. To link a tag to a result, it has to find the test that follows the tag in the source.
It does that for JavaScript, TypeScript and Rust.

- **A runner for JavaScript or TypeScript** needs only a reporter, if its tests are declared with calls such as `test('…')` and
  `describe('…')`, and if it tells the line and the column of these calls.
- **Another language**, such as Python, Swift or Go, needs support in specknit itself first: something that finds the tests in its
  source, and their names or positions as the runner tells them. Without it, the tags stay unresolved, whatever a report says.
  [Open an issue](https://github.com/Mkots/specknit/issues) before you write a reporter.

specknit loads no plugins.

## An example

The package `@mkots/specknit-reporter-sdk` finds the project, the ID of the run and the state of Git, and writes the file. What is left is to
translate the events of the runner. [`node-test.mjs`](../../packages/reporter-core/examples/node-test.mjs) does that for the test runner of
Node.js in about 90 lines. Copy it, and add a file with your settings:

```js
// reporter.mjs
import { nodeTest } from './node-test.mjs';

export default nodeTest({ sourceId: 'cart-unit' });
```

```sh
npm install --save-dev @mkots/specknit-reporter-sdk
node --test --test-reporter=./reporter.mjs
specknit verify
```

These are the parts in which a reporter can go wrong:

- **Start with a report.** `new ReportFile(…)` writes one that is not complete. If the runner is killed, it stays there, instead of an
  older one that passed. Create it before the first test, not with the first event.
- **Tell what was left out.** With a filter, the `scope` is `filtered`. If you cannot know, it is `unknown`. Only a run of everything
  that the configuration selects is `full`.
- **List every case**, with each row of a table and each attempt. A test that passed only when it was repeated has the attempt that failed
  in front.
- **Errors outside of tests** belong into `errors`: a hook that failed, or a file that could not be loaded.
- **Name one place.** `line` and `column` are those of the call that declares the test, also for each row of a table.

## Check the reports

`specknit reporter validate` checks files by the rules of `specknit verify`, without a project. It says what is wrong, and what
limits the use of a report that is right:

```sh
specknit reporter validate .specknit/results/
```

A report can be right by the rules and still not say what happened. The conformance suite finds that out. It prescribes small tests, and
compares your reports with what happens in them:

```sh
specknit reporter conformance --list
```

Write these tests for your runner, run each case for itself, and copy its reports from `.specknit/results/` into a directory with the name of
the case, such as `conformance/retries/`. Then compare them:

```sh
specknit reporter conformance conformance
```

Each case names the requirement that it checks, an ID in [the specs of specknit](../../specs/030-reporters/spec.md). The exit code is `1`
until all of them pass.

If the runner has no retries, for example, say so in `conformance/conformance.toml`:

```toml
# ./conformance/conformance.toml
[not_supported]
retries = "the runner has none"
```

That works for cases that `--list` calls optional. The others cannot be left out, because a wrong result could look verified without them.

The reporters for Vitest and Playwright and the example above pass this suite in the CI of specknit.
