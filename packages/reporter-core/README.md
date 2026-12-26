# @mkots/specknit-reporter-sdk

For authors of a reporter that tells [specknit](https://github.com/Mkots/specknit) which tests a runner ran. For Vitest and Playwright
there are [`@mkots/specknit-vitest`](https://www.npmjs.com/package/@mkots/specknit-vitest) and
[`@mkots/specknit-playwright`](https://www.npmjs.com/package/@mkots/specknit-playwright).

```sh
npm install @mkots/specknit-reporter-sdk
```

```js
import { ReportFile } from '@mkots/specknit-reporter-sdk';

// When the run starts. Writes an incomplete report, which stays if the runner is killed.
const report = new ReportFile(
  { sourceId: 'cart-unit' },
  {
    runner: 'my-runner',
    runnerVersion: '1.2.3',
    reporter: { name: 'my-reporter', version: '1.0.0' },
    workspace: process.cwd(),
    shard: { index: 1, total: 1 },
  },
);

// When it is over. Files are absolute paths.
report.finish({ scope: 'full', complete: true, status: 'passed', errors: [], tests });
```

| Export | Purpose |
|---|---|
| `ReportFile` | Finds the project, the ID of the run and what Git says about the files, and writes the report. Throws if it cannot |
| `extent({ filtered, unknown })` | The `scope`, from the reasons that make a run less than a full one |
| `message(error)` | The text of an error, without colors and not too long |
| `real(path)`, `below(directory, path)` | Compare paths of different programs |
| `Report`, `Test`, `RunError` and others | The types of [the format](https://github.com/Mkots/specknit/blob/main/schemas/README.md) |

[Writing a reporter](https://github.com/Mkots/specknit/blob/main/docs/guides/writing-a-reporter.md) shows a whole one for the test runner of
Node.js, and how `specknit reporter conformance` checks yours. Use the version that specknit has.
