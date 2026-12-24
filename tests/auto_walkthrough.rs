//! The walkthrough of `/specknit-auto` in `tests/fixtures/auto/`, with prepared
//! changes instead of workers and prepared answers instead of reviewers.

mod common;

use common::example::{commit, git};
use common::{CliResult, Sandbox};
use serde_json::{Value, json};

const FIXTURE: &str = "tests/fixtures/auto";
const TASKS: &str = "specs/001-checkout/tasks.md";

/// The example project with specknit, committed as `main`.
fn project() -> Sandbox {
    let project = Sandbox::copy_of(format!("{FIXTURE}/project"));
    project.run(&["init"]).assert_code(0);
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    project
}

/// What a worker does.
fn work(project: &Sandbox, step: &str) {
    let step = Sandbox::copy_of(format!("{FIXTURE}/steps/{step}"));
    for file in std::fs::read_dir(step.path().join("src")).unwrap() {
        let file = format!("src/{}", file.unwrap().file_name().to_string_lossy());
        project.write(&file, step.read(&file));
    }
}

/// `specknit auto` on the only feature.
#[track_caller]
fn auto(project: &Sandbox, args: &[&str]) -> CliResult {
    project.run(&[&["auto"], args, &["--feature", "checkout", "--json"]].concat())
}

#[track_caller]
fn begin(project: &Sandbox, controller: &str, tasks: &[&str]) -> Value {
    let args = [&["begin", "--controller", controller], tasks].concat();
    auto(project, &args).assert_code(0).json()
}

#[track_caller]
fn pass(project: &Sandbox, controller: &str, task: &str) {
    let evidence = [
        "--check",
        "node --test: passed",
        "--failing-test",
        "failed before, since the module was missing",
        "--review",
        "no findings",
        "--reviewer",
        "independent",
    ];
    let args = [&["pass", task, "--controller", controller], &evidence[..]].concat();
    auto(project, &args).assert_code(0);
}

#[track_caller]
fn reject(project: &Sandbox, controller: &str, task: &str) {
    let evidence = [
        "--reason",
        "a percentage above 100 is not refused",
        "--evidence",
        "src/discount.js:3, FR-002",
    ];
    let args = [&["fail", task, "--controller", controller], &evidence[..]].concat();
    auto(project, &args).assert_code(0);
}

/// The next step, with the tasks that are offered.
#[track_caller]
fn next(project: &Sandbox, code: i32) -> (String, Vec<String>) {
    let status = auto(project, &["status"]).assert_code(code).json();
    let offered = status["offered"].as_array().unwrap().iter();
    let offered = offered.map(|task| task["id"].as_str().unwrap().to_string());
    let next = status["next"].as_str().unwrap().to_string();
    (next, offered.collect())
}

fn step(next: &str, offered: &[&str]) -> (String, Vec<String>) {
    let offered = offered.iter().map(ToString::to_string).collect();
    (next.to_string(), offered)
}

// [test:auto/fr-014#1]
#[test]
fn a_rejection_an_interruption_and_a_gap_end_in_a_complete_run() {
    let project = project();
    let status = auto(&project, &["start"]).assert_code(0).json();
    assert_eq!(status["controller"], 1);
    assert_eq!(next(&project, 0), step("start", &["T001"]));
    begin(&project, "1", &["T001"]);
    work(&project, "price");
    pass(&project, "1", "T001");

    // both run together after their common prerequisite
    assert_eq!(next(&project, 0), step("start", &["T002", "T003"]));
    begin(&project, "1", &["T002", "T003"]);
    work(&project, "discount-rejected");
    work(&project, "shipping");
    reject(&project, "1", "T002");
    pass(&project, "1", "T003");

    // a fresh session goes on with the rejected one only
    let resumed = auto(&project, &["resume"]).assert_code(0).json();
    assert_eq!(resumed["controller"], 2);
    assert_eq!(resumed["accepted"], json!(["T001", "T003"]));
    assert_eq!(resumed["unexplained"], json!([]));
    assert_eq!(next(&project, 0), step("start", &["T002"]));
    let begun = begin(&project, "2", &["T002"]);
    assert_eq!(begun["tasks"][0]["attempt"], 2);
    let earlier = &begun["tasks"][0]["earlier"][0];
    assert_eq!(earlier["reason"], "a percentage above 100 is not refused");
    work(&project, "discount");
    // the reviewer sees the whole change and not only that of the second attempt
    let inspected = auto(&project, &["inspect", "T002", "--diff"])
        .assert_code(0)
        .json();
    let diff = inspected["diffs"]["src/discount.js"].as_str().unwrap();
    assert!(diff.contains("+export function discount"), "{diff}");
    pass(&project, "2", "T002");

    assert_eq!(next(&project, 0), step("start", &["T004"]));
    begin(&project, "2", &["T004"]);
    work(&project, "total");
    pass(&project, "2", "T004");

    // the convergence finds the requirement without a task
    assert_eq!(next(&project, 0), step("converge", &[]));
    let gap = "\n## Phase 4: Convergence\n\n- [ ] T005 Handle an empty cart in src/total.js and \
               src/total.test.js per FR-005 (`req:checkout/fr-005#1`) (missing)\n";
    let tasks = project.read(TASKS);
    project.write(
        TASKS,
        format!("{tasks}{gap}{}", gap.replace("T005", "T006")),
    );
    let twice = auto(&project, &["converge", "--controller", "2"]);
    let problem = twice.assert_code(1).json()["problems"][0].to_string();
    assert!(problem.contains("T006 says the same as T005"), "{problem}");
    project.write(TASKS, format!("{tasks}{gap}"));
    let round = auto(&project, &["converge", "--controller", "2"]);
    assert_eq!(round.assert_code(0).json()["added"], json!(["T005"]));

    assert_eq!(next(&project, 0), step("start", &["T005"]));
    begin(&project, "2", &["T005"]);
    work(&project, "empty-cart");
    pass(&project, "2", "T005");
    // T004 changed the same file and was accepted before, which is no reason
    // to look at it again
    assert_eq!(next(&project, 0), step("converge", &[]));
    auto(&project, &["converge", "--controller", "2"]).assert_code(0);
    assert_eq!(next(&project, 0), step("finish", &[]));
    let tests = [
        "finish",
        "--controller",
        "2",
        "--tests",
        "node --test: 5 passed",
    ];
    auto(&project, &tests).assert_code(0);
    assert_eq!(next(&project, 0), step("complete", &[]));
    assert!(!project.read(TASKS).contains("- [ ]"));
}

#[test]
fn a_task_that_is_always_rejected_ends_in_a_blocked_report() {
    let project = project();
    auto(&project, &["start"]).assert_code(0);
    begin(&project, "1", &["T001"]);
    work(&project, "price");
    pass(&project, "1", "T001");
    for attempt in 1..=3 {
        begin(&project, "1", &["T002"]);
        work(&project, "discount-rejected");
        let code = project.read("src/discount.js");
        project.write("src/discount.js", format!("{code}// try {attempt}\n"));
        reject(&project, "1", "T002");
    }
    // the unrelated task still runs, and the dependent one never does
    assert_eq!(next(&project, 0), step("start", &["T003"]));
    begin(&project, "1", &["T003"]);
    work(&project, "shipping");
    pass(&project, "1", "T003");
    assert_eq!(next(&project, 1), step("stop", &[]));
    let status = auto(&project, &["status"]).json();
    assert_eq!(
        status["set_aside"][0]["failures"].as_array().unwrap().len(),
        3
    );
    assert_eq!(status["blocked"][0]["id"], "T004");
    let tests = [
        "finish",
        "--controller",
        "1",
        "--tests",
        "node --test: 3 passed",
    ];
    auto(&project, &tests).assert_code(2);
    assert!(project.read(TASKS).contains("- [ ] T002"));
}
