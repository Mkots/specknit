//! The acceptance path of a feature: init, specify, implement, change.
//! With FLASHTRACE_BIN set, every step is also traced by the official binary.

mod common;

use common::{CliResult, Sandbox};

/// Trace with specknit, and check the official binary agrees when present.
fn trace(project: &Sandbox) -> CliResult {
    let ours = project.run(&["trace", "--json"]);
    if let Ok(bin) = std::env::var("FLASHTRACE_BIN") {
        let theirs = project.run_program(&bin, &["--json"]);
        assert_eq!(ours.stdout(), theirs.stdout());
        assert_eq!(ours.code(), theirs.code());
    }
    ours
}

// [test:core/sc-001#1]
#[test]
fn a_feature_goes_from_init_to_covered_to_outdated() {
    let project = Sandbox::initialized();

    // no template or skill leaks a sample ID
    let report = trace(&project).assert_code(0).json();
    assert_eq!(report["summary"]["items"], 0);

    let created = project.run(&[
        "feature",
        "new",
        "Sign in",
        "--short-name",
        "login",
        "--json",
    ]);
    let feature = created.assert_code(0).json();
    assert_eq!(feature["group"], "login");
    let spec = feature["spec_file"].as_str().unwrap();

    // N requirements are N items, each missing its code and test
    let requirements = |second_revision: u32| {
        format!(
            "# Sign in\n\n#### FR-001: Password\n\n`req:login/fr-001#1`\n\n\
             System MUST accept a password.\n\nNeeds: impl, test\n\n\
             #### FR-002: Lockout\n\n`req:login/fr-002#{second_revision}`\n\n\
             System MUST lock after 5 failures.\n\nNeeds: impl, test\n"
        )
    };
    project.write(spec, requirements(1));
    project.run(&["lint"]).assert_code(0);
    let report = trace(&project).assert_code(1).json();
    assert_eq!(report["summary"]["items"], 2);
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
    project.write(
        "login.py",
        "# [impl:login/fr-001#1]\n# [impl:login/fr-002#1]\n",
    );
    project.write(
        "test_login.py",
        "# [test:login/fr-001#1]\n# [test:login/fr-002#1]\n",
    );
    let report = trace(&project).assert_code(0).json();
    for item in report["items"].as_array().unwrap() {
        assert_eq!(item["deepCovered"], true, "{item}");
    }
    project.run(&["trace", "--feature", "login"]).assert_code(0);

    // a changed requirement points at the outdated code and test
    project.write(spec, requirements(2));
    let report = trace(&project).assert_code(1).json();
    let unwanted: Vec<&str> = report["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["defects"][0]["kind"] == "unwanted-item")
        .map(|item| item["location"]["file"].as_str().unwrap())
        .collect();
    assert_eq!(unwanted, ["login.py", "test_login.py"]);
}
