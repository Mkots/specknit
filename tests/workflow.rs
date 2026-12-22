//! The acceptance path of a feature: init, specify, implement, change.
//! With FLASHTRACE_BIN set, every step is also traced by the official binary.

mod common;

use std::path::Path;
use std::process::Command;

use common::{code, specknit, stdout};
use serde_json::Value;

/// Trace with specknit, and check the official binary agrees when present.
fn trace(root: &Path) -> (i32, Value) {
    let ours = specknit(root, &["trace", "--json"]);
    if let Ok(bin) = std::env::var("FLASHTRACE_BIN") {
        let theirs = Command::new(bin)
            .arg("--json")
            .current_dir(root)
            .output()
            .expect("FLASHTRACE_BIN runs");
        assert_eq!(stdout(&ours), stdout(&theirs));
        assert_eq!(code(&ours), code(&theirs));
    }
    (code(&ours), serde_json::from_str(&stdout(&ours)).unwrap())
}

// [test:core/sc-001#1]
#[test]
fn a_feature_goes_from_init_to_covered_to_outdated() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();

    // no template or skill leaks a sample ID
    assert_eq!(code(&specknit(root, &["init"])), 0);
    let (exit, report) = trace(root);
    assert_eq!((exit, &report["summary"]["items"]), (0, &Value::from(0)));

    let created = specknit(
        root,
        &[
            "feature",
            "new",
            "Sign in",
            "--short-name",
            "login",
            "--json",
        ],
    );
    let feature: Value = serde_json::from_str(&stdout(&created)).unwrap();
    assert_eq!(feature["group"], "login");
    let spec = root.join(feature["spec_file"].as_str().unwrap());

    // N requirements are N items, each missing its code and test
    let requirements = |second_revision: u32| {
        format!(
            "# Sign in\n\n#### FR-001: Password\n\n`req:login/fr-001#1`\n\n\
             System MUST accept a password.\n\nNeeds: impl, test\n\n\
             #### FR-002: Lockout\n\n`req:login/fr-002#{second_revision}`\n\n\
             System MUST lock after 5 failures.\n\nNeeds: impl, test\n"
        )
    };
    std::fs::write(&spec, requirements(1)).unwrap();
    assert_eq!(code(&specknit(root, &["lint"])), 0);
    let (exit, report) = trace(root);
    assert_eq!((exit, &report["summary"]["items"]), (1, &Value::from(2)));
    let missing: Vec<&str> = report["items"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|item| item["defects"].as_array().unwrap())
        .map(|defect| defect["ref"].as_str().unwrap())
        .collect();
    assert_eq!(
        missing,
        [
            "impl:login/fr-001#1",
            "test:login/fr-001#1",
            "impl:login/fr-002#1",
            "test:login/fr-002#1"
        ]
    );

    // implemented and tagged: everything is deep-covered
    std::fs::write(
        root.join("login.py"),
        "# [impl:login/fr-001#1]\n# [impl:login/fr-002#1]\n",
    )
    .unwrap();
    std::fs::write(
        root.join("test_login.py"),
        "# [test:login/fr-001#1]\n# [test:login/fr-002#1]\n",
    )
    .unwrap();
    let (exit, report) = trace(root);
    assert_eq!(exit, 0);
    for item in report["items"].as_array().unwrap() {
        assert_eq!(item["deepCovered"], true, "{item}");
    }
    let output = specknit(root, &["trace", "--feature", "login"]);
    assert_eq!(code(&output), 0);

    // a changed requirement points at the outdated code and test
    std::fs::write(&spec, requirements(2)).unwrap();
    let (exit, report) = trace(root);
    assert_eq!(exit, 1);
    let unwanted: Vec<&str> = report["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["defects"][0]["kind"] == "unwanted-item")
        .map(|item| item["location"]["file"].as_str().unwrap())
        .collect();
    assert_eq!(unwanted, ["login.py", "test_login.py"]);
}
