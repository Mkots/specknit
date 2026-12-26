# Vitest and Playwright

Add the reporter to the configuration of the runner. It works next to other reporters:

```sh
npm install --save-dev @mkots/specknit-vitest      # for Vitest 4.1 or newer
npm install --save-dev @mkots/specknit-playwright  # for Playwright 1.50 or newer
```

```ts
// vitest.config.ts
import { SpecknitReporter } from '@mkots/specknit-vitest';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    includeTaskLocation: true, // the positions link the results to the tags
    reporters: ['default', new SpecknitReporter({ sourceId: 'cart-unit' })],
  },
});
```

```ts
// playwright.config.ts
import { defineConfig } from '@playwright/test';

export default defineConfig({
  reporter: [['list'], ['@mkots/specknit-playwright', { sourceId: 'web-e2e' }]],
});
```

Then run your usual scripts, and verify in any directory of the project:

```sh
npm test
specknit verify
```

`sourceId` names what the configuration runs, and has to be unique in the project. Use the same version of the reporters and of
specknit. The options and the setup are in the READMEs of [Vitest](../../packages/vitest/README.md) and
[Playwright](../../packages/playwright/README.md). Coming from 0.1? See the [migration guide](../migrations/0.2.md).

**What a tag stands for.** specknit reads the test files without running them, and links a tag to the results through the exact
position of the test, never through titles:

- It understands `test`, `it`, `describe`, `suite` and `test.describe`, modifiers such as `test.only`, and other names from
  `import { test as setup }` and `const loginTest = test.extend(...)`.
- Every row of `test.each` and every test of a loop has to pass, in every project or browser that has it. A tag in front of a
  loop stands for the test in it.
- A tag at a suite stands for all tests in it.
- Titles can be computed, and need not be unique.

A tag is unresolved, which is a defect, if its test is declared in a function that several places can call, if a table has no
rows, or if the runner reports another position. Vitest does so behind a `test.each` table in a template string: use an array
there.

**What a run proves.** `verify` is not clean, whatever the tests say, if a run was filtered (`-t`, `--grep`, `--project`, a file
on the command line, `test.only`), was interrupted, or failed outside of the tests. An error in a hook counts as a failure of the
tests in its suite, file or project. If the extent of a run cannot be known, it counts as filtered. For a look at a part, use
[`specknit tests`](focused-test-runs.md). Vitest in watch mode writes no report.
