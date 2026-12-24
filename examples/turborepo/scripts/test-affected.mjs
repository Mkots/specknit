// Run the tests that `specknit gate --base` needs for the current change.
// Usage: node scripts/test-affected.mjs BASE
import { spawnSync } from "node:child_process";
import process from "node:process";

const [base] = process.argv.slice(2);
if (!base) {
  console.error("usage: node scripts/test-affected.mjs BASE");
  process.exit(2);
}

function run(program, args, stdout) {
  const options = { stdio: ["ignore", stdout, "inherit"], encoding: "utf8", maxBuffer: 2 ** 28 };
  const result = spawnSync(program, args, options);
  if (result.error) throw result.error;
  return result;
}

const planned = run("specknit", ["tests", "--base", base, "--json"], "pipe");
if (planned.status !== 0) process.exit(planned.status ?? 2);
const { packages, full_suite: everything } = JSON.parse(planned.stdout);

const filters = [];
if (everything.recommended) {
  console.log(["The tests of all packages, because", ...everything.reasons].join("\n  "));
} else if (packages.length === 0) {
  console.log("The change needs no tests.");
  process.exit(0);
} else {
  const names = packages.map(({ name }) => name);
  console.log(`The tests of ${names.join(", ")}`);
  filters.push(...names.map((name) => `--filter=${name}`));
}
const tests = run("pnpm", ["exec", "turbo", "run", "test", "--continue", ...filters], "inherit");
process.exit(tests.status ?? 1);
