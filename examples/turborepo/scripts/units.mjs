// The units that `specknit tests` plans, for the scripts next to this file.
import { spawnSync } from "node:child_process";

/** What has to run for the changes since `base`. An error means that nobody knows. */
export function plan(base) {
  const args = ["tests", "--base", base, "--json"];
  const stdio = ["ignore", "pipe", "inherit"];
  const planned = spawnSync("specknit", args, { stdio, encoding: "utf8", maxBuffer: 2 ** 28 });
  if (planned.error) throw planned.error;
  if (planned.status !== 0) throw new Error("specknit cannot plan the tests, see above");
  const { execution } = JSON.parse(planned.stdout);
  if (execution?.version !== 1) throw new Error("this needs the plan of specknit 0.7, version 1");
  if (execution.state === "unresolved") {
    throw new Error(["The tests cannot be divided", ...execution.problems].join("\n  "));
  }
  return execution;
}

/** One line about the plan, and one for each unit. */
export function describe({ scope, fallback, suites, units }) {
  const because = fallback.length > 0 ? `, because ${fallback.join(", ")}` : "";
  const total = suites.total === null ? "" : ` of ${suites.total}`;
  const lines = [`${scope}: ${suites.selected}${total} suites${because}`];
  return lines.concat(units.map(({ id }) => `  ${id}`)).join("\n");
}

/** Run the command of a unit, without a shell. Returns whether it passed. */
export function run({ command: [program, ...args] }) {
  const { error, status } = spawnSync(program, args, { stdio: "inherit" });
  if (error) throw error;
  return status === 0;
}
