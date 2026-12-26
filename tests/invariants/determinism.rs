//! The same input gives the same result.

use crate::common::example::{commit, edit, git};
use crate::common::report::Report;
use crate::common::workspace::{affected, workspace};
use crate::common::{CliResult, Sandbox, tag};
use crate::support::{COMMANDS, broken, codes, copy, files};

/// The output without the place of the project, which some commands name.
fn output(project: &Sandbox, result: &CliResult) -> String {
    let place = project.path().to_str().unwrap();
    format!("{}{}", result.stdout(), result.stderr()).replace(place, "")
}

#[test]
fn another_run_and_another_order_of_the_files_change_nothing() {
    let project = broken();
    let report = affected(&project);
    let found = codes(&report);
    for code in [
        "trace.uncovered-need",
        "review.stale",
        "edges.missing",
        "edges.outdated",
    ] {
        assert!(found.contains(&code), "{code} is not in {found:?}");
    }
    let mut names = files(&project, ".");
    let forwards = copy(&project, names.iter());
    names.reverse();
    let backwards = copy(&project, names.iter());
    for args in COMMANDS {
        let first = forwards.run(args);
        let expected = output(&forwards, &first);
        assert!(!expected.is_empty(), "{first}");
        for project in [&forwards, &backwards] {
            let again = project.run(args);
            assert_eq!(again.code(), first.code(), "{again}");
            assert_eq!(output(project, &again), expected, "{args:?}");
        }
    }
}

/// Issue 174: which of two tests with one tag comes first is chance.
#[test]
fn the_names_of_the_files_do_not_decide() {
    let answers = ["a.test.ts", "z.test.ts"].map(|file| {
        let project = workspace();
        let test = tag("test:lone/fr-001#1") + "test('other', () => {});\n";
        project.write(
            format!("packages/lone/{file}"),
            format!("import {{ test }} from 'vitest';\n{test}"),
        );
        Report::new("vitest", "lone", "packages/lone")
            .test(&project, "lone.test.ts", "lone", "passed")
            .test(&project, file, "other", "failed")
            .write(&project);
        let feature = ["--feature", "lone", "--json"];
        let scenarios = project.run(&[&["scenarios"], &feature[..]].concat());
        let edges = project.run(&[&["edges"], &feature[..]].concat()).json();
        let gate = project.run(&["gate", "--json"]);
        let mut found: Vec<String> = codes(&gate.json())
            .iter()
            .map(ToString::to_string)
            .collect();
        found.sort();
        let evidence = scenarios.json()["scenarios"][0]["evidence"].clone();
        assert_eq!(evidence, "open", "{file}");
        let of_edges = edges["cases"][0]["scenario"]["evidence"].clone();
        (scenarios.code(), evidence, of_edges, gate.code(), found)
    });
    assert_eq!(answers[0], answers[1]);
}

/// The base is unpacked into a directory with a new name each time.
#[test]
fn a_broken_base_is_described_in_the_same_words() {
    let project = workspace();
    let manifest = "packages/cart/package.json";
    edit(&project, manifest, "{\"name\"", "\"name\"");
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    edit(&project, manifest, "\"name\"", "{\"name\"");
    let report = affected(&project);
    let reason = report["scope"]["fallback"][0].as_str().unwrap();
    assert!(
        reason.starts_with("the base cannot be compared: main:packages/cart/package.json: "),
        "{reason}"
    );
    assert_eq!(affected(&project), report);
    let plan = || project.run(&["tests", "--base", "main"]);
    assert_eq!(plan().assert_code(2).stderr(), plan().stderr());
}
