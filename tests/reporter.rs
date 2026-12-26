//! `specknit reporter`: checks for people who write a reporter.

mod common;

use std::path::{Path, PathBuf};

use common::Sandbox;
use serde_json::{Value, json};

fn schemas(path: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    root.join("schemas").join(path)
}

fn valid() -> Value {
    let text = std::fs::read_to_string(schemas("examples/valid/all-fields.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn names(dir: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(dir).unwrap();
    let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    let mut names: Vec<_> = names.collect();
    names.sort();
    assert!(!names.is_empty());
    names
}

// [test:conformance/fr-001#1]
mod validate {
    use super::*;

    #[test]
    fn says_what_is_wrong_with_each_file() {
        let nowhere = Sandbox::new();
        for (kind, is_wrong) in [
            ("valid", false),
            ("malformed", true),
            ("contradictory", true),
        ] {
            let dir = schemas("examples").join(kind);
            for name in names(&dir) {
                let file = dir.join(&name);
                let args = ["reporter", "validate", file.to_str().unwrap(), "--json"];
                let result = nowhere.run(&args);
                let problem = &result.json()["files"][0]["problem"];
                assert_eq!(problem.is_string(), is_wrong, "{name}");
                // one shard of several is right by itself
                let code = i32::from(is_wrong || name == "filtered-shard.json");
                result.assert_code(code);
            }
        }
        let file = schemas("examples/malformed/other-version.json");
        let result = nowhere.run(&["reporter", "validate", file.to_str().unwrap()]);
        let shown = result.assert_code(1).stdout();
        assert!(shown.contains("this specknit reads version 1"), "{shown}");
    }

    #[test]
    fn says_whether_reports_belong_together() {
        let sandbox = Sandbox::new();
        let write = |name: &str, change: Value| {
            let mut report = valid();
            for (field, value) in change.as_object().unwrap() {
                report[field] = value.clone();
            }
            sandbox.write(format!("reports/{name}.json"), report.to_string());
        };
        let shard = |index: usize| json!({ "index": index, "total": 2 });
        write("a", json!({ "shard": shard(1) }));
        let result = sandbox.run(&["reporter", "validate", "reports"]);
        let shown = result.assert_code(1).stdout();
        assert!(shown.contains("no report of shard 2"), "{shown}");

        write("b", json!({ "shard": shard(2) }));
        sandbox
            .run(&["reporter", "validate", "reports"])
            .assert_code(0);
        write("b", json!({ "shard": shard(2), "runId": "other" }));
        let result = sandbox.run(&["reporter", "validate", "reports"]);
        let shown = result.assert_code(1).stdout();
        assert!(shown.contains("from the run `other`"), "{shown}");
    }

    #[test]
    fn cannot_check_nothing() {
        let sandbox = Sandbox::new();
        sandbox.write("empty/notes.txt", "");
        for place in ["missing.json", "empty"] {
            sandbox.run(&["reporter", "validate", place]).assert_code(2);
        }
    }
}

// [test:conformance/fr-002#1]
#[test]
fn a_valid_report_has_notes_on_its_limits() {
    let sandbox = Sandbox::new();
    let notes = |report: &Value| {
        sandbox.write("report.json", report.to_string());
        let result = sandbox.run(&["reporter", "validate", "report.json", "--json"]);
        result.assert_code(0).json()["files"][0]["notes"].clone()
    };
    let mut report = valid();
    assert_eq!(notes(&report), json!([]));
    let test = report["tests"][0].as_object_mut().unwrap();
    for field in ["line", "column", "attempts"] {
        test.remove(field);
    }
    report.as_object_mut().unwrap().remove("commit");
    report["scope"] = "filtered".into();
    let notes = notes(&report);
    let notes: Vec<&str> = notes
        .as_array()
        .unwrap()
        .iter()
        .map(|note| note.as_str().unwrap())
        .collect();
    let parts = ["`line`", "`attempts`", "`workingTree`", "only a part"];
    assert_eq!(notes.len(), parts.len(), "{notes:?}");
    for (note, part) in notes.iter().zip(parts) {
        assert!(note.contains(part), "{note}");
    }
}

/// The valid example of every case, in a directory of its own.
fn suite() -> Sandbox {
    let suite = Sandbox::new();
    let dir = schemas("conformance/valid");
    for case in names(&dir) {
        copy(&suite, "valid", &case);
    }
    suite
}

fn copy(suite: &Sandbox, kind: &str, case: &str) {
    let from = schemas("conformance").join(kind).join(case);
    let to = suite.path().join("suite").join(case);
    if to.exists() {
        std::fs::remove_dir_all(&to).unwrap();
    }
    for file in names(&from) {
        let text = std::fs::read_to_string(from.join(&file)).unwrap();
        suite.write(format!("suite/{case}/{file}"), text);
    }
}

fn states(suite: &Sandbox, code: i32) -> Vec<(String, String)> {
    let result = suite.run(&["reporter", "conformance", "suite", "--json"]);
    let report = result.assert_code(code).json();
    let cases = report["cases"].as_array().unwrap().iter();
    let text = |value: &Value| value.as_str().unwrap().to_string();
    cases
        .map(|case| (text(&case["name"]), text(&case["state"])))
        .filter(|(_, state)| state != "passed")
        .collect()
}

// [test:conformance/fr-005#1]
#[test]
fn each_case_tells_a_right_report_from_a_wrong_one() {
    let suite = suite();
    assert_eq!(states(&suite, 0), []);
    let listed = suite.run(&["reporter", "conformance", "--list", "--json"]);
    let listed = listed.assert_code(0).json();
    let mut listed: Vec<&str> = listed["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| case["name"].as_str().unwrap())
        .collect();
    listed.sort_unstable();
    let broken = names(&schemas("conformance/broken"));
    assert_eq!(listed, broken);
    for case in &broken {
        copy(&suite, "broken", case);
        assert_eq!(states(&suite, 1), [(case.clone(), "failed".to_string())]);
        copy(&suite, "valid", case);
    }
}

// [test:conformance/fr-003#1]
#[test]
fn the_suite_needs_every_case_and_no_other() {
    let suite = suite();
    std::fs::remove_dir_all(suite.path().join("suite/retries")).unwrap();
    assert_eq!(states(&suite, 1), [("retries".into(), "missing".into())]);
    copy(&suite, "broken", "hooks");
    let result = suite.run(&["reporter", "conformance", "suite"]);
    let shown = result.assert_code(1).stdout();
    for part in [
        "✘ retries",
        "missing, run: a test `passes when repeated`",
        "req:reporters/fr-008\n    no entry in `errors` names a file",
    ] {
        assert!(shown.contains(part), "{part}\n{shown}");
    }

    suite.write("suite/retrys/report.json", "{}");
    let result = suite.run(&["reporter", "conformance", "suite"]);
    let shown = result.assert_code(2).stderr();
    assert!(shown.contains("there is no case `retrys`"), "{shown}");
    suite.write("other/notes.txt", "");
    for place in ["other", "nowhere"] {
        suite
            .run(&["reporter", "conformance", place])
            .assert_code(2);
    }
}

// [test:conformance/fr-004#1]
#[test]
fn a_case_can_be_left_out_with_a_reason() {
    let suite = suite();
    let exceptions = |text: &str| {
        suite.write(
            "suite/conformance.toml",
            format!("[not_supported]\n{text}\n"),
        );
    };
    std::fs::remove_dir_all(suite.path().join("suite/retries")).unwrap();
    exceptions("retries = \"the runner has none\"");
    assert_eq!(
        states(&suite, 0),
        [("retries".into(), "not-supported".into())]
    );
    let result = suite.run(&["reporter", "conformance", "suite"]);
    let shown = result.assert_code(0).stdout();
    assert!(
        shown.contains("not supported: the runner has none"),
        "{shown}"
    );

    // reports that are there count, whatever the file says
    copy(&suite, "broken", "retries");
    assert_eq!(states(&suite, 1), [("retries".into(), "failed".into())]);

    for (text, message) in [
        (
            "interrupted = \"too hard\"",
            "`interrupted` cannot be left out",
        ),
        ("retries = \" \"", "`retries` needs a reason"),
        ("retrys = \"x\"", "there is no case `retrys`"),
    ] {
        exceptions(text);
        let result = suite.run(&["reporter", "conformance", "suite"]);
        let shown = result.assert_code(2).stderr();
        assert!(shown.contains(message), "{shown}");
    }
}
