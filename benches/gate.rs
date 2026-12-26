//! How much work `specknit gate --base` saves in a workspace with many
//! packages: `cargo bench --bench gate`.
//!
//! The workspace is generated and always the same, so the counts are too. Only
//! the times depend on the computer.

#[path = "../tests/common/mod.rs"]
mod common;

use std::time::{Duration, Instant};

use common::example::{commit, edit, git};
use common::report::Report;
use common::review::approve;
use common::{Sandbox, tag};
use serde_json::Value;

const PACKAGES: usize = 40;
/// Only these use the shared helper.
const WITH_HELPER: usize = 10;
/// In each package, with one tagged test each.
const REQUIREMENTS: usize = 5;
/// In each package, without a tag.
const OTHER_TESTS: usize = 45;
const RUNS: usize = 5;

const HELPER: &str = "packages/testing/src/expect.ts";

fn main() {
    // `cargo test --all-targets` starts it without this argument.
    if !std::env::args().any(|argument| argument == "--bench") {
        return;
    }
    println!(
        "{PACKAGES} packages, {} requirements, {} tests. Median of {RUNS} runs.\n",
        PACKAGES * REQUIREMENTS,
        PACKAGES * (REQUIREMENTS + OTHER_TESTS),
    );
    println!("| Run | Requirements | Reports | Files parsed | Time |");
    println!("|---|---|---|---|---|");

    let project = workspace();
    show("everything", &measure(&project, &[]));

    edit(&project, &source(0), "=> 1", "=> 2 - 1");
    keep_reports(&project, 1);
    show(
        "`--base`, one package changed",
        &measure(&project, &["--base", "main"]),
    );
    git(&project, &["restore", "."]);

    edit(
        &project,
        HELPER,
        "export",
        "export const unused = 0;\nexport",
    );
    keep_reports(&project, WITH_HELPER);
    show(
        "`--base`, shared helper changed",
        &measure(&project, &["--base", "main"]),
    );
}

struct Measured {
    report: Value,
    time: Duration,
}

/// The gate has to pass, because a run that stops early says nothing.
fn measure(project: &Sandbox, options: &[&str]) -> Measured {
    let args = [&["gate", "--json"], options].concat();
    let mut runs: Vec<Measured> = Vec::new();
    for _ in 0..RUNS {
        let start = Instant::now();
        let result = project.run(&args);
        let time = start.elapsed();
        result.assert_code(0);
        let report = result.json();
        runs.push(Measured { report, time });
    }
    runs.sort_by_key(|run| run.time);
    runs.swap_remove(RUNS / 2)
}

fn show(name: &str, measured: &Measured) {
    let Measured { report, time } = measured;
    println!(
        "| {name} | {} of {} | {} | {} | {} ms |",
        report["summary"]["evaluated"],
        report["summary"]["requirements"],
        report["work"]["reports"],
        report["work"]["files"],
        time.as_millis(),
    );
}

fn name(package: usize) -> String {
    format!("package-{package:02}")
}

fn source(package: usize) -> String {
    format!("packages/{}/src/index.ts", name(package))
}

/// Everything is linked, passed, reviewed and committed.
fn workspace() -> Sandbox {
    let project = Sandbox::initialized();
    project.write(".gitignore", ".specknit/\n");
    project.write("package.json", "{\"private\": true}\n");
    project.write("pnpm-workspace.yaml", "packages:\n  - packages/*\n");
    project.write(
        "packages/testing/package.json",
        "{\"name\": \"@x/testing\", \"main\": \"./src/index.ts\"}",
    );
    project.write(
        "packages/testing/src/index.ts",
        "export * from './expect';\n",
    );
    project.write(
        HELPER,
        "export const expectOk = (result) => expect(result).toBe(1);\n",
    );
    let mut config = "[scenarios]\nrequire_current_review = true\n".to_string();
    for package in 0..PACKAGES {
        let name = name(package);
        config += &format!(
            "\n[[verify.reports]]\nrunner = \"specknit\"\nsource = \"{name}\"\nroot = \"packages/{name}\"\n"
        );
        add(&project, package);
    }
    project.write("specknit.toml", config);
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    keep_reports(&project, PACKAGES);
    for package in 0..PACKAGES {
        approve(&project, &name(package), "It works");
    }
    commit(&project);
    project
}

fn add(project: &Sandbox, package: usize) {
    let name = name(package);
    let dir = format!("packages/{name}");
    let (dependencies, import, check) = if package < WITH_HELPER {
        (
            "{\"@x/testing\": \"workspace:*\"}",
            "import { expectOk } from '@x/testing';\n",
            "expectOk(work1())",
        )
    } else {
        ("{}", "", "expect(work1()).toBe(1)")
    };
    project.write(
        format!("{dir}/package.json"),
        format!(
            "{{\"name\": \"@x/{name}\", \"scripts\": {{\"test\": \"vitest run\"}}, \"devDependencies\": {dependencies}}}"
        ),
    );
    let mut code = String::new();
    let mut tests = format!(
        "import {{ expect, test }} from 'vitest';\nimport {{ work1 }} from '../src/index';\n{import}"
    );
    let mut spec = format!("# Feature Specification: {name}\n");
    for number in 1..=REQUIREMENTS {
        let id = format!("{name}/fr-{number:03}");
        code += &tag(&format!("impl:{id}#1"));
        code += &format!("export const work{number} = () => 1;\n");
        tests += &tag(&format!("test:{id}#1"));
        tests += &format!("test('works {number}', () => {{ {check}; }});\n");
        spec += &format!(
            "\n#### FR-{number:03}: Work\n\n`req:{id}#1`\n\nIt MUST work.\n\nNeeds: impl, test\n"
        );
    }
    for number in 0..OTHER_TESTS {
        tests += &format!("test('other {number}', () => {{ {check}; }});\n");
    }
    project.write(source(package), code);
    project.write(format!("{dir}/test/index.test.ts"), tests);
    let feature = format!("specs/{:03}-{name}", package + 1);
    project.write(format!("{feature}/spec.md"), spec);
    project.write(
        format!("{feature}/scenarios.md"),
        format!(
            "# Scenarios\n\n\
             | Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |\n\
             |---|---|---|---|---|---|---|---|\n\
             | It works | success | yes | FR-001 | | test:{name}/fr-001 | | no |\n"
        ),
    );
}

/// The reports of the first packages, as if only their tests had run.
fn keep_reports(project: &Sandbox, count: usize) {
    let results = project.path().join(".specknit/results");
    if results.exists() {
        std::fs::remove_dir_all(&results).expect("the reports can be removed");
    }
    for package in 0..count {
        let name = name(package);
        let mut report = Report::new("vitest", &name, &format!("packages/{name}")).tested(project);
        let required = (1..=REQUIREMENTS).map(|number| format!("works {number}"));
        let other = (0..OTHER_TESTS).map(|number| format!("other {number}"));
        for title in required.chain(other) {
            report = report.test(project, "test/index.test.ts", &title, "passed");
        }
        report.write(project);
    }
}
