//! One view of the project for all commands: what they parse, and what they do
//! not need.

mod common;

use std::collections::HashMap;
use std::ffi::OsString;

use common::example::{commit, edit, git};
use common::scale::{HELPER, Shape, keep_reports, workspace};
use common::shop::{REPORT, finding, gate, shop};
use common::{Sandbox, tag};
use specknit::cli;
use specknit::runners::RUNNERS;
use specknit::sources::observe::{self, Parsed};

/// Commands that only read, in the project as it is.
const ALONE: [&[&str]; 13] = [
    &["trace"],
    &["verify"],
    &["gate"],
    &["matrix"],
    &["status"],
    &["explain", REQUIREMENT],
    &["query", REQUIREMENT],
    &["impact", "--requirement", REQUIREMENT],
    &["scenarios", "--feature", FEATURE],
    &["edges", "--feature", FEATURE],
    &["context", "--requirement", REQUIREMENT, "--brief"],
    &["untraced"],
    &["lint"],
];

/// Commands that compare it with a base.
const COMPARED: [&[&str]; 8] = [
    &["review"],
    &["tests"],
    &["gate"],
    &["impact"],
    &["status"],
    &["explain", REQUIREMENT],
    &["revision", "check"],
    &["policy", "diff"],
];

const FEATURE: &str = "package-02";
const REQUIREMENT: &str = "package-02/fr-001";

/// What a command parses in this process.
#[track_caller]
fn parsed(project: &Sandbox, args: &[&str]) -> Vec<Parsed> {
    let args = ["specknit"].iter().chain(args).map(OsString::from);
    let (result, parsed) = observe::watch(|| cli::run_with(args, project.path(), RUNNERS));
    if let Err(error) = result {
        panic!("{error}");
    }
    parsed
}

fn count(parsed: &[Parsed], parser: &str) -> usize {
    parsed.iter().filter(|(name, _)| *name == parser).count()
}

#[track_caller]
fn assert_once(parsed: &[Parsed], args: &[&str]) {
    let mut times: HashMap<&Parsed, usize> = HashMap::new();
    for one in parsed {
        *times.entry(one).or_default() += 1;
    }
    times.retain(|_, times| *times > 1);
    assert!(times.is_empty(), "{args:?} parses again: {times:#?}");
}

// [test:snapshot/fr-002#1]
#[test]
fn a_command_parses_nothing_twice() {
    let shape = Shape::new("tiny", 3, 2, 7);
    let project = workspace(&shape);
    for args in ALONE {
        let parsed = parsed(&project, args);
        assert_once(&parsed, args);
        assert!(count(&parsed, "flashtrace") <= 1, "{args:?}");
    }
    // so that the counter is known to see each parser
    let gate = parsed(&project, &["gate"]);
    assert_eq!(count(&gate, "flashtrace"), 1);
    assert_eq!(count(&gate, "report"), shape.packages);
    assert!(count(&gate, "javascript") >= shape.packages * shape.modules);

    // the same with Rust, where one helper belongs to all tests
    let project = crates();
    for args in [&["verify"][..], &["gate"], &["matrix"], &["status"]] {
        let parsed = parsed(&project, args);
        assert_once(&parsed, args);
        // src/lib.rs, two tests and their helper
        assert_eq!(count(&parsed, "rust"), 4, "{args:?}: {parsed:#?}");
    }
}

/// Two test files that share a module, with results.
fn crates() -> Sandbox {
    let project = Sandbox::initialized();
    project.write(
        "Cargo.toml",
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    project.write(
        "src/lib.rs",
        tag("impl:app/fr-001#1") + "pub fn work() {}\n",
    );
    project.write("tests/common/mod.rs", "pub fn check() {}\n");
    project.write(
        "specs/001-app/spec.md",
        "`req:app/fr-001#1`\n\nIt MUST work.\n\nNeeds: impl, test\n",
    );
    let mut suites = String::new();
    for file in ["one", "two"] {
        let test = "#[test]\nfn works() {\n    common::check();\n}\n";
        project.write(
            format!("tests/{file}.rs"),
            format!("mod common;\n\n{}{test}", tag("test:app/fr-001#1")),
        );
        suites +=
            &format!("<testsuite name=\"app::{file}\"><testcase name=\"works\"/></testsuite>");
    }
    project.write(
        "target/nextest/default/junit.xml",
        format!("<testsuites timestamp=\"2999-01-01T00:00:00.000+00:00\">{suites}</testsuites>"),
    );
    project
}

// [test:snapshot/fr-003#1]
#[test]
fn both_sides_share_what_did_not_change() {
    let shape = Shape::new("tiny", 5, 1, 7);
    let project = workspace(&shape);
    edit(&project, HELPER, "toBe(1)", "toEqual(1)");
    commit_on_a_branch(&project);
    keep_reports(&project, &shape, &shape.with_helper());
    for args in COMPARED {
        let args = [args, &["--base", "main"]].concat();
        let parsed = parsed(&project, &args);
        assert_once(&parsed, &args);
        // one for each side
        assert!(count(&parsed, "flashtrace") <= 2, "{args:?}");

        let mut places: HashMap<&str, usize> = HashMap::new();
        for (parser, path) in &parsed {
            let path = path.to_str().unwrap();
            if let Some(at) = path.find("packages/").filter(|_| *parser == "javascript") {
                *places.entry(&path[at..]).or_default() += 1;
            }
        }
        places.retain(|_, times| *times > 1);
        places.remove(HELPER);
        assert!(places.is_empty(), "{args:?} parses both sides: {places:?}");
    }
    let gate = parsed(&project, &["gate", "--base", "main"]);
    let helper = gate.iter().filter(|(_, path)| path.ends_with(HELPER));
    assert_eq!(helper.count(), 2, "{gate:#?}");
}

fn commit_on_a_branch(project: &Sandbox) {
    git(project, &["switch", "--quiet", "--create", "work"]);
    commit(project);
}

// [test:snapshot/fr-001#1]
#[test]
fn a_command_loads_only_what_it_needs() {
    let project = shop();
    for args in [&["trace"][..], &["lint"], &["query", "shop/fr-001"]] {
        let parsed = parsed(&project, args);
        assert_eq!(count(&parsed, "report"), 0, "{args:?}");
        assert_eq!(count(&parsed, "javascript"), 0, "{args:?}");
    }

    // A broken part is an error for who needs it, and hides no other defect.
    project.write(REPORT, "{");
    project.run(&["trace"]).assert_code(0);
    project.run(&["verify"]).assert_code(2);
    edit(
        &project,
        "web/shop.ts",
        "impl:shop/fr-003#1",
        "impl:shop/fr-003#2",
    );
    let report = gate(&project, 2);
    finding(&report, "reports.unusable");
    finding(&report, "trace.uncovered-need");
}
