//! One specknit project over the packages of a workspace, tried on the
//! example that README.md refers to.

mod common;

use std::path::{Path, PathBuf};

use common::Sandbox;
use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};

const EXAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/turborepo");
/// What working with the example leaves in it.
const GENERATED: [&str; 4] = ["node_modules", ".turbo", "reports", "test-results"];

/// A copy of the example, as it is checked in.
fn example() -> Sandbox {
    let sandbox = Sandbox::new();
    copy(&sandbox, Path::new(""));
    sandbox
}

fn copy(sandbox: &Sandbox, dir: &Path) {
    for entry in std::fs::read_dir(Path::new(EXAMPLE).join(dir)).unwrap() {
        let entry = entry.unwrap();
        let path = dir.join(entry.file_name());
        if GENERATED.iter().any(|name| entry.file_name() == *name) {
            continue;
        }
        if entry.file_type().unwrap().is_dir() {
            copy(sandbox, &path);
        } else {
            sandbox.write(&path, std::fs::read(entry.path()).unwrap());
        }
    }
}

/// The items of a JSON trace that ran in `dir`: ID, status and the file from
/// the root. Sorted, because the order of a trace depends on the directory.
fn items(report: &Value, dir: &str) -> Vec<(String, String, PathBuf)> {
    let text = |value: &Value| value.as_str().unwrap().to_string();
    let mut items: Vec<_> = report["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            let mut file = PathBuf::from(dir);
            for part in item["location"]["file"].as_str().unwrap().split('/') {
                if part == ".." {
                    assert!(file.pop(), "{item} is outside the project");
                } else {
                    file.push(part);
                }
            }
            (text(&item["id"]), text(&item["status"]), file)
        })
        .collect();
    items.sort();
    items
}

// [test:monorepo/fr-001#1]
#[test]
fn a_package_sees_the_same_project_as_the_root() {
    let project = example();
    project.write("specs/002-bye/spec.md", "`req:bye/fr-001#1`\n\nBye.\n");
    project.write(
        "specknit.toml",
        "[profiles.ci.lint]\nfail_on = \"warning\"\n",
    );
    // a package may have a configuration of its own by mistake
    project.write("apps/web/specknit.toml", "[lint]\nfail_on = \"error\"\n");

    let lint = project.run(&["--profile", "ci", "lint", "--json"]);
    let trace = project.run(&["trace", "--json"]).assert_code(0).json();
    let expected = items(&trace, "");
    let files: Vec<_> = expected.iter().map(|(_, _, file)| file.as_path()).collect();
    for file in [
        "specs/001-greeting/spec.md",
        "apps/web/src/index.ts",
        "packages/greeting/src/index.test.ts",
        "e2e/tests/greeting.spec.ts",
    ] {
        assert!(files.contains(&Path::new(file)), "{file} in {files:?}");
    }
    for dir in ["apps/web", "packages/greeting/src", "e2e"] {
        let result = project.run_in(dir, &["--profile", "ci", "lint", "--json"]);
        assert_eq!(result.assert_code(1).json(), lint.assert_code(1).json());
        let result = project.run_in(dir, &["trace", "--json"]);
        assert_eq!(items(&result.assert_code(0).json(), dir), expected, "{dir}");
        let result = project.run_in(dir, &["check", "--json"]);
        let path = result.json()["config"]["path"].as_str().map(PathBuf::from);
        assert_eq!(
            path.unwrap().canonicalize().unwrap(),
            project.path().join("specknit.toml").canonicalize().unwrap()
        );
    }
}

// [test:monorepo/fr-002#1]
#[test]
fn a_feature_has_its_evidence_from_every_package() {
    let project = example();
    project.write(
        "specs/002-bye/spec.md",
        "`req:bye/fr-001#1`\n\nNeeds: impl\n",
    );
    let whole = project.run(&["trace", "--json"]).assert_code(1).json();
    let mut expected = items(&whole, "");
    expected.retain(|(id, _, _)| id.contains(":greeting/"));
    assert_eq!(expected.len(), 8);
    for dir in ["", "apps/web", "specs/001-greeting"] {
        let result = project.run_in(dir, &["trace", "--json", "--feature", "greeting"]);
        assert_eq!(items(&result.assert_code(0).json(), dir), expected, "{dir}");
    }
}

/// The check about generated files, as text.
fn generated(project: &Sandbox) -> String {
    let report = project.run(&["check", "--json"]).json();
    let checks = report["checks"].as_array().unwrap();
    let check = checks.iter().find(|c| c["name"] == "generated files");
    let check = check.expect("there is a check");
    assert_eq!(check["ok"], check["detail"] == "none are traced");
    assert!(check["ok"] == true || check["required"] == false);
    check["detail"].as_str().unwrap().to_string()
}

// [test:monorepo/fr-003#1]
#[test]
fn generated_files_are_no_evidence() {
    let project = example();
    let clean = project.run(&["trace", "--json"]).assert_code(0).json();
    // Playwright copies the source of a failed test into such a file
    let copied = project.read("e2e/tests/greeting.spec.ts");
    let copied = format!("`req:greeting/fr-001#1`\n\n```ts\n{copied}```\n");
    for file in [
        "e2e/test-results/greeting-desktop/error-context.md",
        "apps/web/.turbo/copy.ts",
        "packages/greeting/reports/copy.md",
        "node_modules/other/copy.md",
    ] {
        project.write(file, &copied);
    }
    let trace = project.run(&["trace", "--json"]);
    assert_eq!(trace.assert_code(0).json(), clean);
    assert_eq!(generated(&project), "none are traced");

    // without the ignore rules, flashtrace reads them, and `check` names them
    project.write(".gitignore", "node_modules/\n");
    project.run(&["trace"]).assert_code(1);
    let detail = generated(&project);
    for dir in [
        "e2e/test-results (1)",
        "apps/web/.turbo (1)",
        "packages/greeting/reports (1)",
    ] {
        assert!(detail.contains(dir), "{detail}");
    }
}

const PACKAGES: [&str; 2] = ["apps/web", "packages/greeting"];

/// What Vitest writes for a package of the example, reduced to what matters.
fn vitest(project: &Sandbox, package: &str, by_name: &str, started: Timestamp) {
    let test = |title: &str, status: &str| {
        json!({
            "ancestorTitles": [], "title": title, "fullName": title,
            "status": status, "failureMessages": [],
        })
    };
    let report = json!({
        "startTime": started.as_millisecond(),
        "testResults": [{
            "name": project.path().join(package).join("src/index.test.ts"),
            "status": by_name,
            "assertionResults": [
                test("greets by name", by_name),
                test("greets without a name", "passed"),
            ],
        }],
    });
    let file = Path::new(package).join("reports/vitest.json");
    project.write(file, report.to_string());
}

/// What Playwright writes for the example, reduced to what matters.
fn playwright(project: &Sandbox, on_phone: &str) {
    let test = |name: &str, status: &str| json!({ "projectName": name, "expectedStatus": "passed", "status": status, "results": [] });
    let report = json!({
        "config": { "rootDir": project.path().join("e2e/tests") },
        "suites": [{
            "title": "greeting.spec.ts",
            "specs": [{
                "title": "greets the world",
                "file": "greeting.spec.ts",
                "tests": [test("desktop", "expected"), test("phone", on_phone)],
            }],
        }],
        "stats": { "startTime": after_the_sources().to_string() },
    });
    project.write("e2e/reports/playwright.json", report.to_string());
}

fn after_the_sources() -> Timestamp {
    Timestamp::now() + SignedDuration::from_mins(1)
}

/// The example after a run in which every test passed.
fn tested() -> Sandbox {
    let project = example();
    for package in PACKAGES {
        vitest(&project, package, "passed", after_the_sources());
    }
    playwright(&project, "expected");
    project
}

/// The IDs that `verify` does not accept, the same in every directory.
fn unverified(project: &Sandbox, code: i32) -> Vec<String> {
    let mut found = ["", "apps/web", "e2e/tests"].map(|dir| {
        let result = project.run_in(dir, &["--profile", "ci", "verify", "--json"]);
        let report = result.assert_code(code).json();
        let tags = report["tags"].as_array().unwrap();
        assert_eq!(tags.len(), 4, "{result}");
        let tags = tags.iter().filter(|tag| tag["verified"] == false);
        let mut ids: Vec<_> = tags
            .map(|tag| tag["id"].as_str().unwrap().to_string())
            .collect();
        ids.sort();
        ids
    });
    assert!(found.iter().all(|ids| *ids == found[0]), "{found:?}");
    std::mem::take(&mut found[0])
}

// [test:monorepo/fr-004#1]
mod results_of_several_packages {
    use super::*;

    #[test]
    fn passed_tests_verify_every_requirement() {
        assert!(unverified(&tested(), 0).is_empty());
    }

    #[test]
    fn a_failure_stays_in_its_package() {
        // both packages have `greets by name` in `src/index.test.ts`
        let project = tested();
        vitest(&project, "apps/web", "failed", after_the_sources());
        assert_eq!(unverified(&project, 1), ["test:greeting/fr-001-page#1"]);

        let project = tested();
        vitest(&project, "packages/greeting", "failed", after_the_sources());
        assert_eq!(unverified(&project, 1), ["test:greeting/fr-001#1"]);
    }

    #[test]
    fn a_failure_in_one_browser_counts() {
        let project = tested();
        playwright(&project, "unexpected");
        assert_eq!(unverified(&project, 1), ["test:greeting/fr-002-page#1"]);
    }

    #[test]
    fn a_missing_or_outdated_report_is_no_result() {
        for package in PACKAGES {
            let report = Path::new(package).join("reports/vitest.json");
            let missing = tested();
            std::fs::remove_file(missing.path().join(&report)).unwrap();
            // such as one from Turborepo's cache
            let outdated = tested();
            let before = Timestamp::now() - SignedDuration::from_hours(1);
            vitest(&outdated, package, "passed", before);
            for project in [missing, outdated] {
                for dir in ["", "apps/web"] {
                    let result = project.run_in(dir, &["verify"]);
                    let stderr = result.assert_code(2).stderr();
                    assert!(stderr.contains(report.to_str().unwrap()), "{result}");
                    assert_eq!(result.stdout(), "", "{result}");
                }
            }
        }
    }
}
