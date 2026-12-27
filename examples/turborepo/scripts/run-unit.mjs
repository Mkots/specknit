// Run one unit of the plan, which is JSON in the variable UNIT.
// Usage: UNIT=... node scripts/run-unit.mjs
import process from "node:process";
import { run } from "./units.mjs";

process.exitCode = run(JSON.parse(process.env.UNIT)) ? 0 : 1;
