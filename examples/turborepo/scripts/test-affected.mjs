// Run all units that the changes since BASE need, one after the other.
// Usage: node scripts/test-affected.mjs BASE
import process from "node:process";
import { describe, plan, run } from "./units.mjs";

const [base] = process.argv.slice(2);
if (!base) throw new Error("usage: node scripts/test-affected.mjs BASE");

const execution = plan(base);
console.log(describe(execution));
// All of them, also after a failure: the gate needs every report.
const failed = execution.units.filter((unit) => !run(unit));
if (failed.length > 0) {
  console.error(`failed: ${failed.map(({ id }) => id).join(", ")}`);
  process.exitCode = 1;
}
