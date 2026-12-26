//! Another CI runner comes to the same result.

use serde_json::Value;

use crate::common::Sandbox;
use crate::common::example::{commit, git};
use crate::common::workspace::PACKAGES;
use crate::support::{COMMANDS, broken};

/// The reports are about the commit, and older than every file of a checkout.
fn tested(project: &Sandbox) {
    commit(project);
    let head = git(project, &["rev-parse", "HEAD"]);
    for package in PACKAGES {
        let file = format!(".specknit/results/{package}.json");
        let mut report: Value = serde_json::from_str(&project.read(&file)).unwrap();
        report["commit"] = head.stdout().trim().into();
        report["startedAt"] = "2020-01-01T00:00:00Z".into();
        project.write(file, report.to_string());
    }
}

#[test]
fn a_checkout_somewhere_else_gives_the_same_output() {
    let project = broken();
    tested(&project);
    let other = Sandbox::new();
    let source = project.path().to_str().unwrap();
    let place = "another place/with spaces/shop";
    let clone = ["clone", "--quiet", "--branch", "work", source, place];
    git(&other, &clone);
    let run_git = |args: &[&str]| git(&other, &[&["-C", place], args].concat());
    run_git(&["branch", "main", "origin/main"]);
    for package in PACKAGES {
        let file = format!(".specknit/results/{package}.json");
        other.write(format!("{place}/{file}"), project.read(&file));
    }

    let here = [("TZ", "UTC"), ("LC_ALL", "C")];
    let there = [
        ("TZ", "Pacific/Kiritimati"),
        ("LC_ALL", "tr_TR.UTF-8"),
        ("LANG", "tr_TR.UTF-8"),
        ("HOME", "/nonexistent"),
        ("COLUMNS", "20"),
        ("CI", "true"),
    ];
    let checkout = other.path().join(place);
    let checkout = checkout.to_str().unwrap();
    for args in COMMANDS {
        let first = project.run_with_env(args, &here);
        let second = other.run_in_with_env(place, args, &there);
        assert_eq!(second.code(), first.code(), "{first}\n{second}");
        assert_eq!(
            second.stdout().replace(checkout, ""),
            first.stdout().replace(source, ""),
            "{args:?}"
        );
    }
    // The tests did run for this commit, and the defects are those of the project.
    let verify = project.run(&["verify", "--json"]).json();
    assert!(!verify.to_string().contains("older than"), "{verify:#}");
}
