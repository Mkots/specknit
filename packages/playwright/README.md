# @mkots/specknit-playwright

Tells [specknit](https://github.com/Mkots/specknit) which tests Playwright ran, so that `specknit verify` can say which requirements
they confirm. Needs Playwright 1.50 or newer.

```sh
npm install --save-dev specknit @mkots/specknit-playwright
```

```ts
// playwright.config.ts
import { defineConfig } from '@playwright/test';

export default defineConfig({
  reporter: [['list'], ['@mkots/specknit-playwright', { sourceId: 'web-e2e' }]],
});
```

```sh
playwright test
specknit verify
```

A test has to pass in each project of Playwright that has it.

## Options

| Option | Meaning | Default |
|---|---|---|
| `sourceId` | Required. What this configuration runs, unique in the project: letters, digits, `.`, `_`, `-` | |
| `output` | A directory, or a file that ends with `.json`. Starts at the root of the project | `.specknit/results` |
| `projectRoot` | The root of the specknit project | the directory with `.specify/` above the configuration |
| `runId` | What joins the reports of one run | `SPECKNIT_RUN_ID`, the workflow in GitHub Actions or GitLab CI, or `local` |

A shard has a file of its own, such as `web-e2e.1-of-3.json`. `specknit verify` needs all of them, also in
[another job](https://mkots.github.io/specknit/docs/integrations/ci/#jobs-and-shards).

## Good to know

- `--reporter` on the command line replaces the reporters of the configuration, this one included. `--add-reporter` does not.
- With a filter such as `--grep`, `--project`, a file or `test.only`, the report says so, and `specknit verify` is not clean.
- Playwright does not tell a reporter about its command, so this one reads the arguments. An option that it does not know makes the
  extent unknown, which is not clean either.
- An error in `afterAll` counts for the whole file, as Playwright does not say which suite it is from.
- Use the reports of the shards, not one from `merge-reports`.
- If the report cannot be written, the run fails.
