# @mkots/specknit-vitest

Tells [specknit](https://github.com/Mkots/specknit) which tests Vitest ran, so that `specknit verify` can say which requirements they
confirm. Needs Vitest 4.1 or newer.

```sh
npm install --save-dev specknit @mkots/specknit-vitest
```

```ts
// vitest.config.ts
import { SpecknitReporter } from '@mkots/specknit-vitest';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    includeTaskLocation: true,
    reporters: ['default', new SpecknitReporter({ sourceId: 'cart-unit' })],
  },
});
```

```sh
vitest run
specknit verify
```

`includeTaskLocation` is required: the position of a test links its result to the tag in the source. With `projects`, set it in
each project that does not extend the root configuration. The reporter belongs into the root configuration.

## Options

| Option | Meaning | Default |
|---|---|---|
| `sourceId` | Required. What this configuration runs, unique in the project: letters, digits, `.`, `_`, `-` | |
| `output` | A directory, or a file that ends with `.json`. Starts at the root of the project | `.specknit/results` |
| `projectRoot` | The root of the specknit project | the directory with `.specify/` above the configuration |
| `runId` | What joins the reports of one run | `SPECKNIT_RUN_ID`, the workflow in GitHub Actions or GitLab CI, or `local` |

A shard has a file of its own, such as `cart-unit.1-of-3.json`. `specknit verify` needs all of them, also in
[another job](https://mkots.github.io/specknit/docs/integrations/ci/#jobs-and-shards).

## Good to know

- `--reporter` on the command line replaces the reporters of the configuration, this one included.
- Watch mode writes no report, because a rerun has only some of the tests.
- With a filter such as `-t`, `--project`, a file or `test.only`, the report says so, and `specknit verify` is not clean.
- Vitest 4 does not tell about `test.only`. The reporter then looks for `only` in files with skipped tests, and does not see one that
  is in a helper. In CI, Vitest refuses `test.only` by default.
- Vitest reports a wrong line for tests behind a table in a template string. Use an array for `test.each` there.
- If the report cannot be written, the run fails.
