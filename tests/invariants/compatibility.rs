//! Formats change only with their version.
//!
//! `tests/fixtures/invariants/` has the fields of each format by its version.
//! Add new ones there. If one has to go or to change its type, raise the
//! version of the format and add a file for it. The old file stays as long as
//! specknit reads that version.

use std::collections::BTreeSet;
use std::path::Path;

use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};

use crate::common::Sandbox;
use crate::common::example::edit;
use crate::common::workspace::{affected, code_file, gate, result, test_file, workspace};
use crate::support::broken;

const REVIEWS: &str = "specs/001-cart/reviews.json";
const REPORT: &str = ".specknit/results/cart.json";
const BASELINE: &str = ".specify/baselines/first.json";

/// Each field that has a value, with its type. The names of files are data.
fn fields(value: &Value, at: &str, found: &mut BTreeSet<String>) {
    let kind = match value {
        Value::Object(object) => {
            for (name, value) in object {
                let name = if name.contains('/') { "*" } else { name };
                fields(value, &format!("{at}.{name}"), found);
            }
            return;
        }
        Value::Array(list) => {
            for value in list {
                fields(value, &format!("{at}[]"), found);
            }
            return;
        }
        Value::Null => return,
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
    };
    found.insert(format!("{at} {kind}"));
}

/// Nothing of the recorded fields is missing in these examples of a format.
#[track_caller]
fn assert_keeps_its_fields(format: &str, examples: &[Value]) {
    let version = &examples[0]["version"];
    let file = format!("tests/fixtures/invariants/{format}.v{version}.txt");
    let recorded = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(&file));
    let mut found = BTreeSet::new();
    for example in examples {
        assert_eq!(example["version"], *version);
        fields(example, "", &mut found);
    }
    let now = found.iter().map(|field| format!("{field}\n"));
    let now: String = now.collect();
    let Ok(recorded) = recorded else {
        panic!("{format} has a new version, so record its fields in {file}:\n{now}");
    };
    assert!(!recorded.is_empty(), "{file} is empty");
    let gone: Vec<_> = recorded.lines().filter(|l| !found.contains(*l)).collect();
    assert!(
        gone.is_empty(),
        "{format} lost {gone:#?} without a new version. It has:\n{now}"
    );
}

fn read(project: &Sandbox, file: &str) -> Value {
    serde_json::from_str(&project.read(file)).unwrap()
}

#[test]
fn no_field_goes_without_a_new_version() {
    let project = broken();
    result(&project, "shop", "failed");
    let joint = workspace();
    let more = joint.read(&code_file("cart")) + "export const more = 1;\n";
    joint.write(&code_file("cart"), more);
    edit(&joint, &test_file("cart"), "work()", "!work()");
    let reports = [
        affected(&project),
        gate(&project, &["--base", "none"]),
        affected(&joint),
    ];
    assert_keeps_its_fields("gate", &reports);

    let project = workspace();
    let create = ["baseline", "create", "first"];
    project.run(&create).assert_code(0);
    assert_keeps_its_fields("baseline", &[read(&project, BASELINE)]);
    assert_keeps_its_fields("reviews", &[read(&project, REVIEWS)]);
}

#[test]
fn an_unknown_version_is_refused_and_not_misread() {
    let project = workspace();
    let create = ["baseline", "create", "first"];
    project.run(&create).assert_code(0);
    let formats: [(&str, &str, &[&str]); 3] = [
        (REPORT, "schemaVersion", &["verify"]),
        (REVIEWS, "version", &["scenarios", "--feature", "cart"]),
        (BASELINE, "version", &["baseline", "diff", "first"]),
    ];
    for (file, field, command) in formats {
        let known = project.read(file);
        let clean = project.run(command);
        for unknown in [json!(99), json!(0), json!("1"), Value::Null] {
            let mut changed: Value = serde_json::from_str(&known).unwrap();
            changed[field] = unknown.clone();
            project.write(file, changed.to_string());
            let refused = project.run(command);
            assert_eq!(refused.code(), 2, "{unknown} in {file}\n{refused}");
            assert!(refused.stderr().contains(file), "{refused}");
            if file != BASELINE {
                assert_eq!(gate(&project, &[])["verdict"], "error", "{unknown}");
            }
        }
        project.write(file, known);
        assert_eq!(project.run(command).code(), clean.code());
    }
}

/// Written out, because it must not change with the reporters: only the fields
/// that version 1 always demanded, and one that a later reporter may add.
#[test]
fn the_first_report_format_is_still_read() {
    let project = workspace();
    let started = Timestamp::now() + SignedDuration::from_mins(1);
    let report = json!({
        "schemaVersion": 1,
        "runner": "vitest",
        "runId": "local",
        "sourceId": "cart",
        "root": "packages/cart",
        "startedAt": started.to_string(),
        "scope": "full",
        "shard": { "index": 1, "total": 1 },
        "complete": true,
        "status": "passed",
        "errors": [],
        "tests": [{
            "id": "0",
            "file": "cart.test.ts",
            "line": 5,
            "column": 1,
            "project": "",
            "suite": [],
            "title": "cart",
            "status": "passed",
            "expectedStatus": "passed",
        }],
        "fieldOfTheFuture": { "a": 1 },
    });
    project.write(REPORT, report.to_string());
    project.run(&["verify"]).assert_code(0);
    assert_eq!(gate(&project, &[])["verdict"], "pass");
}
