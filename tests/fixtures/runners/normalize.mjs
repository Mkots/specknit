// Print a report without what differs from run to run, or from one version of
// a runner to the next. Usage: node normalize.mjs REPORT

import { readFileSync } from 'node:fs'

const changing = ['runnerVersion', 'reporter', 'startedAt', 'finishedAt', 'durationMs', 'id', 'message']
const report = JSON.parse(readFileSync(process.argv[2], 'utf8'))
// Vitest gives a wrong line behind a table in a template string, not always the same.
for (const test of report.tests) if (test.title.startsWith('table ')) test.line = 'wrong'
const stable = (key, value) => (changing.includes(key) ? undefined : value)
console.log(JSON.stringify(report, stable, 1))
