// Plan the jobs for the changes since BASE. The output `units` is the matrix.
// Usage: node scripts/plan.mjs BASE
import { appendFileSync } from "node:fs";
import process from "node:process";
import { describe, plan } from "./units.mjs";

const [base] = process.argv.slice(2);
if (!base) throw new Error("usage: node scripts/plan.mjs BASE");

const execution = plan(base);
console.log(describe(execution));
const { GITHUB_OUTPUT: outputs, GITHUB_STEP_SUMMARY: summary } = process.env;
if (outputs) appendFileSync(outputs, `units=${JSON.stringify(execution.units)}\n`);
if (summary) appendFileSync(summary, `## Planned tests\n\n\`\`\`text\n${describe(execution)}\n\`\`\`\n`);
