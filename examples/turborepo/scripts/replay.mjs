// Run old tests on new code, and say what that means. `specknit replay plan` names
// the tests that changed together with their code since BASE. COMMAND runs them in
// three checkouts of their own, so this one stays as it is. It can run only the files
// in REPLAY_TESTS, one in each line, whose paths start at the project.
// Reports that are in .specknit/replay/old-old or new-new already are not made again.
// Usage: node scripts/replay.mjs BASE COMMAND...
import { spawnSync } from "node:child_process";
import { appendFileSync, cpSync, existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import process from "node:process";

const RESULTS = ".specknit/replay";

const [base, ...command] = process.argv.slice(2);
if (command.length === 0) throw new Error("usage: node scripts/replay.mjs BASE COMMAND...");

/** Run a program without a shell, and return what it printed. */
function run([program, ...args], { fails = false, shows = false, ...options } = {}) {
  const stdio = ["pipe", shows ? "inherit" : "pipe", "inherit"];
  const ended = spawnSync(program, args, { encoding: "utf8", maxBuffer: 2 ** 28, stdio, ...options });
  if (ended.error) throw ended.error;
  if (ended.status !== 0 && !fails) throw new Error(`${program} ${args[0]} ended with ${ended.status}`);
  return ended.stdout;
}

const plan = JSON.parse(run(["specknit", "replay", "plan", "--base", base, "--json"]));
if (plan.version !== 1) throw new Error("this needs version 1 of the plan");

if (plan.state === "ready") {
  const home = mkdtempSync(join(tmpdir(), "replay-"));
  const inside = run(["git", "rev-parse", "--show-prefix"]).trim();
  try {
    combination("old-old", plan.base);
    combination("new-new", plan.head);
    rmSync(join(RESULTS, "old-new"), { recursive: true, force: true });
    combination("old-new", plan.head, plan.restore);
  } finally {
    rmSync(home, { recursive: true, force: true });
    run(["git", "worktree", "prune"]);
  }

  function combination(name, commit, restore = []) {
    if (existsSync(join(RESULTS, name))) return;
    const checkout = join(home, name);
    run(["git", "worktree", "add", "--quiet", "--detach", checkout, commit]);
    const cwd = join(checkout, inside);
    if (restore.length > 0) {
      const input = restore.map(({ file }) => file).join("\0");
      const from = ["--pathspec-from-file=-", "--pathspec-file-nul"];
      run(["git", "--literal-pathspecs", "restore", `--source=${plan.base}`, ...from], { cwd, input });
    }
    run(["pnpm", "install", "--frozen-lockfile"], { cwd, shows: true });
    // A test that fails is an answer. Without a report, the evaluation says so.
    const tests = plan.tests.join("\n");
    const env = { ...process.env, SPECKNIT_RUN_ID: `replay-${name}`, REPLAY_TESTS: tests };
    run(command, { cwd, env, fails: true, shows: true });
    cpSync(join(cwd, ".specknit/results"), join(RESULTS, name), { recursive: true });
  }
}

const answer = run(["specknit", "replay", "evaluate", "--base", base, "--results", RESULTS]);
console.log(answer);
const { GITHUB_STEP_SUMMARY: summary } = process.env;
if (summary) appendFileSync(summary, `## Old tests on new code\n\n\`\`\`text\n${answer}\`\`\`\n`);
