// Fail unless the plan was made and all jobs that it asked for passed. No job is
// fine only if the plan says so.
// Usage: PLAN=success TEST=success UNITS=[...] node scripts/jobs-passed.mjs
import process from "node:process";

const { PLAN: plan, TEST: test, UNITS: units } = process.env;
const expected = units === "[]" ? "skipped" : "success";
if (plan !== "success" || test !== expected) {
  console.error(`The plan ended with ${plan}, and the tests with ${test} instead of ${expected}`);
  process.exitCode = 1;
}
