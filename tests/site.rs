//! The website in `site/` against specknit itself. What needs a browser is
//! tested in `site/tests/`.

mod common;

use std::path::Path;

use common::example::example;
use common::{CliResult, Sandbox};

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

/// Each line that the page shows is in the output, in the same order.
#[track_caller]
fn assert_printed(file: &str, result: &CliResult) -> String {
    let shown =
        std::fs::read_to_string(Path::new(ROOT).join("site/src/content").join(file)).unwrap();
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
    // The page has the sample, and the trace does not.
    let page = std::fs::read_to_string(Path::new(ROOT).join("site/src/components/Thread.astro"));
    assert!(page.unwrap().contains("impl:greeting/fr-001#1"));
    for id in ids {
        assert!(!id.contains(":greeting/"), "{id} is a sample");
    }
}
