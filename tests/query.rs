//! `specknit query`: requirements by ID, feature and file, and walks.

mod common;

use common::{CliResult, Sandbox, dependency_case, field, tag};
use serde_json::{Value, json};

const PERMISSIONS: &str = "req:permissions/fr-003#1";
const INVOICES: &str = "req:billing/fr-007#1";
const RECEIPTS: &str = "req:billing/fr-008#1";

#[track_caller]
fn query(project: &Sandbox, args: &[&str]) -> Value {
    let args = [&["query", "--json"], args].concat();
    project.run(&args).assert_code(0).json()
}

#[track_caller]
fn assert_refused(result: &CliResult, message: &str) {
    assert!(result.assert_code(2).stderr().contains(message), "{result}");
}

// [test:query/fr-001#1]
mod a_name {
    use super::*;

    #[test]
    fn finds_an_item_or_a_feature() {
        let project = dependency_case("forwarded");
        for name in [
            "permissions/fr-003",
            "permissions/fr-003#1",
            "permissions/fr-003#x",
            "req:permissions/fr-003",
        ] {
            let report = query(&project, &[name]);
            assert_eq!(field(&report["requirements"], "id"), [PERMISSIONS]);
            assert_eq!(report["subject"]["kind"], "item");
        }
        let report = query(&project, &["dsn:permissions/fr-003"]);
        let ids = field(&report["requirements"], "id");
        assert_eq!(ids, ["dsn:permissions/fr-003#1"]);
        for args in [
            &["billing"][..],
            &["003-billing"],
            &["specs/003-billing"],
            &["--feature", "billing"],
        ] {
            let report = query(&project, args);
            assert_eq!(field(&report["requirements"], "id"), [INVOICES, RECEIPTS]);
            let subject = json!({"kind": "feature", "name": "billing"});
            assert_eq!(report["subject"], subject);
        }
    }

    #[test]
    fn with_a_mistake_only_gets_suggestions() {
        let project = dependency_case("current");
        for (name, hint) in [
            ("auth/fr-01", "did you mean req:auth/fr-001#2?"),
            ("Auth/FR-001", "did you mean req:auth/fr-001#2?"),
            ("req:auht/fr-001", "did you mean req:auth/fr-001#2?"),
            ("auth/fr-001#7", "the project has req:auth/fr-001#2"),
            ("auth/fr-001#", "the project has req:auth/fr-001#2"),
            // and not the feature of the last part
            ("billing/auth", "nothing is defined as"),
            ("nonsense", "nothing is defined as"),
        ] {
            assert_refused(&project.run(&["query", name]), hint);
        }
        let result = project.run(&["query", "--feature", "nonsense"]);
        assert_refused(&result, "003-billing");
    }

    #[test]
    fn for_several_things_is_refused() {
        let project = Sandbox::new();
        project.write(
            "spec.md",
            "`dsn:a/x#1`\n\nA.\n\n`arch:a/x#1`\n\nB.\n\n`req:a#1`\n\nC.\n",
        );
        assert_refused(&project.run(&["query", "a/x"]), "dsn:a/x#1, arch:a/x#1");
        assert_refused(&project.run(&["query", "a"]), "an ID and a feature");
        assert_eq!(query(&project, &["req:a"])["subject"]["kind"], "item");
    }
}

// [test:query/fr-002#1]
#[test]
fn everything_about_a_requirement_is_shown() {
    let project = dependency_case("forwarded");
    project.write("src/permissions.rs", tag("impl:permissions/fr-003#2"));
    let result = project.run(&["query", "permissions/fr-003"]);
    let text = result.assert_code(0).stdout();
    for part in [
        "req:permissions/fr-003#1 \"FR-003: Roles\"  specs/002-permissions/spec.md:5",
        "    System MUST derive the roles from the session.",
        "dsn:permissions/fr-003#1 \"Role table\"  specs/002-permissions/plan.md:5",
        "impl:permissions/fr-003#2  src/permissions.rs:1  made for another revision",
        "test:permissions/fr-003#1  tests/permissions.rs:1\n",
        "Relies on\n    • dsn:permissions/fr-003#1 needs req:auth/fr-001#*",
        "Is needed by\n    • req:billing/fr-007#1 needs req:permissions/fr-003#*",
    ] {
        assert!(text.contains(part), "{part} is missing\n{result}");
    }
    project.write("src/permissions.rs", "");
    let result = project.run(&["query", "permissions/fr-003"]);
    let part = "Missing\n    • impl:permissions/fr-003#1";
    assert!(result.stdout().contains(part), "{result}");
}

// [test:query/fr-003#1]
mod a_file {
    use super::*;

    #[test]
    fn leads_to_the_requirements_of_all_features() {
        let project = dependency_case("forwarded");
        let tags = tag("impl:permissions/fr-003#1") + &tag("impl:auth/fr-001#2");
        project.write("src/shared.rs", tags + &tag("impl:auth/unknown#1"));
        project.write("src/permissions.rs", "");
        project.write("src/auth.rs", "");
        // the path starts here, or else in the root
        for (dir, file) in [
            ("", "src/shared.rs"),
            ("src", "shared.rs"),
            ("src", "src/shared.rs"),
        ] {
            let args = ["query", "--json", "--file", file];
            project.write(".specify/x", "");
            let report = project.run_in(dir, &args).assert_code(0).json();
            // the design item is a part of the requirement
            let ids = field(&report["requirements"], "id");
            assert_eq!(ids, ["req:auth/fr-001#2", PERMISSIONS]);
            assert_eq!(report["file"]["tags"], 3);
            let unlinked = field(&report["file"]["unlinked_tags"], "id");
            assert_eq!(unlinked, ["impl:auth/unknown#1"]);
        }
        let report = query(&project, &["--file", "specs/003-billing/spec.md"]);
        assert_eq!(field(&report["requirements"], "id"), [INVOICES, RECEIPTS]);
    }

    #[test]
    fn without_requirements_says_why() {
        let project = dependency_case("current");
        project.write("src/other.rs", "fn main() {}\n");
        project.write("notes.xyz", "");
        project.write(".ignore", "/target\n");
        project.write("target/x.rs", "");
        for (file, reason) in [
            ("src/other.rs", "it has no tags"),
            ("notes.xyz", "does not read files of this type"),
            ("target/x.rs", "it is ignored"),
        ] {
            let result = project.run(&["query", "--file", file]);
            assert!(result.assert_code(0).stdout().contains(reason), "{result}");
        }
        let result = project.run(&["query", "--file", "src/auht.rs"]);
        assert_refused(&result, "did you mean src/auth.rs?");
        let result = project.run(&["query", "--file", "/etc/passwd"]);
        assert_refused(&result, "outside of the project");
    }
}

// [test:query/fr-004#1]
mod a_walk {
    use super::*;

    fn walk(project: &Sandbox, id: &str, direction: &str, depth: Option<&str>) -> Value {
        let option = format!("--{direction}");
        let mut args = vec![id, option.as_str()];
        args.extend(depth.into_iter().flat_map(|depth| ["--depth", depth]));
        query(project, &args)[direction].take()
    }

    /// Items with their distance.
    fn reached(walk: &Value) -> Vec<(&str, u64)> {
        let depths = walk["nodes"].as_array().unwrap().iter();
        let depths = depths.map(|node| node["depth"].as_u64().unwrap());
        field(&walk["nodes"], "id")
            .into_iter()
            .zip(depths)
            .collect()
    }

    #[test]
    fn is_limited_and_says_so() {
        let project = dependency_case("current");
        let auth = ("req:auth/fr-001#2", 0);
        let near = [auth, (RECEIPTS, 1), (PERMISSIONS, 1)];
        let one = walk(&project, "auth/fr-001", "downstream", Some("1"));
        assert_eq!(reached(&one), near);
        assert_eq!(one["truncated"], true);
        for depth in [Some("2"), None] {
            let all = walk(&project, "auth/fr-001", "downstream", depth);
            assert_eq!(reached(&all), [&near[..], &[(INVOICES, 2)]].concat());
            assert_eq!(all["truncated"], false);
            assert_eq!(all["edges"].as_array().unwrap().len(), 3);
        }
        let up = walk(&project, "billing/fr-007", "upstream", None);
        let expected = [(INVOICES, 0), (PERMISSIONS, 1), ("req:auth/fr-001#2", 2)];
        assert_eq!(reached(&up), expected);
        // the reference reads as it is written, in both directions
        assert_eq!(field(&up["edges"], "from"), [INVOICES, PERMISSIONS]);
        let result = project.run(&["query", "billing/fr-007", "--upstream", "--depth", "1"]);
        assert!(result.stdout().contains("raise --depth"), "{result}");
        for args in [
            &["query", "auth", "--depth", "1"][..],
            &["query", "auth", "--upstream", "--depth", "0"],
            &["query"],
            &["query", "auth", "--file", "src/auth.rs"],
        ] {
            project.run(args).assert_code(2);
        }
    }

    #[test]
    fn shows_an_item_once_and_every_way_to_it() {
        // d needs b and c, which need a. And a needs e, which needs d.
        let project = Sandbox::new();
        project.write(
            "spec.md",
            "`req:f/a#1`\n\nNeeds: req:f/e#1\n\n`req:f/b#1`\n\nNeeds: req:f/a#1\n\n\
             `req:f/c#1`\n\nNeeds: req:f/a#1\n\n`req:f/d#1`\n\nNeeds: req:f/b#1, req:f/c#1\n\n\
             `req:f/e#1`\n\nNeeds: req:f/d#1\n",
        );
        let down = walk(&project, "f/a", "downstream", None);
        let expected = [
            ("req:f/a#1", 0),
            ("req:f/b#1", 1),
            ("req:f/c#1", 1),
            ("req:f/d#1", 2),
            ("req:f/e#1", 3),
        ];
        assert_eq!(reached(&down), expected);
        assert_eq!(down["edges"].as_array().unwrap().len(), 6);
        let two = walk(&project, "f/a", "downstream", Some("2"));
        assert_eq!(two["edges"].as_array().unwrap().len(), 4);
        assert_eq!(two["truncated"], true);
        // the last step only closes the cycle
        let three = walk(&project, "f/a", "downstream", Some("3"));
        assert_eq!(three["edges"].as_array().unwrap().len(), 6);
        assert_eq!(three["truncated"], false);
    }

    #[test]
    fn ends_at_a_reference_to_nothing() {
        let project = dependency_case("removed");
        let up = walk(&project, "billing/fr-007", "upstream", None);
        assert_eq!(reached(&up), [(INVOICES, 0), (PERMISSIONS, 1)]);
        assert_eq!(up["edges"][1]["resolution"], "missing");
        let up = walk(&project, "billing/fr-007", "upstream", Some("1"));
        assert_eq!(up["edges"].as_array().unwrap().len(), 1);
        assert_eq!(up["truncated"], true);
    }
}

// [test:query/fr-005#1]
#[test]
fn a_diagram_has_the_same_items_and_links() {
    let project = dependency_case("forwarded");
    let spec = "specs/002-permissions/spec.md";
    let text = project.read(spec);
    project.write(
        spec,
        text.replace("FR-003: Roles", "FR-003: \"Roles\"] --> x"),
    );
    let args = ["query", "auth/fr-001", "--downstream", "--mermaid"];
    let result = project.run(&args);
    let expected = "\
flowchart LR
    n0[\"req:auth/fr-001#35;2<br>FR-001: Session\"]
    n1[\"dsn:permissions/fr-003#35;1<br>Role table\"]
    n2[\"req:billing/fr-008#35;1<br>FR-008: Receipts\"]
    n3[\"req:permissions/fr-003#35;1<br>FR-003: #34;Roles#34;#93; --#62; x\"]
    n4[\"req:billing/fr-007#35;1<br>FR-007: Invoices\"]
    n1 -->|\"needs req:auth/fr-001#35;#42;\"| n0
    n4 -->|\"needs req:permissions/fr-003#35;#42;\"| n3
    n2 -->|\"needs req:auth/fr-001#35;2\"| n0
    n3 ==>|\"forwards to dsn:permissions/fr-003#35;1\"| n1
";
    assert_eq!(result.assert_code(0).stdout(), expected);

    let limited = project.run(&[&args[..], &["--depth", "1"]].concat());
    assert!(
        limited.stdout().contains("more beyond depth 1"),
        "{limited}"
    );
    assert!(!limited.stdout().contains("billing/fr-007"), "{limited}");

    let raised = dependency_case("raised").run(&args);
    assert!(raised.stdout().contains("-.->"), "{raised}");
    let removed = dependency_case("removed");
    let result = removed.run(&["query", "billing", "--upstream", "--mermaid"]);
    assert!(result.stdout().contains("<br>does not exist"), "{result}");
    // without a direction there is nothing to draw
    project.run(&["query", "auth", "--mermaid"]).assert_code(2);
}

#[test]
fn a_diagram_keeps_two_definitions_of_an_id_apart() {
    let project = Sandbox::new();
    project.write(
        "spec.md",
        "`req:f/a#1`\n\nNeeds: req:f/b#1\n\n`req:f/a#1`\n\nNeeds: req:f/c#1\n\n\
         `req:f/b#1`\n\nB.\n\n`req:f/c#1`\n\nC.\n",
    );
    let result = project.run(&["query", "f/a", "--upstream", "--mermaid"]);
    let text = result.assert_code(0).stdout();
    let mut arrows = text.lines().filter(|line| line.contains("-->"));
    let ends = |line: &str| {
        let words: Vec<_> = line.split_whitespace().collect();
        (words[0].to_string(), words[words.len() - 1].to_string())
    };
    let first = ends(arrows.next().unwrap());
    let second = ends(arrows.next().unwrap());
    assert_eq!(arrows.next(), None, "{result}");
    assert!(first.0 != second.0 && first.1 != second.1, "{result}");
}
