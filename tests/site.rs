//! The website in `site/` against specknit itself. What needs a browser is
//! tested in `site/tests/`.

mod common;

use std::path::{Path, PathBuf};

use common::example::{commit, example, git};
use common::report::Report;
use common::review::approve;
use common::{CliResult, Sandbox};
use specknit::runners::real;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const SPEC: &str = "specs/001-greeting/spec.md";

// [test:site/fr-003#2]
#[test]
fn the_terminal_shows_what_specknit_prints() {
    let project = example();
    let linked = project.run(&["trace"]);
    linked.assert_code(0);
    assert_printed("trace-linked.txt", &linked);

    let spec = project.read(SPEC);
    let raised = spec.replace("`req:greeting/fr-001#1`", "`req:greeting/fr-001#2`");
    assert_ne!(spec, raised, "{SPEC} has no FR-001 at revision 1");
    project.write(SPEC, raised);
    let stale = project.run(&["trace"]);
    stale.assert_code(1);
    let shown = assert_printed("trace.txt", &stale);
    assert!(shown.contains("revision mismatch"), "{shown}");
}

const STATES: [(&str, Option<&str>); 6] = [
    ("1-current", Some("passed")),
    ("2-raised", None),
    ("3-tagged", None),
    ("4-failed", Some("failed")),
    ("5-passed", Some("passed")),
    ("6-reviewed", None),
];

// [test:site/fr-022#1]
#[test]
fn the_states_of_a_feature_are_real() {
    const NAME: &str = "The visitor is greeted";
    let project = Sandbox::initialized();
    project.write(".gitignore", ".specknit/\n");
    project.write("specknit.toml", "[policy]\nrequire_current_review = true\n");
    project.write("specs/001-greeting/contracts/page.md", "# Page\n");
    let scenarios = format!(
        "# Scenarios\n\n\
         | Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |\n\
         |---|---|---|---|---|---|---|---|\n\
         | {NAME} | success | yes | FR-001 | contracts/page.md | test:greeting/fr-001 | | no |\n"
    );
    project.write("specs/001-greeting/scenarios.md", scenarios);
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);

    for (state, tests) in STATES {
        let file = format!("states/{state}.txt");
        let shown = std::fs::read_to_string(content(&file)).unwrap();
        let (files, runs) = shown.split_once("$ ").unwrap();
        // The page shows the files without their beginning.
        let mut written = 0;
        for part in files.split("== ").skip(1) {
            let (path, text) = part.split_once('\n').unwrap();
            let start = match path {
                SPEC => "# Feature Specification: Greeting\n\n",
                "src/greeting.test.ts" => {
                    "import { expect, test } from 'vitest';\nimport { greeting } from './greeting';\n\n"
                }
                _ => "",
            };
            project.write(path, format!("{start}{text}"));
            written += 1;
        }
        assert_eq!(written, 3, "{file}");
        if let Some(status) = tests {
            Report::new("vitest", "unit", ".")
                .tested(&project)
                .test(&project, "src/greeting.test.ts", "greets by name", status)
                .write(&project);
        }
        if matches!(state, "1-current" | "6-reviewed") {
            approve(&project, "greeting", NAME);
        }
        let mut commands = Vec::new();
        for run in runs.split("$ ") {
            let (command, output) = run.split_once('\n').unwrap();
            let args: Vec<_> = command.split(' ').skip(1).collect();
            assert_lines(output, &project, &project.run(&args));
            commands.push(command);
        }
        let all = ["specknit trace", "specknit verify", "specknit gate"];
        assert_eq!(commands, all, "{file}");
    }
}

fn content(file: &str) -> PathBuf {
    Path::new(ROOT).join("site/src/content").join(file)
}

/// Like `assert_printed`, for text and errors, with paths from the root of the
/// project.
#[track_caller]
fn assert_lines(shown: &str, project: &Sandbox, result: &CliResult) {
    let root = real(project.path()).display().to_string() + "/";
    let output = format!("{}{}", result.stdout(), result.stderr()).replace(&root, "");
    let mut printed = output.lines();
    let mut last = "";
    for line in shown.lines().filter(|line| !line.is_empty()) {
        assert!(
            printed.any(|other| other == line),
            "specknit does not print this line, or not in this order: {line}\n{result}"
        );
        last = line;
    }
    assert!(!last.is_empty());
    // What the page takes for the result.
    let first = shown.lines().next().unwrap();
    let good = last == "ok" || first.starts_with("PASS");
    assert_eq!(good, result.code() == 0, "{result}");
}

/// Each line that the page shows is in the output, in the same order.
#[track_caller]
fn assert_printed(file: &str, result: &CliResult) -> String {
    let shown = std::fs::read_to_string(content(file)).unwrap();
    let mut printed = result.stdout().lines();
    let mut compared = 0;
    for line in shown.lines().filter(|line| !line.is_empty()) {
        assert!(
            printed.any(|other| other == line),
            "specknit does not print this line, or not in this order: {line}\n{result}"
        );
        compared += 1;
    }
    assert!(compared > 3, "{shown}");
    shown
}

// [test:site/fr-021#1]
#[test]
fn the_promise_is_the_same_everywhere() {
    let read = |file: &str| std::fs::read_to_string(Path::new(ROOT).join(file)).unwrap();
    let page = read("site/src/content/hero.ts");
    // The value of a line such as `sentence: '...',`
    let text = |name: &str| {
        let line = page.lines().find(|line| line.contains(name)).unwrap();
        let parts: Vec<_> = line.split('\'').skip(1).step_by(2).collect();
        parts.join(" ")
    };
    let (category, title, sentence) = (text("category = "), text("title: "), text("sentence: "));
    for text in [&category, &title, &sentence] {
        assert!(text.len() > 30, "{text}");
    }
    for file in ["README.md", "npm/launcher/README.md"] {
        let readme = read(file);
        let start = format!("**{title}**\n\n{sentence}\n");
        assert!(readme.contains(&start), "{file} has no\n{start}");
        assert!(readme.contains(&category), "{file} has no {category}");
    }
    assert!(page.contains("description: `${category}"));
    assert_eq!(env!("CARGO_PKG_DESCRIPTION"), category);
    let help = Sandbox::new().run(&["--help"]);
    assert_eq!(help.stdout().lines().next(), Some(category.as_str()));
    let package = read("npm/build.mjs");
    assert!(package.contains(&format!("description: '{category}'")));
}

// [test:site/fr-013#1]
#[test]
fn samples_on_the_page_are_no_items() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_specknit"))
        .args(["trace", "--json"])
        .current_dir(ROOT)
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let items = report["items"].as_array().unwrap();
    let ids: Vec<_> = items
        .iter()
        .map(|item| item["id"].as_str().unwrap())
        .collect();
    // The site is not hidden from the trace, or this would prove nothing.
    assert!(ids.contains(&"impl:site/fr-003#2"), "{ids:?}");
    // flashtrace reads the page. The sample is in its markup and not in a
    // comment, so it is no item.
    let page = std::fs::read_to_string(Path::new(ROOT).join("site/src/components/Thread.astro"));
    assert!(page.unwrap().contains("impl:greeting/fr-001#1"));
    for id in ids {
        assert!(!id.contains(":greeting/"), "{id} is a sample");
    }
}
