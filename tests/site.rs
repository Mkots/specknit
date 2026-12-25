//! The website in `site/` against specknit itself. What needs a browser is
//! tested in `site/tests/`.

mod common;

use std::path::Path;

use common::example::example;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const SPEC: &str = "specs/001-greeting/spec.md";

// [test:site/fr-003#1]
#[test]
fn the_terminal_shows_what_specknit_prints() {
    let shown =
        std::fs::read_to_string(Path::new(ROOT).join("site/src/content/trace.txt")).unwrap();
    let project = example();
    let spec = project.read(SPEC);
    let raised = spec.replace("`req:greeting/fr-001#1`", "`req:greeting/fr-001#2`");
    assert_ne!(spec, raised, "{SPEC} has no FR-001 at revision 1");
    project.write(SPEC, raised);

    let result = project.run(&["trace"]);
    result.assert_code(1);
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
    assert!(shown.contains("revision mismatch"), "{shown}");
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
    let on_the_page: Vec<_> = items
        .iter()
        .filter(|item| {
            item["location"]["file"]
                .as_str()
                .unwrap()
                .starts_with("site/")
        })
        .map(|item| item["id"].as_str().unwrap())
        .collect();
    // The site is not hidden from the trace, or this would prove nothing.
    assert!(
        on_the_page.contains(&"impl:site/fr-003#1"),
        "{on_the_page:?}"
    );
    for id in on_the_page {
        let name = id.split_once(':').unwrap().1;
        assert!(name.starts_with("site/"), "{id} is a sample");
    }
}
