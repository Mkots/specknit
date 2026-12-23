//! References between requirements, in the cases that `tests/conformance.rs`
//! compares with flashtrace.

mod common;

use common::{Sandbox, dependency_case, field};
use serde_json::{Value, json};

const AUTH: &str = "auth/fr-001";
const PERMISSIONS: &str = "permissions/fr-003";
const INVOICES: &str = "billing/fr-007";
const RECEIPTS: &str = "billing/fr-008";

/// The only requirement with this ID.
#[track_caller]
fn requirement(project: &Sandbox, id: &str) -> Value {
    let report = project.run(&["query", id, "--json"]).assert_code(0).json();
    let found = report["requirements"].as_array().unwrap();
    assert_eq!(found.len(), 1, "{report:#}");
    found[0].clone()
}

/// The only dependency of a requirement.
#[track_caller]
fn dependency(project: &Sandbox, id: &str) -> Value {
    let found = requirement(project, id)["dependencies"].take();
    assert_eq!(found.as_array().unwrap().len(), 1, "{found:#}");
    found[0].clone()
}

// [test:dependencies/fr-001#1]
#[test]
fn a_dependency_keeps_its_code_and_tests_for_itself() {
    let project = dependency_case("current");
    let permissions = requirement(&project, PERMISSIONS);
    assert_eq!(
        field(&permissions["links"], "id"),
        ["impl:permissions/fr-003#1", "test:permissions/fr-003#1"]
    );
    assert_eq!(permissions["missing"], json!([]));

    // the design of another feature is a dependency, that of the own one or
    // of no feature is a part of the requirement
    let project = Sandbox::new();
    project.write(
        "spec.md",
        "`req:a/one#1`\n\nNeeds: dsn:a/own#1, dsn:shared#1, dsn:b/other#1, dsn:b/gone#1\n\n\
         `dsn:a/own#1`\n\nNeeds: impl\n\n`dsn:shared#1`\n\nNeeds: impl\n\n\
         `dsn:b/other#1`\n\nNeeds: impl\n",
    );
    let one = requirement(&project, "a/one");
    let references = |name: &str| {
        let mut found = field(&one[name], "reference");
        found.sort_unstable();
        found
    };
    assert_eq!(
        references("dependencies"),
        ["dsn:b/gone#1", "dsn:b/other#1"]
    );
    assert_eq!(references("design"), ["dsn:a/own#1", "dsn:shared#1"]);
    let missing = &one["missing"];
    assert_eq!(missing, &json!(["impl:a/own#1", "impl:shared#1"]));
}

// [test:dependencies/fr-002#1]
#[test]
fn references_are_those_of_flashtrace() {
    let project = Sandbox::new();
    project.write(
        "spec.md",
        "`req:a/base#2.1`\n\nBase.\n\n`req:a/base#1`\n\nAn older one.\n\n\
         `req:b/all#1`\n\nNeeds:\n- req:a/base\n- req:a/base#2.x\n- `req:a/base#2.1.0`\n\n\
         `req:b/list#1`\n\nNeeds: req:a/base#*, req:a/base#7\n",
    );
    let trace = project.run(&["trace", "--json"]).json();
    for id in ["b/all", "b/list"] {
        let ours = requirement(&project, id);
        let items = trace["items"].as_array().unwrap().iter();
        let theirs = items.filter(|item| item["id"] == format!("req:{id}#1"));
        let mut expected = Vec::new();
        for need in theirs.flat_map(|item| item["needs"].as_array().unwrap()) {
            for to in need["resolvedTo"].as_array().unwrap() {
                expected.push((need["ref"].clone(), to.clone()));
            }
        }
        let edges = ours["dependencies"].as_array().unwrap().iter();
        let matched = edges.filter(|edge| edge["resolution"] == "matched");
        let mut found: Vec<_> = matched
            .map(|edge| (edge["reference"].clone(), edge["to"]["id"].clone()))
            .collect();
        for list in [&mut expected, &mut found] {
            list.sort_by_key(|(reference, to)| format!("{reference} {to}"));
        }
        assert_eq!(found, expected, "{ours:#}");
    }
    // no revision takes over that of the consumer
    let all = requirement(&project, "b/all");
    assert_eq!(all["dependencies"][0]["reference"], "req:a/base#1");
    assert_eq!(all["dependencies"][0]["line"], 12);
}

// [test:dependencies/fr-003#1]
mod a_reference {
    use super::*;

    #[test]
    fn matches_with_a_wildcard_and_with_a_pin() {
        let project = dependency_case("current");
        for (id, reference, line) in [
            (PERMISSIONS, "req:auth/fr-001#*", 9),
            (RECEIPTS, "req:auth/fr-001#2", 17),
        ] {
            let found = dependency(&project, id);
            assert_eq!(found["reference"], reference);
            assert_eq!(found["resolution"], "matched");
            assert_eq!(found["to"]["id"], "req:auth/fr-001#2");
            assert_eq!(found["to"]["deep_covered"], true);
            assert_eq!(found["line"], line);
        }
    }

    #[test]
    fn with_a_pin_does_not_follow_a_new_revision() {
        let project = dependency_case("raised");
        let found = dependency(&project, PERMISSIONS);
        assert_eq!(found["resolution"], "matched");
        assert_eq!(found["to"]["id"], "req:auth/fr-001#3");
        let found = dependency(&project, RECEIPTS);
        assert_eq!(found["resolution"], "revision-mismatch");
        assert_eq!(found["reference"], "req:auth/fr-001#2");
        assert_eq!(found["available_revisions"], json!(["3"]));
        let result = project.run(&["query", RECEIPTS]);
        let text = "revision mismatch, requested #2, available #3";
        assert!(result.stdout().contains(text), "{result}");
    }

    #[test]
    fn breaks_in_both_forms_without_a_target() {
        let project = dependency_case("removed");
        for id in [PERMISSIONS, RECEIPTS] {
            let found = dependency(&project, id);
            assert_eq!(found["resolution"], "missing");
            assert_eq!(found["to"], json!(null));
        }
        let result = project.run(&["query", RECEIPTS]);
        assert!(result.stdout().contains("does not exist"), "{result}");
    }

    #[test]
    fn can_match_an_item_with_incomplete_coverage() {
        let project = dependency_case("untested");
        for id in [PERMISSIONS, RECEIPTS] {
            let found = dependency(&project, id);
            assert_eq!(found["resolution"], "matched");
            assert_eq!(found["to"]["deep_covered"], false);
            let result = project.run(&["query", id]);
            let text = "matches req:auth/fr-001#2, whose own coverage is incomplete";
            assert!(result.stdout().contains(text), "{result}");
        }
        // the consumer itself has everything
        assert_eq!(requirement(&project, RECEIPTS)["status"], "shallow-covered");
    }
}

// [test:dependencies/fr-004#1]
mod with_a_forwarding {
    use super::*;

    #[test]
    fn the_design_item_has_the_dependency() {
        let project = dependency_case("forwarded");
        let permissions = requirement(&project, PERMISSIONS);
        let design = &permissions["design"][0];
        assert_eq!(design["relation"], "forward");
        assert_eq!(design["to"]["id"], "dsn:permissions/fr-003#1");
        assert_eq!(
            (&design["file"], &design["line"]),
            (&json!("specs/002-permissions/plan.md"), &json!(11))
        );
        // the need in the spec asks for revision 1 and has no effect
        let found = dependency(&project, PERMISSIONS);
        assert_eq!(found["from"], "dsn:permissions/fr-003#1");
        assert_eq!(found["reference"], "req:auth/fr-001#*");
        assert_eq!(found["resolution"], "matched");
        let dependents = requirement(&project, AUTH)["dependents"].take();
        let from = field(&dependents, "from");
        assert_eq!(from, ["dsn:permissions/fr-003#1", "req:billing/fr-008#1"]);
        // the way through the design does not count as a step
        let args = ["query", AUTH, "--downstream", "--depth", "1", "--json"];
        let walk = project.run(&args).json()["downstream"].take();
        assert_eq!(
            field(&walk["nodes"], "id"),
            [
                "req:auth/fr-001#2",
                "dsn:permissions/fr-003#1",
                "req:billing/fr-008#1",
                "req:permissions/fr-003#1",
            ]
        );
        assert_eq!(walk["edges"][0]["relation"], "dependency");
        assert_eq!(walk["edges"][2]["relation"], "forward");
    }

    #[test]
    fn for_an_older_revision_the_own_needs_count() {
        let project = dependency_case("forwarded");
        let spec = "specs/002-permissions/spec.md";
        let text = project.read(spec);
        project.write(spec, text.replace("fr-003#1", "fr-003#2"));
        let found = dependency(&project, PERMISSIONS);
        assert_eq!(found["from"], "req:permissions/fr-003#2");
        assert_eq!(found["resolution"], "revision-mismatch");
    }
}

// [test:dependencies/fr-005#1]
#[test]
fn both_ends_know_the_reference() {
    let project = dependency_case("current");
    let auth = requirement(&project, AUTH);
    let from = field(&auth["dependents"], "from");
    assert_eq!(from, ["req:billing/fr-008#1", "req:permissions/fr-003#1"]);
    let permissions = requirement(&project, PERMISSIONS);
    assert_eq!(permissions["dependencies"][0], auth["dependents"][1]);
    let from = field(&permissions["dependents"], "from");
    assert_eq!(from, ["req:billing/fr-007#1"]);
    assert_eq!(requirement(&project, INVOICES)["dependents"], json!([]));
}
