//! In which projects of its runner a linked test has to pass.

mod common;

use common::report::Report;
use common::{Sandbox, tag};
use serde_json::{Value, json};

const FILE: &str = "e2e/shop.spec.ts";
const COVERAGE: &str = "coverage = \"all-applicable-projects\"\n";

/// `pays` and `cancels` belong to the feature `shop`, `greets` to `home`.
/// `settings` follow the entry of the report.
fn project(settings: &str) -> Sandbox {
    let project = Sandbox::initialized();
    project.write(
        "specs/001-shop/spec.md",
        "# Feature Specification: Shop\n\n\
         `req:shop/fr-001#1`\n\nPay.\n\nNeeds: test\n\n\
         `req:shop/fr-002#1`\n\nCancel.\n\nNeeds: test\n",
    );
    project.write(
        "specs/002-home/spec.md",
        "# Feature Specification: Home\n\n`req:home/fr-001#1`\n\nGreet.\n\nNeeds: test\n",
    );
    let tests = [
        ("test:shop/fr-001#1", "pays"),
        ("test:shop/fr-002#1", "cancels"),
        ("test:home/fr-001#1", "greets"),
    ];
    let tests = tests.map(|(id, title)| format!("{}test('{title}', () => {{}});\n", tag(id)));
    project.write(FILE, tests.concat());
    configure(&project, settings);
    project
}

fn configure(project: &Sandbox, settings: &str) {
    let entry = "[[verify.reports]]\nrunner = \"specknit\"\nsource = \"e2e\"\n\
                 projects = [\"desktop\", \"phone\"]\n";
    project.write("specknit.toml", format!("{entry}{settings}"));
}

/// Everything passed on the desktop, and on the phone the tests with a status.
fn run(project: &Sandbox, phone: &[(&str, &str)]) {
    let mut report = Report::new("playwright", "e2e", ".");
    for title in ["pays", "cancels", "greets"] {
        report = report.test_in(project, FILE, title, "desktop", "passed");
    }
    for (title, status) in phone {
        report = report.test_in(project, FILE, title, "phone", status);
    }
    report.write(project);
}

/// The unverified tags, each with the tests that did not pass.
fn gaps(project: &Sandbox) -> Vec<String> {
    let result = project.run(&["verify", "--json"]);
    let report = result.json();
    let gaps: Vec<String> = array(&report["tags"])
        .filter(|tag| tag["verified"] == false)
        .flat_map(|tag| {
            let id = tag["id"].as_str().unwrap();
            let tests = array(&tag["tests"]).filter(|test| test["status"] != "passed");
            tests.map(move |test| {
                format!(
                    "{id} [{}] {}",
                    text(&test["context"]),
                    text(&test["status"])
                )
            })
        })
        .collect();
    result.assert_code(i32::from(!gaps.is_empty()));
    gaps
}

fn array(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn scenarios(project: &Sandbox, rows: &str) {
    let head = "| Scenario | Applies | Requirement | Tests | Projects | Reason |\n\
                |---|---|---|---|---|---|\n";
    project.write("specs/001-shop/scenarios.md", format!("{head}{rows}"));
}

// [test:reporters/fr-020#1]
mod with_coverage {
    use super::*;

    #[test]
    fn a_missing_project_is_a_defect_that_names_it() {
        let project = project(COVERAGE);
        run(&project, &[("pays", "passed"), ("greets", "passed")]);
        assert_eq!(gaps(&project), ["test:shop/fr-002#1 [phone] not-run"]);
        let shown = project.run(&["verify"]).assert_code(1).stdout().to_string();
        assert!(shown.contains("cancels [phone]: did not run"), "{shown}");

        let gate = project.run(&["gate", "--json"]).assert_code(1).json();
        let finding = array(&gate["findings"]).find(|finding| finding["code"] == "tests.no_result");
        let notes = finding.unwrap()["notes"].to_string();
        assert!(notes.contains("cancels [phone]: did not run"), "{notes}");
    }

    #[test]
    fn a_test_does_not_stand_in_for_another_one_with_its_name() {
        let project = project(COVERAGE);
        project.write(
            "specs/001-shop/spec.md",
            "# Feature Specification: Shop\n\n`req:shop/fr-001#1`\n\nPay.\n\nNeeds: test\n",
        );
        std::fs::remove_dir_all(project.path().join("specs/002-home")).unwrap();
        let suite = "test.describe('shop', () => {\n  test('pays', () => {});\n  test('pays', () => {});\n});\n";
        project.write(FILE, tag("test:shop/fr-001#1") + suite);
        let mut report = Report::new("playwright", "e2e", ".");
        for (line, context) in [(3, "desktop"), (4, "desktop"), (3, "phone")] {
            report = report.test_in(&project, FILE, "pays", context, "passed");
            let test = report.value["tests"].as_array_mut().unwrap().last_mut();
            let test = test.unwrap();
            test["line"] = line.into();
            test["suite"] = json!(["shop"]);
            test["suiteLocations"] = json!([{ "line": 2, "column": 6 }]);
        }
        report.write(&project);
        assert_eq!(gaps(&project), ["test:shop/fr-001#1 [phone] not-run"]);
    }

    #[test]
    fn each_test_of_a_suite_needs_every_project() {
        let project = project(COVERAGE);
        let suite = format!(
            "{}test.describe('shop', () => {{\n  test('pays', () => {{}});\n  test('cancels', () => {{}});\n}});\n{}test('greets', () => {{}});\n",
            tag("test:shop/fr-001#1"),
            tag("test:home/fr-001#1"),
        );
        project.write(FILE, suite);
        project.write(
            "specs/001-shop/spec.md",
            "# Feature Specification: Shop\n\n`req:shop/fr-001#1`\n\nPay.\n\nNeeds: test\n",
        );
        run(&project, &[("pays", "passed"), ("greets", "passed")]);
        // the helper knows no suites, so add them
        let mut report: Value =
            serde_json::from_str(&project.read(".specknit/results/e2e.json")).unwrap();
        let line = project
            .read(FILE)
            .lines()
            .position(|line| line.contains("describe"))
            .unwrap()
            + 1;
        for test in report["tests"].as_array_mut().unwrap() {
            if test["title"] != "greets" {
                test["suite"] = json!(["shop"]);
                test["suiteLocations"] = json!([{ "line": line, "column": 6 }]);
            }
        }
        project.write(".specknit/results/e2e.json", report.to_string());
        assert_eq!(gaps(&project), ["test:shop/fr-001#1 [phone] not-run"]);
    }

    #[test]
    fn nothing_changes_without_it() {
        let project = project("");
        run(&project, &[("pays", "passed")]);
        assert!(gaps(&project).is_empty());
    }
}

// [test:reporters/fr-021#1]
mod a_project_can_be_left_out {
    use super::*;

    const HOME_ON_DESKTOP: &str = "[[verify.matrix]]\nfeatures = [\"home\"]\n\
                                   projects = [\"desktop\"]\nreason = \"no phone page\"\n";

    #[test]
    fn for_a_feature() {
        let project = project(&format!("{COVERAGE}{HOME_ON_DESKTOP}"));
        run(&project, &[("pays", "passed"), ("cancels", "passed")]);
        assert!(gaps(&project).is_empty());
        let shown = project.run(&["verify"]).assert_code(0).stdout().to_string();
        let reason = "not applicable in phone: no phone page (verify.matrix)";
        assert!(shown.contains(reason), "{shown}");
        project
            .run(&["verify", "--html-report", "report.html"])
            .assert_code(0);
        assert!(project.read("report.html").contains("no phone page"));
        project.run(&["gate"]).assert_code(0);

        let phone = |status| {
            [
                ("pays", "passed"),
                ("cancels", "passed"),
                ("greets", status),
            ]
        };
        run(&project, &phone("skipped"));
        assert!(gaps(&project).is_empty());
        run(&project, &phone("failed"));
        assert_eq!(gaps(&project), ["test:home/fr-001#1 [phone] failed"]);
    }

    #[test]
    fn or_demanded_for_one_feature_only() {
        let matrix =
            "[[verify.matrix]]\nfeatures = [\"shop\"]\nprojects = [\"desktop\", \"phone\"]\n";
        let project = project(matrix);
        run(&project, &[("pays", "passed")]);
        assert_eq!(gaps(&project), ["test:shop/fr-002#1 [phone] not-run"]);
    }

    #[test]
    fn by_scenarios_that_all_say_why() {
        let project = project(COVERAGE);
        run(&project, &[("pays", "passed"), ("greets", "passed")]);
        let gap = ["test:shop/fr-002#1 [phone] not-run"];
        let row = |projects: &str, reason: &str| {
            format!("| Cancel | yes | FR-002 | test:shop/fr-002 | {projects} | {reason} |\n")
        };
        scenarios(&project, &row("desktop", "needs a keyboard"));
        assert!(gaps(&project).is_empty());
        let shown = project.run(&["verify"]).assert_code(0).stdout().to_string();
        let reason = "needs a keyboard (specs/001-shop/scenarios.md:3)";
        assert!(shown.contains(reason), "{shown}");

        for rows in [
            row("desktop", ""),
            row("", "needs a keyboard"),
            row("desktop", "needs a keyboard").replace("yes", "no"),
            row("desktop", "needs a keyboard") + &row("", ""),
        ] {
            scenarios(&project, &rows);
            assert_eq!(gaps(&project), gap, "{rows}");
        }
    }
}

// [test:reporters/fr-022#1]
#[test]
fn a_mistake_in_the_matrix_is_no_verdict() {
    let entry = |features: &str, projects: &str, rest: &str| {
        format!(
            "{COVERAGE}[[verify.matrix]]\nfeatures = [{features}]\nprojects = [{projects}]\n{rest}"
        )
    };
    let both = "\"desktop\", \"phone\"";
    let twice = entry("\"shop\", \"shop\"", both, "");
    let cases = [
        (entry("\"shp\"", both, ""), "the feature `shp`"),
        (
            entry("\"shop\"", "\"fone\"", "reason = \"x\""),
            "the project `fone`",
        ),
        (
            entry("\"shop\"", "\"desktop\"", ""),
            "the project `phone`, which needs a `reason`",
        ),
        (
            entry("\"shop\"", "\"desktop\"", "reason = \" \""),
            "which needs a `reason`",
        ),
        (entry("", both, ""), "needs `features` and `projects`"),
        (twice, "`shop` has two entries"),
    ];
    let project = project("");
    run(&project, &[]);
    for (settings, message) in cases {
        configure(&project, &settings);
        let result = project.run(&["verify"]);
        let shown = result.assert_code(2).stderr().to_string();
        assert!(shown.contains(message), "{settings}\n{shown}");
    }
    project.write(
        "specknit.toml",
        format!("[[verify.reports]]\nrunner = \"specknit\"\n{COVERAGE}"),
    );
    let shown = project.run(&["verify"]).assert_code(2).stderr().to_string();
    assert!(
        shown.contains("specknit.toml:3:") && shown.contains("needs `projects`"),
        "{shown}"
    );
}

// [test:scenarios/fr-005-inherited#3]
#[test]
fn a_scenario_inherits_the_projects_of_the_settings() {
    let project = project(COVERAGE);
    run(&project, &[("pays", "passed"), ("greets", "passed")]);
    let show = |projects: &str, reason: &str| {
        scenarios(
            &project,
            &format!("| Cancel | yes | FR-002 | test:shop/fr-002 | {projects} | {reason} |\n"),
        );
        let args = ["scenarios", "--feature", "shop", "--json"];
        project.run(&args).json()["scenarios"][0].clone()
    };
    let inherited = show("", "");
    assert_eq!(inherited["evidence"], "open", "{inherited:#}");
    let phone = &inherited["projects"][1];
    assert_eq!(
        (text(&phone["name"]), &phone["passed"]),
        ("phone", &json!(false))
    );

    let silent = show("desktop", "");
    assert_eq!(silent["evidence"], "unclear", "{silent:#}");
    assert!(silent["notes"].to_string().contains("leaves out phone"));
    assert_eq!(show("desktop", "needs a keyboard")["evidence"], "passed");
}
