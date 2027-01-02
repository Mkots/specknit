//! Which jobs of `.github/workflows/ci.yml` run, and what their results mean.
//! Needs Bash, Git and jq.
#![cfg(unix)]

mod common;

use common::example::{commit, git};
use common::{CliResult, Sandbox};
use serde_json::{Value, json};

const JOBS: [&str; 4] = ["example", "package", "npm", "reporters"];

fn script(name: &str) -> String {
    format!("{}/scripts/ci/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// A repository with these files in its first commit.
fn repository(files: &[&str]) -> Sandbox {
    let sandbox = Sandbox::new();
    git(&sandbox, &["init", "--quiet", "--initial-branch=main"]);
    sandbox.write("LICENSE", "");
    for file in files {
        sandbox.write(file, format!("the content of {file}\n"));
    }
    commit(&sandbox);
    sandbox
}

/// The jobs that run for the changes since `base`.
#[track_caller]
fn selected(sandbox: &Sandbox, base: &str) -> Vec<&'static str> {
    selected_in(sandbox, &[base])
}

#[track_caller]
fn selected_in(sandbox: &Sandbox, args: &[&str]) -> Vec<&'static str> {
    let result = sandbox.run_program(&script("changes.sh"), args);
    let lines: Vec<_> = result.assert_code(0).stdout().lines().collect();
    assert_eq!(lines.len(), JOBS.len(), "{result}");
    JOBS.into_iter()
        .zip(lines)
        .filter(|(job, line)| {
            let (name, runs) = line.split_once('=').expect("it is an output");
            assert_eq!(name, *job);
            runs.parse().expect("it is true or false")
        })
        .map(|(job, _)| job)
        .collect()
}

/// The jobs that run when only this file is new.
#[track_caller]
fn selected_for(file: &str) -> Vec<&'static str> {
    let sandbox = repository(&[]);
    sandbox.write(file, "new");
    commit(&sandbox);
    selected(&sandbox, "HEAD^1")
}

#[test]
fn a_change_selects_the_jobs_that_it_can_affect() {
    let cases: &[(&str, &[&str])] = &[
        ("site/src/pages/index.astro", &[]),
        ("specs/001-core/spec.md", &[]),
        ("docs/migrations/0.3.md", &[]),
        ("README.md", &[]),
        (".specify/memory/stack.md", &[]),
        (".github/workflows/site.yml", &[]),
        ("packages/vitest/test/focus.test.ts", &[]),
        ("packages/vitest/src/index.ts", &["example", "reporters"]),
        ("pnpm-lock.yaml", &JOBS),
        ("npm/build.mjs", &["package", "npm"]),
        ("npm/targets.mjs", &["package", "npm", "reporters"]),
        ("npm/verify-reporters.mjs", &["reporters"]),
        ("scripts/package-gnu.sh", &["package", "npm"]),
        ("tests/lint.rs", &[]),
        ("tests/fixtures/runners/package.json", &["reporters"]),
        ("scripts/evidence/collect.sh", &[]),
        (".config/nextest.toml", &[]),
        (".github/workflows/nightly.yml", &[]),
        ("examples/turborepo/package.json", &["example"]),
    ];
    for (file, jobs) in cases {
        assert_eq!(selected_for(file), *jobs, "{file}");
    }
}

#[test]
fn a_change_of_the_program_or_of_ci_selects_all_jobs() {
    for file in [
        "src/main.rs",
        "assets/skills/specknit-plan/SKILL.md",
        "Cargo.lock",
        "mise.toml",
        ".github/workflows/ci.yml",
        "scripts/ci/changes.sh",
        // no rule knows these
        "build.rs",
        "new/site/README.md",
        "a name\nwith \"two\" lines",
    ] {
        assert_eq!(selected_for(file), JOBS, "{file}");
    }
}

#[test]
fn a_pull_request_leaves_the_slow_jobs_of_the_program_to_main() {
    let cases: &[(&str, &[&str])] = &[
        ("src/main.rs", &[]),
        ("assets/skills/specknit-plan/SKILL.md", &[]),
        ("tests/lint.rs", &[]),
        ("Cargo.lock", &JOBS),
        ("pnpm-lock.yaml", &JOBS),
        ("specknit.toml", &[]),
        ("tests/fixtures/runners/package.json", &["reporters"]),
        ("npm/build.mjs", &["package", "npm"]),
        ("examples/turborepo/package.json", &["example"]),
        ("scripts/evidence/collect.sh", &[]),
        (".github/workflows/ci.yml", &JOBS),
        ("mise.toml", &JOBS),
        ("build.rs", &JOBS),
    ];
    for (file, jobs) in cases {
        let sandbox = repository(&[]);
        sandbox.write(file, "new");
        commit(&sandbox);
        let selected = selected_in(&sandbox, &["HEAD^1", "quick"]);
        assert_eq!(selected, *jobs, "{file}");
    }
    let sandbox = repository(&["src/main.rs"]);
    assert_eq!(selected_in(&sandbox, &["", "quick"]), JOBS);
}

#[test]
fn every_file_of_a_change_counts() {
    let sandbox = repository(&[]);
    sandbox.write("examples/a.json", "");
    commit(&sandbox);
    sandbox.write("site/a.ts", "");
    sandbox.write("npm/a.mjs", "");
    commit(&sandbox);
    assert_eq!(selected(&sandbox, "HEAD^1"), ["package", "npm"]);
    assert_eq!(selected(&sandbox, "HEAD~2"), ["example", "package", "npm"]);
}

#[test]
fn a_deleted_or_renamed_file_counts_where_it_was() {
    let sandbox = repository(&["src/a.rs", "npm/b.mjs"]);
    git(&sandbox, &["rm", "--quiet", "npm/b.mjs"]);
    commit(&sandbox);
    assert_eq!(selected(&sandbox, "HEAD^1"), ["package", "npm"]);

    std::fs::create_dir(sandbox.path().join("docs")).unwrap();
    git(&sandbox, &["mv", "src/a.rs", "docs/a.rs"]);
    commit(&sandbox);
    assert_eq!(selected(&sandbox, "HEAD^1"), JOBS);
}

/// GitHub checks out the merge of a pull request into its base branch.
#[test]
fn changes_of_the_base_branch_do_not_count() {
    let sandbox = repository(&[]);
    git(&sandbox, &["switch", "--quiet", "--create", "work"]);
    sandbox.write("site/a.ts", "");
    commit(&sandbox);
    git(&sandbox, &["switch", "--quiet", "main"]);
    sandbox.write("src/a.rs", "");
    commit(&sandbox);
    git(&sandbox, &["merge", "--quiet", "--no-edit", "work"]);
    assert_eq!(selected(&sandbox, "HEAD^1"), [""; 0]);
}

#[test]
fn without_a_usable_base_all_jobs_run() {
    let sandbox = repository(&["site/a.ts"]);
    let none = "0".repeat(40);
    for base in ["", "HEAD^1", "HEAD", "--all", &none] {
        assert_eq!(selected(&sandbox, base), JOBS, "{base}");
    }
}

#[test]
fn the_summary_says_why_a_job_runs() {
    let sandbox = repository(&[]);
    sandbox.write("npm/a.mjs", "");
    commit(&sandbox);
    let command = "GITHUB_STEP_SUMMARY=summary GITHUB_OUTPUT=output \"$0\" HEAD^1";
    let result = sandbox.run_program("bash", &["-c", command, &script("changes.sh")]);
    assert_eq!(result.assert_code(0).stdout(), sandbox.read("output"));
    let summary = sandbox.read("summary");
    assert!(
        summary.contains("| `npm` | yes | `npm/a.mjs` |"),
        "{summary}"
    );
    assert!(summary.contains("| `example` | no |"), "{summary}");
}

/// Judge these results of jobs. `package` is selected, and `example` is not.
fn result(changes: &str, jobs: &Value) -> CliResult {
    let mut needs = json!({
        "changes": {
            "result": changes,
            "outputs": if changes == "success" {
                json!({ "package": "true", "example": "false" })
            } else {
                json!({})
            },
        },
    });
    for (job, result) in jobs.as_object().expect("it is an object") {
        needs[job] = json!({ "result": result, "outputs": {} });
    }
    let command = "NEEDS=$1 \"$0\"";
    let args = ["-c", command, &script("result.sh"), &needs.to_string()];
    Sandbox::new().run_program("bash", &args)
}

#[test]
fn a_missing_job_is_not_an_intentional_skip() {
    result("success", &json!({ "package": "success" })).assert_code(1);
    result("success", &json!({ "example": "skipped" })).assert_code(1);
}

#[test]
fn ci_passes_when_all_selected_jobs_passed() {
    let jobs = json!({ "test": "success", "package": "success", "example": "skipped" });
    result("success", &jobs).assert_code(0);
}

#[test]
fn ci_fails_when_a_job_did_not_do_its_work() {
    for (changes, jobs, named) in [
        ("success", json!({ "package": "failure" }), "package"),
        ("success", json!({ "package": "cancelled" }), "package"),
        ("success", json!({ "package": "skipped" }), "package"),
        ("success", json!({ "example": "failure" }), "example"),
        // It always runs, so `changes` has no output for it.
        ("success", json!({ "test": "skipped" }), "test"),
        ("failure", json!({ "example": "skipped" }), "example"),
        ("failure", json!({ "test": "success" }), "changes"),
        ("cancelled", json!({ "test": "success" }), "changes"),
    ] {
        let result = result(changes, &jobs);
        result.assert_code(1);
        assert!(
            result.stdout().contains(&format!("The job {named} has")),
            "{result}"
        );
    }
}

// [test:scale/fr-013#1]
#[test]
fn two_runners_have_to_come_to_the_same_result() {
    let passed = r#"{"verdict": "pass", "requirements": [{"id": "req:a/b#1"}]}"#;
    let compare = |other: &str| {
        let sandbox = Sandbox::new();
        sandbox.write("one.json", passed);
        sandbox.write("two.json", other);
        sandbox.run_program(&script("same-evaluation.sh"), &["one.json", "two.json"])
    };
    compare(passed).assert_code(0);
    for other in [
        r#"{"verdict": "pass", "requirements": [{"id": "req:a/b#2"}]}"#,
        r#"{"verdict": "fail", "requirements": [{"id": "req:a/b#1"}]}"#,
        r#"{"verdict": "pass", "requirements": []}"#,
        "{}",
        "{",
        "",
    ] {
        compare(other).assert_code(1);
    }
    let sandbox = Sandbox::new();
    sandbox.write("one.json", passed);
    let missing = ["one.json", "missing.json"];
    sandbox
        .run_program(&script("same-evaluation.sh"), &missing)
        .assert_code(1);
}

#[test]
fn the_required_job_waits_for_all_others() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let (_, jobs) = workflow.split_once("\njobs:\n").unwrap();
    let mut names: Vec<_> = jobs
        .lines()
        .filter_map(|line| line.strip_prefix("  ")?.strip_suffix(':'))
        .filter(|name| !name.starts_with([' ', '#']))
        .collect();
    assert_eq!(names.pop(), Some("ci"), "it is the last job");
    let (_, required) = jobs.split_once("\n  ci:\n").unwrap();
    let needs = required
        .lines()
        .find_map(|line| line.strip_prefix("    needs: [")?.strip_suffix(']'))
        .unwrap();
    let mut needs: Vec<_> = needs.split(", ").collect();
    names.sort_unstable();
    needs.sort_unstable();
    assert_eq!(needs, names);
    for job in JOBS {
        let condition = format!("needs.changes.outputs.{job} == 'true'");
        let conditions = jobs
            .lines()
            .filter(|line| line.starts_with("    if: ") && line.contains(&condition));
        assert_eq!(conditions.count(), 1, "{job}");
        let output = format!("      {job}: ${{{{ steps.changes.outputs.{job} }}}}\n");
        assert!(jobs.contains(&output), "{job}");
    }
}

#[test]
fn both_web_suites_must_be_complete_and_from_this_run() {
    let project = Sandbox::new();
    let check = || {
        project.run_program(
            "env",
            &[
                "GITHUB_SHA=head",
                "GITHUB_RUN_ID=42",
                &script("check-web.sh"),
            ],
        )
    };
    let part =
        |source: &str, name: &str, shard: (u8, u8), commit: &str, run: &str, complete: bool| {
            let result = json!({
                "sourceId": source,
                "shard": { "index": shard.0, "total": shard.1 },
                "commit": commit,
                "runId": run,
                "complete": complete,
            });
            project.write(format!(".specknit/results/{name}.json"), result.to_string());
        };
    let report = |source: &str, commit: &str, run: &str, complete: bool| {
        part(source, source, (1, 1), commit, run, complete);
    };
    report("reporters", "head", "github-42", true);
    check().assert_code(1);
    report("site", "old", "github-42", true);
    check().assert_code(1);
    report("site", "head", "github-41", true);
    check().assert_code(1);
    report("site", "head", "github-42", false);
    check().assert_code(1);
    report("site", "head", "github-42", true);
    check().assert_code(0);

    // A part for itself, next to one of another division, twice, and incomplete.
    let first = |name: &str| part("site", name, (1, 2), "head", "github-42", true);
    first("site");
    check().assert_code(1);
    first("site.2-of-2");
    check().assert_code(1);
    let second = |complete| part("site", "site.2-of-2", (2, 2), "head", "github-42", complete);
    second(false);
    check().assert_code(1);
    second(true);
    check().assert_code(0);
    report("site", "head", "github-42", true);
    check().assert_code(1);
}

// [test:scale/fr-010#1]
#[test]
fn the_partition_comparison_rejects_incomplete_and_duplicate_results() {
    let workflow = include_str!("../.github/workflows/partitions.yml");
    assert!(workflow.contains("needs: [build, reuse]"));
    assert!(workflow.contains("python3 scripts/ci/compare-partitions.py target/parts"));
    Sandbox::new()
        .run_program("python3", &[&script("test-partitions.py")])
        .assert_code(0);
}

// [test:scale/fr-011#1]
#[test]
fn the_parts_of_the_tests_become_one_result_only_if_they_are_complete() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let (_, job) = workflow.split_once("\n  test:\n").unwrap();
    let (_, parts) = job.split_once("        part: [").unwrap();
    let count = parts.split(']').next().unwrap().split(',').count();
    let merge = format!("scripts/ci/merge-partitions.py target/parts {count}\n");
    assert!(workflow.contains(&merge), "{merge}");
    assert!(job.contains(r#"--partition "slice:$PART""#));
    Sandbox::new()
        .run_program("python3", &[&script("test-merge-partitions.py")])
        .assert_code(0);
}

// [test:scale/fr-012#1]
#[test]
fn the_parts_of_the_evidence_are_joined_and_verified() {
    let workflow = include_str!("../.github/workflows/ci.yml");
    let job = |name: &str| {
        let (_, job) = workflow.split_once(&format!("\n  {name}:\n")).unwrap();
        job.split("\n\n  ").next().unwrap()
    };
    let test = job("test");
    assert!(
        test.contains("- run: scripts/evidence/collect.sh --locked --no-fail-fast --partition")
    );
    assert!(test.contains("            target/specknit/evidence/\n"));
    let (_, joined) = job("dogfood").split_once("merge-partitions.py").unwrap();
    assert!(joined.contains("- run: scripts/ci/verify-evidence.sh\n"));
    Sandbox::new()
        .run_program(
            "python3",
            &[&script("test-merge-partitions.py"), "--verbose", "Evidence"],
        )
        .assert_code(0);
}

/// A second run of all tests is only for the nightly workflow.
#[test]
fn only_the_nightly_run_repeats_all_tests() {
    let ci = include_str!("../.github/workflows/ci.yml");
    assert!(ci.contains("      independent: ${{ inputs.independent || false }}\n"));
    assert!(ci.contains("    if: needs.changes.outputs.independent == 'true'\n"));
    assert_eq!(ci.matches("run: mise run test\n").count(), 2, "and macOS");
    let nightly = include_str!("../.github/workflows/nightly.yml");
    assert!(nightly.contains("      all: true\n      independent: true\n"));
    assert!(!include_str!("../.github/workflows/release.yml").contains("independent"));
    for evaluation in ["evaluation-test.json", "evaluation-independent.json"] {
        assert!(ci.contains(&format!("run: scripts/ci/evaluation.sh {evaluation}\n")));
    }
    assert!(ci.contains(
        "run: scripts/ci/same-evaluation.sh evaluation-test.json evaluation-independent.json"
    ));
}
