//! `specknit verify` on small Cargo projects with handwritten nextest reports.

mod common;

use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use common::{code, specknit, stderr, stdout};
use serde_json::Value;

const REPORT: &str = "target/nextest/default/junit.xml";

fn write(root: &Path, file: &str, content: &str) {
    let path = root.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

/// A tag for requirement `number`. Written out whole, the tags would be items
/// of this repository.
fn tag(kind: &str, number: u32) -> String {
    format!("// [{kind}:app/fr-{number:03}#1]\n")
}

/// The package `app` with `requirements` requirements, all of them with code.
/// `files` contain the tests.
fn project(requirements: u32, files: &[(&str, String)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "Cargo.toml",
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    let numbers = 1..=requirements;
    let spec = numbers
        .clone()
        .map(|n| format!("`req:app/fr-{n:03}#1`\n\nNeeds: impl, test\n\n"));
    write(root, "specs/001-app/spec.md", &spec.collect::<String>());
    write(root, "src/lib.rs", "");
    let code = numbers.map(|n| tag("impl", n)).collect::<String>();
    write(root, "build.rs", &format!("{code}fn main() {{}}\n"));
    for (file, content) in files {
        write(root, file, content);
    }
    dir
}

/// Write a report as nextest does. A result is a suite, a test and what the
/// `testcase` element contains.
fn report(root: &Path, started: &str, results: &[(&str, &str, &str)]) {
    let suites = results.iter().map(|(suite, test, content)| {
        format!(
            "<testsuite name=\"{suite}\"><testcase name=\"{test}\">{content}</testcase></testsuite>"
        )
    });
    let suites = suites.collect::<String>();
    write(
        root,
        REPORT,
        &format!("<testsuites timestamp=\"{started}\">{suites}</testsuites>"),
    );
}

const PASSED: &str = "";
const FAILED: &str = "<failure message=\"no\"/>";
const FLAKY: &str = "<flakyFailure message=\"no\"/>";

/// Verify against results of a run that started after all files were written.
fn verify(root: &Path, results: &[(&str, &str, &str)]) -> (i32, Value) {
    report(root, "2999-01-01T00:00:00.000+00:00", results);
    let output = specknit(root, &["verify", "--json"]);
    let report = serde_json::from_str(&stdout(&output))
        .unwrap_or_else(|error| panic!("{error}: {}", stderr(&output)));
    (code(&output), report)
}

/// `(suite, name, status)` of every test behind the tag with this index.
fn tests(report: &Value, tag: usize) -> Vec<(&str, &str, &str)> {
    let tests = report["tags"][tag]["tests"].as_array().unwrap();
    tests
        .iter()
        .map(|test| {
            (
                test["suite"].as_str().unwrap(),
                test["name"].as_str().unwrap(),
                test["status"].as_str().unwrap(),
            )
        })
        .collect()
}

fn one_test() -> tempfile::TempDir {
    let test = tag("test", 1) + "#[test]\nfn works() {}\n";
    project(1, &[("tests/it.rs", test)])
}

// [test:verify/fr-001#1]
#[test]
fn only_a_passed_test_verifies_a_requirement() {
    let dir = one_test();
    let root = dir.path();
    let (exit, report) = verify(root, &[("app::it", "works", PASSED)]);
    assert_eq!((exit, &report["ok"]), (0, &Value::Bool(true)), "{report}");
    assert_eq!(report["summary"]["verified"], 1);

    for (results, status) in [
        (&[("app::it", "works", FAILED)][..], "failed"),
        (&[("app::it", "works", "<error/>")], "failed"),
        (&[("app::it", "works", "<skipped/>")], "skipped"),
        (&[], "not-run"),
    ] {
        let (exit, report) = verify(root, results);
        assert_eq!(exit, 1, "{status}");
        assert_eq!(tests(&report, 0), [("app::it", "works", status)]);
        assert_eq!(report["tags"][0]["wanted_by"][0], "req:app/fr-001#1");
        assert_eq!(code(&specknit(root, &["trace"])), 0);
    }

    let text = stdout(&specknit(root, &["verify"]));
    for part in ["tests/it.rs:1", "req:app/fr-001#1", "works: did not run"] {
        assert!(text.contains(part), "{part} missing in {text}");
    }
}

// [test:verify/fr-002#1]
#[test]
fn defects_of_the_trace_are_not_hidden_by_passed_tests() {
    let test = tag("test", 1) + "#[test]\nfn works() {}\n";
    let dir = project(2, &[("tests/it.rs", test)]);
    let (exit, report) = verify(dir.path(), &[("app::it", "works", PASSED)]);
    assert_eq!(exit, 1);
    assert_eq!(report["summary"]["verified"], 1);
    assert_eq!(report["summary"]["trace_defects"], 1);
}

// [test:verify/fr-003#1]
mod the_right_test {
    use super::*;

    #[test]
    fn is_in_the_same_binary() {
        let test = |n| tag("test", n) + "#[test]\nfn works() {}\n";
        let dir = project(
            5,
            &[
                ("src/lib.rs", test(1)),
                ("src/main.rs", format!("fn main() {{}}\n{}", test(2))),
                ("src/bin/other.rs", format!("fn main() {{}}\n{}", test(3))),
                ("tests/a.rs", test(4)),
                ("tests/b/main.rs", test(5)),
            ],
        );
        let suites = [
            ("app::bin/other", "src/bin/other.rs"),
            ("app", "src/lib.rs"),
            ("app::bin/app", "src/main.rs"),
            ("app::a", "tests/a.rs"),
            ("app::b", "tests/b/main.rs"),
        ];
        for (failing, file) in &suites {
            let results: Vec<_> = suites
                .iter()
                .map(|(suite, _)| {
                    (
                        *suite,
                        "works",
                        if suite == failing { FAILED } else { PASSED },
                    )
                })
                .collect();
            let (exit, report) = verify(dir.path(), &results);
            assert_eq!(exit, 1);
            assert_eq!(report["summary"]["verified"], 4, "{failing}");
            let tags = report["tags"].as_array().unwrap();
            let bad: Vec<_> = tags.iter().filter(|tag| tag["verified"] == false).collect();
            assert_eq!(bad[0]["file"], *file);
        }
    }

    #[test]
    fn is_in_the_same_module() {
        let inner = tag("test", 1) + "#[test]\nfn works() {}\n";
        let dir = project(
            1,
            &[
                (
                    "src/lib.rs",
                    "mod a;\n#[path = \"odd.rs\"]\nmod b;\nmod works;\n#[test]\nfn works() {}\n"
                        .into(),
                ),
                ("src/a/mod.rs", "mod deep { mod c; }\n".into()),
                ("src/a/deep/c.rs", inner),
                ("src/odd.rs", String::new()),
                ("src/works.rs", String::new()),
            ],
        );
        let (exit, _) = verify(
            dir.path(),
            &[
                ("app", "a::deep::c::works", PASSED),
                ("app", "a::deep::c::works_not", FAILED),
                ("app", "works", FAILED),
            ],
        );
        assert_eq!(exit, 0);
    }

    #[test]
    fn can_be_shared_by_several_binaries() {
        let shared = tag("test", 1) + "#[test]\nfn works() {}\n";
        let dir = project(
            1,
            &[
                ("tests/a.rs", "mod shared;\n".into()),
                ("tests/b.rs", "mod shared;\n".into()),
                ("tests/shared/mod.rs", shared),
            ],
        );
        let (exit, report) = verify(dir.path(), &[("app::a", "shared::works", PASSED)]);
        assert_eq!(exit, 1);
        let mut found = tests(&report, 0);
        found.sort();
        assert_eq!(
            found,
            [
                ("app::a", "shared::works", "passed"),
                ("app::b", "shared::works", "not-run")
            ]
        );
    }

    #[test]
    fn can_have_generated_cases() {
        let test = tag("test", 1) + "#[rstest]\n#[case(1)]\n#[case(2)]\nfn sum() {}\n";
        let dir = project(1, &[("tests/it.rs", test)]);
        let case = |status| {
            [
                ("app::it", "sum::case_1", PASSED),
                ("app::it", "sum::case_2", status),
            ]
        };
        assert_eq!(verify(dir.path(), &case(PASSED)).0, 0);
        assert_eq!(verify(dir.path(), &case(FAILED)).0, 1);

        let (exit, report) = verify(dir.path(), &case(PASSED)[..1]);
        assert_eq!(exit, 1);
        let missing = ("app::it", "sum (1 of 2 cases)", "not-run");
        assert_eq!(tests(&report, 0)[1], missing);
    }

    #[test]
    fn is_not_a_module_of_the_same_name() {
        let function = "#[test]\nfn works() {}\n";
        let module = "mod works {\n    #[test]\n    fn other() {}\n}\n";
        let (first, second) = (tag("test", 1), tag("test", 2));
        let test = format!("{first}{function}{second}{module}");
        let dir = project(2, &[("tests/it.rs", test)]);
        for (function, module) in [(PASSED, FAILED), (FAILED, PASSED)] {
            let results = [
                ("app::it", "works", function),
                ("app::it", "works::other", module),
            ];
            let (_, report) = verify(dir.path(), &results);
            assert_eq!(report["tags"][0]["verified"], function == PASSED);
            assert_eq!(report["tags"][1]["verified"], module == PASSED);
        }
    }
}

// [test:verify/fr-004#1]
#[test]
fn a_tagged_module_needs_all_its_tests() {
    let module = "{\n    #[test]\n    fn one() {}\n    mod deep {\n        #[test]\n        fn two() {}\n    }\n}\n";
    let inline = tag("test", 1) + "mod login " + module;
    let outside = tag("test", 1) + "mod login;\n";
    let file = module
        .strip_prefix("{\n")
        .unwrap()
        .strip_suffix("}\n")
        .unwrap();
    for files in [
        vec![("src/lib.rs", inline)],
        vec![("src/lib.rs", outside), ("src/login.rs", file.to_string())],
    ] {
        let dir = project(1, &files);
        let one = ("app", "login::one", PASSED);
        let (exit, report) = verify(dir.path(), &[one, ("app", "login::deep::two", PASSED)]);
        assert_eq!(exit, 0, "{report}");
        let (exit, _) = verify(dir.path(), &[one, ("app", "login::deep::two", FAILED)]);
        assert_eq!(exit, 1);
        let (exit, report) = verify(dir.path(), &[one]);
        assert_eq!(exit, 1);
        assert_eq!(
            tests(&report, 0),
            [
                ("app", "login::one", "passed"),
                ("app", "login::deep::two", "not-run")
            ]
        );
    }
}

// [test:verify/fr-005#1]
#[test]
fn a_tag_without_a_test_is_explained() {
    for (file, content, reason) in [
        ("tests/it.rs", "use std::fs;\n", "not at a test function"),
        ("tests/it.rs", "", "not at a test function"),
        ("tests/it.rs", "fn helper() {}\n", "no test at the tag"),
        ("tests/it.rs", "fn broken( {}\n", "cannot be parsed"),
        ("scripts/x.rs", "#[test]\nfn works() {}\n", "no test target"),
        (
            "web/login.test.ts",
            "test('works')\n",
            "only results of Rust",
        ),
    ] {
        let dir = project(1, &[(file, tag("test", 1) + content)]);
        let (exit, report) = verify(dir.path(), &[("app::it", "works", PASSED)]);
        assert_eq!(exit, 1, "{reason}");
        let found = report["tags"][0]["reason"].as_str().unwrap();
        assert!(found.contains(reason), "{found}");
    }
}

#[test]
fn a_tagged_module_with_an_unreadable_part_is_not_verified() {
    let lib = tag("test", 1) + "mod login {\n    #[test]\n    fn one() {}\n    mod deep;\n}\n";
    let deep = "fn broken( {}\n".to_string();
    let dir = project(1, &[("src/lib.rs", lib), ("src/login/deep.rs", deep)]);
    let (exit, report) = verify(dir.path(), &[("app", "login::one", PASSED)]);
    assert_eq!(exit, 1);
    let reason = report["tags"][0]["reason"].as_str().unwrap();
    assert!(reason.contains("deep.rs cannot be parsed"), "{reason}");
}

// [test:verify/fr-006#1]
#[test]
fn results_older_than_the_code_are_refused() {
    let dir = one_test();
    let root = dir.path();
    let change = |file: &str, day: u64| {
        let time = UNIX_EPOCH + Duration::from_secs(day * 24 * 60 * 60);
        let file = std::fs::File::options()
            .write(true)
            .open(root.join(file))
            .unwrap();
        file.set_modified(time).unwrap();
    };
    let code_files = ["Cargo.toml", "build.rs", "src/lib.rs", "tests/it.rs"];
    for file in code_files {
        change(file, 10);
    }
    let results = [("app::it", "works", PASSED)];
    // the spec is newer than the run, which does not matter
    report(root, "1970-01-12T00:00:00.000+00:00", &results);
    let output = specknit(root, &["verify"]);
    assert_eq!(code(&output), 0, "{}", stderr(&output));

    for file in code_files {
        change(file, 12);
        let output = specknit(root, &["verify"]);
        assert_eq!(code(&output), 2, "{file}");
        assert!(stderr(&output).contains(file), "{}", stderr(&output));
        change(file, 10);
    }
}

// [test:verify/fr-007#1]
#[test]
fn a_flaky_test_counts_and_is_named() {
    let dir = one_test();
    let (exit, report) = verify(dir.path(), &[("app::it", "works", FLAKY)]);
    assert_eq!(exit, 0);
    assert_eq!(tests(&report, 0), [("app::it", "works", "flaky")]);
    let text = stdout(&specknit(dir.path(), &["verify"]));
    assert!(text.contains("works: flaky"), "{text}");

    // nextest can be told to treat a flaky test as failed
    let both = format!("{FAILED}{FLAKY}");
    let (exit, _) = verify(dir.path(), &[("app::it", "works", &both)]);
    assert_eq!(exit, 1);
}

// [test:verify/fr-008#1]
#[test]
fn unusable_results_are_a_failure_with_a_hint() {
    let dir = one_test();
    let refused = |args: &[&str]| {
        let output = specknit(dir.path(), args);
        assert_eq!((code(&output), stdout(&output).as_str()), (2, ""));
        let message = stderr(&output);
        assert!(message.contains("cargo nextest run"), "{message}");
    };
    refused(&["verify"]);
    refused(&["verify", "--results", "other.xml"]);
    for content in [
        "",
        "<testsuites",
        "<html/>",
        "<testsuites/>",
        "<testsuites timestamp=\"today\"/>",
        "<testsuites timestamp=\"2999-01-01T00:00:00Z\"><testsuite><testcase/></testsuite></testsuites>",
    ] {
        write(dir.path(), REPORT, content);
        refused(&["verify"]);
    }
}

#[test]
fn another_report_can_be_named_from_a_subdirectory() {
    let dir = one_test();
    std::fs::create_dir(dir.path().join(".specify")).unwrap();
    report(
        dir.path(),
        "2999-01-01T00:00:00Z",
        &[("app::it", "works", PASSED)],
    );
    std::fs::rename(dir.path().join(REPORT), dir.path().join("tests/ci.xml")).unwrap();
    let output = specknit(
        &dir.path().join("tests"),
        &["verify", "--results", "ci.xml"],
    );
    assert_eq!(code(&output), 0, "{}", stderr(&output));
}

#[test]
fn a_directory_without_cargo_is_a_failure() {
    let dir = tempfile::tempdir().unwrap();
    let output = specknit(dir.path(), &["verify"]);
    assert_eq!(code(&output), 2);
    assert!(stderr(&output).contains("Cargo project"));
}
