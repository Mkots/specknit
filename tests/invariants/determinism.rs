//! The same input gives the same result.

use crate::common::example::{commit, edit, git};
use crate::common::workspace::{affected, workspace};
use crate::common::{CliResult, Sandbox};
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
