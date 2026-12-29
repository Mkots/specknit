//! How much work the gate is. `benches/gate.rs` measures larger sizes and time.

mod common;

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use common::Sandbox;
use common::measure::{self, Counting, Counts};
use common::scale::{COMMANDS, SHAPES, Shape, Subject, many_features, one_feature, workspace};

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The counts are those of the whole process, and `cargo test` runs the tests
/// of a file in one.
static ALONE: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    ALONE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn small() -> Shape {
    match Subject::find("small") {
        Ok(Subject::Generated(shape)) => shape,
        other => panic!("{other:?}"),
    }
}

/// Every file, without what Git and the reports of a run have to change.
fn sources(project: &Sandbox) -> Vec<(PathBuf, Vec<u8>)> {
    let mut open = vec![project.path().to_path_buf()];
    let mut files = Vec::new();
    while let Some(dir) = open.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.strip_prefix(project.path()).unwrap().to_path_buf();
            if name.starts_with(".git") || name.starts_with(".specknit") {
                continue;
            } else if path.is_dir() {
                open.push(path);
            } else {
                files.push((name, std::fs::read(&path).unwrap()));
            }
        }
    }
    files.sort();
    files
}

// [test:scale/fr-001#1]
#[test]
fn a_subject_is_a_size_or_a_project() {
    let _alone = alone();
    let sizes = SHAPES.map(|s| (s.name, s.requirements(), s.all_tests(), s.packages));
    for size in [
        ("small", 100, 500, 5),
        ("medium", 1_000, 10_000, 50),
        ("20k", 2_000, 20_000, 100),
        ("50k", 5_000, 50_000, 100),
        ("large", 10_000, 100_000, 200),
        ("stress", 50_000, 500_000, 500),
    ] {
        assert!(sizes.contains(&size), "{size:?} is not in {sizes:?}");
        assert!(matches!(Subject::find(size.0), Ok(Subject::Generated(_))));
    }

    let here = env!("CARGO_MANIFEST_DIR");
    assert_eq!(Subject::find(here), Ok(Subject::Project(here.into())));

    let reason = Subject::find("huge").unwrap_err();
    assert!(reason.contains("small, medium, large, stress"), "{reason}");
}

// [test:scale/fr-002#1]
#[test]
fn a_size_always_gives_the_same_workspace() {
    let _alone = alone();
    let shape = Shape::new("tiny", 6, 2, 7);
    let project = workspace(&shape);
    assert!(sources(&project) == sources(&workspace(&shape)));

    let result = project.run(&["gate", "--json"]);
    result.assert_code(0);
    let summary = &result.json()["summary"];
    assert_eq!(summary["evaluated"], shape.requirements(), "{result}");
    for check in ["trace", "tests"] {
        let passed = &summary["checks"][check]["pass"];
        assert_eq!(*passed, shape.requirements(), "{result}");
    }
    // one in each module
    let reviewed = &summary["checks"]["review"]["pass"];
    assert_eq!(*reviewed, 12, "{result}");
}

// [test:scale/fr-003#1]
#[test]
fn the_same_project_gives_the_same_counts() {
    let _alone = alone();
    let shape = Shape::new("tiny", 3, 2, 7);
    let project = workspace(&shape);
    // The first evaluation of a process compiles patterns that it keeps, which
    // shows in a project as small as this.
    measure::counts(project.path(), None);
    let (report, first) = measure::counts(project.path(), None);
    let (_, second) = measure::counts(project.path(), None);
    assert_eq!(first.requirements, shape.requirements());
    assert_eq!(first.reports, shape.packages);
    // the test files, and the helper with its index if a package uses it
    assert_eq!(first.files, shape.packages * shape.modules);
    assert_eq!(first.files, report.work.files);
    assert_eq!(second.files, first.files);
    assert_eq!(second.reports, first.reports);
    for (name, before, after) in [
        (
            "bytes read",
            first.read.unwrap_or(1),
            second.read.unwrap_or(1),
        ),
        ("allocations", first.allocations, second.allocations),
        ("heap", first.heap, second.heap),
    ] {
        assert!(before > 0, "no {name}");
        let difference = before.abs_diff(after);
        assert!(difference * 100 < before, "{name}: {before} and {after}");
    }
}

// [test:scale/fr-006#1]
#[test]
fn the_work_grows_no_faster_than_the_project() {
    let _alone = alone();
    let count = |packages| {
        let project = workspace(&Shape::new("tiny", packages, 1, 10));
        // As above, the first evaluation is not counted.
        measure::counts(project.path(), None);
        measure::counts(project.path(), None).1
    };
    let (few, many) = (count(4), count(16));
    assert_eq!(many.reports, 4 * few.reports);
    for (name, few, many) in [
        ("bytes read", few.read, many.read),
        ("allocations", Some(few.allocations), Some(many.allocations)),
        ("heap", Some(few.heap), Some(many.heap)),
    ] {
        let (Some(few), Some(many)) = (few, many) else {
            continue;
        };
        assert!(
            many * 10 <= few * 44,
            "{name}: {few}, and {many} for four times as many packages"
        );
    }
}

/// The commands of `COMMANDS` that begin with one of these words need about four
/// times as much for a feature of four times the size.
#[track_caller]
fn assert_in_proportion(names: &[&str]) {
    let _alone = alone();
    let (few, many) = (one_feature(100), one_feature(400));
    for args in COMMANDS.iter().filter(|args| names.contains(&args[0])) {
        // As above, the first run is not counted.
        measure::command(few.path(), args);
        let before = measure::command(few.path(), args);
        let after = measure::command(many.path(), args);
        for (name, few, many) in [
            ("allocations", before.0, after.0),
            ("bytes of heap", before.1, after.1),
        ] {
            assert!(
                many * 10 <= few * 45,
                "{args:?}: {few} {name}, and {many} for four times the size"
            );
        }
    }
}

// [test:scale/fr-008#1]
#[test]
fn the_work_grows_no_faster_than_the_change() {
    assert_in_proportion(&["review", "impact", "context", "scenarios", "edges"]);
}

// [test:scale/fr-009#1]
#[test]
fn the_work_grows_no_faster_than_the_tasks() {
    assert_in_proportion(&["tasks"]);
}

// [test:project-plan/fr-010#1]
#[test]
fn the_plan_of_all_features_grows_no_faster_than_their_number() {
    let _alone = alone();
    let (few, many) = (many_features(25), many_features(100));
    for command in ["ready", "waves"] {
        let args = ["tasks", command, "--all", "--json"];
        // As above, the first run is not counted.
        measure::command(few.path(), &args);
        let before = measure::command(few.path(), &args);
        let after = measure::command(many.path(), &args);
        for (name, few, many) in [
            ("allocations", before.0, after.0),
            ("bytes of heap", before.1, after.1),
        ] {
            assert!(
                many * 10 <= few * 45,
                "{args:?}: {few} {name}, and {many} for four times as many features"
            );
        }
    }
}

/// Raise a value only together with the reason, here and in the pull request.
/// The bytes are 2 percent above what was measured, and the others 5 percent,
/// because versions of Rust differ a little.
const BUDGET: Counts = Counts {
    requirements: 100,
    // one for each package
    reports: 5,
    // 20 test files, and the shared helper with its index
    files: 22,
    // `git ls-files` reads some of it, to find out whether Git tracks the reports.
    read: Some(438_000),
    allocations: 135_000,
    // The parsed files are kept, so that none is parsed twice.
    heap: 1_487_000,
    // Not checked, because it depends on the computer.
    time: Duration::ZERO,
};

// [test:scale/fr-004#1]
#[test]
fn the_small_size_stays_within_its_budget() {
    let _alone = alone();
    let project = workspace(&small());
    let (_, counts) = measure::counts(project.path(), None);
    assert_eq!(counts.requirements, BUDGET.requirements);
    assert_eq!(counts.reports, BUDGET.reports);
    let number = |count: usize| count as u64;
    let above: Vec<String> = [
        ("parsed files", number(counts.files), number(BUDGET.files)),
        // Only Linux says how much a process reads, so only a run there checks it.
        ("bytes read", counts.read.unwrap_or(0), BUDGET.read.unwrap()),
        ("allocations", counts.allocations, BUDGET.allocations),
        ("bytes of heap", counts.heap, BUDGET.heap),
    ]
    .into_iter()
    .filter(|(_, count, budget)| count > budget)
    .map(|(name, count, budget)| format!("{count} {name}, and the budget is {budget}"))
    .collect();
    assert!(
        above.is_empty(),
        "the gate does more work than before: {}",
        above.join("; ")
    );
}

// [test:scale/fr-005#1]
#[test]
fn a_run_without_a_result_says_why() {
    let _alone = alone();
    let project = workspace(&Shape::new("tiny", 1, 1, 5));
    let run = |args: &[&str], limit| measure::run(project.path(), args, limit);
    let minute = Duration::from_secs(60);

    let finished = run(&["gate", "--json"], minute).unwrap();
    assert_eq!(finished.report["verdict"], "pass");

    let stopped = run(&["gate", "--json"], Duration::ZERO).err().unwrap();
    assert!(
        stopped.contains("stopped after the limit of 0 s"),
        "{stopped}"
    );

    let failed = run(&["query", "nothing", "--json"], minute).err().unwrap();
    assert!(failed.contains("exit status: 2 and no report"), "{failed}");
}

#[test]
fn shared_gates_match_both_standalone_reports() {
    let _alone = alone();
    let project = common::workspace::workspace();
    common::example::edit(&project, "packages/cart/cart.ts", "=> 1", "=> 2");
    for status in ["passed", "failed"] {
        common::workspace::result(&project, "cart", status);
        measure::shared_gates(project.path(), "main", Duration::from_secs(60)).unwrap();
    }
}
