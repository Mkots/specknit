//! `specknit matrix`: one row for each requirement.

mod common;

use common::{Sandbox, field, tag};
use minisign::{KeyAlgorithm, KeyPair};
use serde_json::{Value, json};

const RESULTS: &str = "target/nextest/default/junit.xml";

/// A Cargo package with a requirement that has code and a test.
fn project() -> Sandbox {
    let project = Sandbox::new();
    project.write(
        "Cargo.toml",
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    project.write(
        "specs/001-app/spec.md",
        "#### FR-001: <b>Start</b>\n\n`req:app/fr-001#1`\n\nStart.\n\nNeeds: impl, test\n",
    );
    project.write("src/lib.rs", tag("impl:app/fr-001#1"));
    let test = tag("test:app/fr-001#1") + "#[test]\nfn works() {}\n";
    project.write("tests/it.rs", test);
    results(&project, "2999-01-01", "");
    project
}

fn results(project: &Sandbox, day: &str, content: &str) {
    project.write(
        RESULTS,
        format!(
            "<testsuites timestamp=\"{day}T00:00:00Z\"><testsuite name=\"app::it\">\
             <testcase name=\"works\">{content}</testcase></testsuite></testsuites>"
        ),
    );
}

#[track_caller]
fn rows(project: &Sandbox, args: &[&str]) -> Vec<Value> {
    let result = project.run(&[&["matrix", "--json"], args].concat());
    let report = result.assert_code(0).json();
    report["rows"].as_array().unwrap().clone()
}

/// The only row.
#[track_caller]
fn row(project: &Sandbox) -> Value {
    let rows = rows(project, &[]);
    assert_eq!(rows.len(), 1, "{rows:#?}");
    rows[0].clone()
}

fn raise(project: &Sandbox) {
    let spec = "specs/001-app/spec.md";
    project.write(spec, project.read(spec).replace("fr-001#1", "fr-001#2"));
}

// [test:matrix/fr-001#1]
#[test]
fn there_is_a_row_for_each_requirement() {
    let project = project();
    project.write(
        "specs/001-app/plan.md",
        "`dsn:app/fr-001#1`\n\nHow.\n\nNeeds: impl, test\n\n\
         `[req:app/fr-001#1 --> dsn:app/fr-001#1]`\n\n`dsn:app/alone#1`\n\nAlone.\n",
    );
    project.write("specs/002-other/spec.md", "`req:other/a#3`\n\nOther.\n");
    let ids = |rows: &[Value]| field(&json!(rows), "id").join(" ");
    let all = rows(&project, &[]);
    assert_eq!(ids(&all), "dsn:app/alone#1 req:app/fr-001#1 req:other/a#3");
    assert_eq!(all[2]["revision"], "3");
    let design = &all[1]["design_items"][0]["to"]["id"];
    assert_eq!(design, "dsn:app/fr-001#1");
    assert_eq!(all[1]["design"], "linked");
    assert_eq!(all[1]["gaps"], json!([]));
    let other = rows(&project, &["--feature", "other"]);
    assert_eq!(ids(&other), "req:other/a#3");
    project.run(&["matrix", "--feature", "x"]).assert_code(2);
}

// [test:matrix/fr-002#1]
mod links {
    use super::*;

    #[test]
    fn are_linked_missing_or_not_needed() {
        let project = project();
        let complete = row(&project);
        assert_eq!(complete["design"], "not-needed");
        assert_eq!(complete["implementation"], "linked");
        assert_eq!(complete["tests"], "linked");
        assert_eq!(complete["gaps"], json!([]));
        project.write("src/lib.rs", "");
        project.write("tests/it.rs", "");
        let bare = row(&project);
        assert_eq!(bare["results"], "no-test");
        let gaps = json!(["missing-implementation", "missing-test"]);
        assert_eq!(bare["gaps"], gaps);
    }

    #[test]
    fn can_be_missing_and_outdated_at_once() {
        let project = project();
        let spec = "specs/001-app/spec.md";
        let needs = "impl, test, impl:app/other, test:app/other";
        project.write(spec, project.read(spec).replace("impl, test", needs));
        raise(&project);
        let row = row(&project);
        assert_eq!(row["implementation"], "missing");
        assert_eq!(row["tests"], "missing");
        let gaps = json!([
            "missing-implementation",
            "outdated-implementation",
            "missing-test",
            "outdated-test",
        ]);
        assert_eq!(row["gaps"], gaps);
    }

    #[test]
    fn without_the_design_are_unknown() {
        let project = project();
        project.write(
            "specs/001-app/plan.md",
            "`[req:app/fr-001#1 --> dsn:app/gone#1]`\n",
        );
        let row = row(&project);
        assert_eq!(row["design"], "missing");
        assert_eq!(row["implementation"], "missing");
        assert_eq!(row["tests"], "missing");
    }

    #[test]
    fn to_other_requirements_can_be_broken_or_incomplete() {
        let project = Sandbox::copy_of("tests/fixtures/conformance/cases/dependency-raised");
        let gaps = |project: &Sandbox, id: &str| {
            let rows = rows(project, &["--feature", "billing"]);
            let row = rows.iter().find(|row| row["id"] == id).unwrap();
            row["gaps"].to_string()
        };
        let receipts = "req:billing/fr-008#1";
        assert!(gaps(&project, receipts).contains("broken-dependency"));
        let project = Sandbox::copy_of("tests/fixtures/conformance/cases/dependency-untested");
        assert!(gaps(&project, receipts).contains("incomplete-dependency"));
        assert!(!gaps(&project, receipts).contains("trace-defect"));
    }

    #[test]
    fn do_not_hide_other_defects() {
        let project = project();
        project.write("src/twice.rs", tag("impl:app/fr-001#1"));
        project.write("specs/001-app/more.md", "`req:app/fr-001#1`\n\nTwice.\n");
        let rows = rows(&project, &[]);
        assert!(
            rows.iter()
                .all(|row| row["gaps"] == json!(["trace-defect"]))
        );
    }
}

// [test:matrix/fr-003#1]
mod results {
    use super::*;

    #[test]
    fn are_told_apart() {
        let project = project();
        assert_eq!(row(&project)["results"], "passed");
        for (content, result, gap) in [
            ("<failure/>", "failed", "failed-test"),
            ("<skipped/>", "skipped", "skipped-test"),
        ] {
            super::results(&project, "2999-01-01", content);
            let row = row(&project);
            assert_eq!(row["results"], result);
            assert_eq!(row["gaps"], json!([gap]));
        }
        super::results(&project, "2001-01-01", "");
        assert_eq!(row(&project)["gaps"], json!(["outdated-result"]));
        std::fs::remove_file(project.path().join(RESULTS)).unwrap();
        assert_eq!(row(&project)["results"], "unavailable");
        assert_eq!(row(&project)["gaps"], json!(["unavailable-result"]));
    }

    #[test]
    fn do_not_hide_an_outdated_implementation() {
        let project = project();
        raise(&project);
        let row = row(&project);
        assert_eq!(row["results"], "passed");
        assert_eq!(row["implementation"], "outdated");
        let gaps = json!(["outdated-implementation", "outdated-test"]);
        assert_eq!(row["gaps"], gaps);
    }
}

// [test:matrix/fr-004#1]
#[test]
fn approvals_are_shown_apart_when_enabled() {
    let project = project();
    assert_eq!(row(&project).get("approval"), None);
    let pair = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
    let key = pair.pk.to_base64();
    let policy = |paths: &str| {
        format!(
            "[approvals]\nenabled = true\nproject = \"app\"\n\n[approvals.keys]\nada = \"{key}\"\n\n\
             [[approvals.rules]]\npaths = [\"{paths}\"]\nsigners = [\"ada\"]\n"
        )
    };
    project.write("specknit.toml", policy("specs/*/spec.md"));
    let unsigned = row(&project);
    assert_eq!(
        unsigned["approval"]["state"], "not-approved",
        "{unsigned:#}"
    );
    assert_eq!(unsigned["gaps"], json!([]));
    project.write("specknit.toml", policy("other/*.md"));
    assert_eq!(row(&project)["approval"]["state"], "not-protected");
}

// [test:matrix/fr-006#1]
#[test]
fn each_row_has_the_evidence_of_the_gate() {
    let project = project();
    let report = project.run(&["matrix", "--json"]).json();
    let gate = project.run(&["gate", "--json"]).json();
    let evidence =
        json!({"traced": "yes", "tested": "yes", "executed": "not_measured", "reviewed": "no"});
    assert_eq!(report["rows"][0]["evidence"], evidence);
    assert_eq!(gate["requirements"][0]["evidence"], evidence);
    assert_eq!(report["summary"]["evidence"], gate["summary"]["evidence"]);

    let result = project.run(&["matrix", "--html-report", "matrix.html"]);
    let row = "req:app/fr-001#1  -       linked  linked  passed   not measured  no";
    assert!(result.assert_code(0).stdout().contains(row), "{result}");
    let html = project.read("matrix.html");
    assert!(
        html.contains("<td>not measured</td>") && html.contains("<td>no</td>"),
        "{html}"
    );
}

// [test:matrix/fr-005#1]
#[test]
fn text_json_and_html_show_the_same() {
    let project = project();
    raise(&project);
    let result = project.run(&["matrix", "--html-report", "matrix.html"]);
    let text = result.assert_code(0).stdout();
    let line = "req:app/fr-001#2  -       outdated  outdated  passed   not measured  no        outdated implementation, outdated test";
    assert!(text.contains(line), "{result}");
    assert!(text.contains("0 of 1 without gaps."), "{result}");
    let html = project.read("matrix.html");
    for part in [
        "<h1>specknit matrix</h1>",
        "&lt;b&gt;Start&lt;&#x2f;b&gt;",
        "impl:app&#x2f;fr-001#1",
        "outdated implementation, outdated test",
        "<span class=\"passed\">passed</span>",
    ] {
        assert!(html.contains(part), "{part} is missing in {html}");
    }
    assert!(!html.contains("<b>") && !html.contains("http"), "{html}");
    // it has gaps, so nothing may look like a verdict
    assert!(html.contains("<title>specknit matrix</title>"), "{html}");
    assert!(!html.contains(">clean<"), "{html}");
    let report = project.run(&["matrix", "--json"]).json();
    let expected = json!({"outdated-implementation": 1, "outdated-test": 1});
    assert_eq!(report["summary"]["gaps"], expected);
}
