//! `specknit verify` on small Cargo projects with handwritten nextest reports.

mod common;

use std::time::{Duration, UNIX_EPOCH};

use common::example::{commit, git};
use common::{CliResult, Sandbox};
use serde_json::Value;

const REPORT: &str = "target/nextest/default/junit.xml";

/// A tag for requirement `number`. Written out whole, the tags would be items
/// of this repository.
fn tag(kind: &str, number: u32) -> String {
    format!("// [{kind}:app/fr-{number:03}#1]\n")
}

/// The package `app` with `requirements` requirements, all of them with code.
/// `files` contain the tests.
fn project(requirements: u32, files: &[(&str, String)]) -> Sandbox {
    let project = Sandbox::new();
    project.write(
        "Cargo.toml",
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    let numbers = 1..=requirements;
    let spec = numbers
        .clone()
        .map(|n| format!("`req:app/fr-{n:03}#1`\n\nNeeds: impl, test\n\n"));
    project.write("specs/001-app/spec.md", spec.collect::<String>());
    project.write("src/lib.rs", "");
    let code = numbers.map(|n| tag("impl", n)).collect::<String>();
    project.write("build.rs", format!("{code}fn main() {{}}\n"));
    for (file, content) in files {
        project.write(file, content);
    }
    project
}

/// Write a report as nextest does. A result is a suite, a test and what the
/// `testcase` element contains.
fn report(project: &Sandbox, started: &str, results: &[(&str, &str, &str)]) {
    let suites = results.iter().map(|(suite, test, content)| {
        format!(
            "<testsuite name=\"{suite}\"><testcase name=\"{test}\">{content}</testcase></testsuite>"
        )
    });
    let suites = suites.collect::<String>();
    project.write(
        REPORT,
        format!("<testsuites timestamp=\"{started}\">{suites}</testsuites>"),
    );
}

const PASSED: &str = "";
const FAILED: &str = "<failure message=\"no\"/>";
const FLAKY: &str = "<flakyFailure message=\"no\"/>";

/// Verify against results of a run that started after all files were written.
fn verify(project: &Sandbox, results: &[(&str, &str, &str)]) -> CliResult {
    report(project, "2999-01-01T00:00:00.000+00:00", results);
    project.run(&["verify", "--json"])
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

fn one_test() -> Sandbox {
    let test = tag("test", 1) + "#[test]\nfn works() {}\n";
    project(1, &[("tests/it.rs", test)])
}

// [test:verify/fr-001#1]
#[test]
fn only_a_passed_test_verifies_a_requirement() {
    let project = one_test();
    let result = verify(&project, &[("app::it", "works", PASSED)]);
    let report = result.assert_code(0).json();
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["summary"]["verified"], 1);

    for (results, status) in [
        (&[("app::it", "works", FAILED)][..], "failed"),
        (&[("app::it", "works", "<error/>")], "failed"),
        (&[("app::it", "works", "<skipped/>")], "skipped"),
        (&[], "not-run"),
    ] {
        let report = verify(&project, results).assert_code(1).json();
        assert_eq!(tests(&report, 0), [("app::it", "works", status)]);
        assert_eq!(report["tags"][0]["wanted_by"][0], "req:app/fr-001#1");
        project.run(&["trace"]).assert_code(0);
    }

    let result = project.run(&["verify"]);
    let text = result.assert_code(1).stdout();
    for part in ["tests/it.rs:1", "req:app/fr-001#1", "works: did not run"] {
        assert!(text.contains(part), "{part} missing in {text}");
    }
}

// [test:verify/fr-002#1]
#[test]
fn defects_of_the_trace_are_not_hidden_by_passed_tests() {
    let test = tag("test", 1) + "#[test]\nfn works() {}\n";
    let project = project(2, &[("tests/it.rs", test)]);
    let report = verify(&project, &[("app::it", "works", PASSED)])
        .assert_code(1)
        .json();
    assert_eq!(report["summary"]["verified"], 1);
    assert_eq!(report["summary"]["trace_defects"], 1);
}

// [test:verify/fr-003#1]
mod the_right_test {
    use super::*;

    #[test]
    fn is_in_the_same_binary() {
        let test = |n| tag("test", n) + "#[test]\nfn works() {}\n";
        let project = project(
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
            let report = verify(&project, &results).assert_code(1).json();
            assert_eq!(report["summary"]["verified"], 4, "{failing}");
            let tags = report["tags"].as_array().unwrap();
            let bad: Vec<_> = tags.iter().filter(|tag| tag["verified"] == false).collect();
            assert_eq!(bad[0]["file"], *file);
        }
    }

    #[test]
    fn is_in_the_same_module() {
        let inner = tag("test", 1) + "#[test]\nfn works() {}\n";
        let project = project(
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
        let result = verify(
            &project,
            &[
                ("app", "a::deep::c::works", PASSED),
                ("app", "a::deep::c::works_not", FAILED),
                ("app", "works", FAILED),
            ],
        );
        result.assert_code(0);
    }

    #[test]
    fn can_be_shared_by_several_binaries() {
        let shared = tag("test", 1) + "#[test]\nfn works() {}\n";
        let project = project(
            1,
            &[
                ("tests/a.rs", "mod shared;\n".into()),
                ("tests/b.rs", "mod shared;\n".into()),
                ("tests/shared/mod.rs", shared),
            ],
        );
        let report = verify(&project, &[("app::a", "shared::works", PASSED)])
            .assert_code(1)
            .json();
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
        let project = project(1, &[("tests/it.rs", test)]);
        let case = |status| {
            [
                ("app::it", "sum::case_1", PASSED),
                ("app::it", "sum::case_2", status),
            ]
        };
        verify(&project, &case(PASSED)).assert_code(0);
        verify(&project, &case(FAILED)).assert_code(1);

        let report = verify(&project, &case(PASSED)[..1]).assert_code(1).json();
        let missing = ("app::it", "sum (1 of 2 cases)", "not-run");
        assert_eq!(tests(&report, 0)[1], missing);
    }

    #[test]
    fn is_not_a_module_of_the_same_name() {
        let function = "#[test]\nfn works() {}\n";
        let module = "mod works {\n    #[test]\n    fn other() {}\n}\n";
        let (first, second) = (tag("test", 1), tag("test", 2));
        let test = format!("{first}{function}{second}{module}");
        let project = project(2, &[("tests/it.rs", test)]);
        for (function, module) in [(PASSED, FAILED), (FAILED, PASSED)] {
            let results = [
                ("app::it", "works", function),
                ("app::it", "works::other", module),
            ];
            let report = verify(&project, &results).assert_code(1).json();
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
        let project = project(1, &files);
        let one = ("app", "login::one", PASSED);
        verify(&project, &[one, ("app", "login::deep::two", PASSED)]).assert_code(0);
        verify(&project, &[one, ("app", "login::deep::two", FAILED)]).assert_code(1);
        let report = verify(&project, &[one]).assert_code(1).json();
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
        let project = project(1, &[(file, tag("test", 1) + content)]);
        let report = verify(&project, &[("app::it", "works", PASSED)])
            .assert_code(1)
            .json();
        let found = report["tags"][0]["reason"].as_str().unwrap();
        assert!(found.contains(reason), "{found}");
    }
}

#[test]
fn a_tagged_module_with_an_unreadable_part_is_not_verified() {
    let lib = tag("test", 1) + "mod login {\n    #[test]\n    fn one() {}\n    mod deep;\n}\n";
    let deep = "fn broken( {}\n".to_string();
    let project = project(1, &[("src/lib.rs", lib), ("src/login/deep.rs", deep)]);
    let report = verify(&project, &[("app", "login::one", PASSED)])
        .assert_code(1)
        .json();
    let reason = report["tags"][0]["reason"].as_str().unwrap();
    assert!(reason.contains("deep.rs cannot be parsed"), "{reason}");
}

// [test:verify/fr-006#2]
#[test]
fn results_older_than_the_code_are_refused() {
    let project = one_test();
    let change = |file: &str, day: u64| {
        let time = UNIX_EPOCH + Duration::from_secs(day * 24 * 60 * 60);
        let file = std::fs::File::options()
            .write(true)
            .open(project.path().join(file))
            .unwrap();
        file.set_modified(time).unwrap();
    };
    let code_files = ["Cargo.toml", "build.rs", "src/lib.rs", "tests/it.rs"];
    for file in code_files {
        change(file, 10);
    }
    let results = [("app::it", "works", PASSED)];
    // the spec is newer than the run, which does not matter
    report(&project, "1970-01-12T00:00:00.000+00:00", &results);
    project.run(&["verify"]).assert_code(0);

    for file in code_files {
        change(file, 12);
        let result = project.run(&["verify"]);
        assert!(result.assert_code(2).stderr().contains(file), "{result}");
        change(file, 10);
    }
}

// [test:verify/fr-009#2]
mod the_age_of_a_source {
    use super::*;

    const RESULTS: [(&str, &str, &str); 1] = [("app::it", "works", PASSED)];

    /// Replace a file by a link to itself. Looking at it fails, also for a
    /// privileged user.
    #[cfg(unix)]
    fn make_unavailable(project: &Sandbox, file: &str) {
        let path = project.path().join(file);
        let _ = std::fs::remove_file(&path);
        std::os::unix::fs::symlink(&path, &path).unwrap();
    }

    #[test]
    fn is_not_needed_without_a_lock_file() {
        let project = one_test();
        assert!(!project.path().join("Cargo.lock").exists());
        verify(&project, &RESULTS).assert_code(0);
    }

    #[test]
    #[cfg(unix)]
    fn is_needed_for_a_lock_file_that_exists() {
        let project = one_test();
        make_unavailable(&project, "Cargo.lock");
        let result = verify(&project, &RESULTS);
        let message = result.assert_code(2).stderr();
        for part in ["determine the age of", "Cargo.lock: "] {
            assert!(message.contains(part), "{result}");
        }
    }

    #[test]
    #[cfg(unix)]
    fn is_needed_for_a_module_that_cannot_be_read() {
        let test = "mod helper;\n".to_string() + &tag("test", 1) + "#[test]\nfn works() {}\n";
        let helper = String::new();
        let project = project(1, &[("tests/it.rs", test), ("tests/helper/mod.rs", helper)]);
        make_unavailable(&project, "tests/helper/mod.rs");
        let result = verify(&project, &RESULTS);
        assert!(
            result.assert_code(2).stderr().contains("helper"),
            "{result}"
        );
    }
}

// [test:verify/fr-007#2]
#[test]
fn a_flaky_test_counts_and_is_named() {
    let project = one_test();
    let report = verify(&project, &[("app::it", "works", FLAKY)])
        .assert_code(0)
        .json();
    assert_eq!(tests(&report, 0), [("app::it", "works", "flaky")]);
    let result = project.run(&["verify"]);
    let text = result.assert_code(0).stdout();
    assert!(text.contains("works: flaky"), "{text}");

    // nextest can be told to treat a flaky test as failed
    let both = format!("{FAILED}{FLAKY}");
    verify(&project, &[("app::it", "works", &both)]).assert_code(1);
}

// [test:verify/fr-008#1]
#[test]
fn unusable_results_are_a_failure_with_a_hint() {
    let project = one_test();
    let refused = |args: &[&str]| {
        let result = project.run(args);
        assert_eq!(result.assert_code(2).stdout(), "");
        assert!(result.stderr().contains("cargo nextest run"), "{result}");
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
        project.write(REPORT, content);
        refused(&["verify"]);
    }
}

// [test:verify/fr-017#1]
mod results_in_git {
    use super::*;

    const RESULTS: [(&str, &str, &str); 1] = [("app::it", "works", PASSED)];

    /// In a repository that ignores the output of Cargo.
    fn repository() -> Sandbox {
        let project = one_test();
        project.write(".gitignore", "target/\n");
        git(&project, &["init", "--quiet"]);
        commit(&project);
        verify(&project, &RESULTS).assert_code(0);
        project
    }

    #[track_caller]
    fn refused(project: &Sandbox, options: &[&str], file: &str) {
        let result = project.run(&[&["verify"], options].concat());
        let message = result.assert_code(2).stderr();
        assert!(message.contains(file), "{result}");
        assert!(message.contains("is tracked by Git"), "{result}");
        let result = project.run(&[&["gate", "--json"], options].concat());
        let report = result.assert_code(2).json();
        assert_eq!(report["findings"][0]["code"], "reports.unusable");
    }

    #[test]
    fn are_refused() {
        let project = repository();
        git(&project, &["add", "--force", REPORT]);
        refused(&project, &[], REPORT);
        git(&project, &["commit", "--quiet", "--message", "results"]);
        refused(&project, &[], REPORT);
        git(&project, &["rm", "--quiet", "--cached", REPORT]);
        project.run(&["verify"]).assert_code(0);
    }

    #[test]
    #[cfg(unix)]
    fn are_refused_behind_a_link() {
        let project = repository();
        project.write("kept/ü 1.xml", project.read(REPORT));
        commit(&project);
        let link = project.path().join(REPORT);
        std::fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink(project.path().join("kept/ü 1.xml"), &link).unwrap();
        refused(&project, &[], REPORT);
    }

    #[test]
    fn are_refused_if_git_fails_for_another_report() {
        let project = repository();
        project.write("other/junit.xml", project.read(REPORT));
        project.write("other/Cargo.toml", project.read("Cargo.toml"));
        project.write("other/src/lib.rs", "");
        project.write("other/.git", "gitdir: nowhere\n");
        project.write(
            "specknit.toml",
            format!(
                "[[verify.reports]]\nrunner = \"nextest\"\nresults = \"other/junit.xml\"\nroot = \"other\"\n\n\
                 [[verify.reports]]\nrunner = \"nextest\"\nresults = \"{REPORT}\"\n"
            ),
        );
        git(&project, &["add", "--force", REPORT]);
        refused(&project, &[], REPORT);
    }

    #[test]
    fn are_uncertain_if_git_cannot_say_it() {
        let project = one_test();
        project.write(".git", "gitdir: nowhere\n");
        report(&project, "2999-01-01T00:00:00.000+00:00", &RESULTS);
        let unknown = "it is not known whether Git tracks";
        let result = project.run(&["verify"]);
        let output = result.assert_code(0).stdout().to_string() + result.stderr();
        assert!(output.contains(unknown), "{result}");
        project.write("specknit.toml", "verify.require_fingerprint = true\n");
        let result = project.run(&["verify"]);
        assert!(result.assert_code(2).stderr().contains(unknown), "{result}");
    }
}

#[test]
fn another_report_can_be_named_from_a_subdirectory() {
    let project = one_test();
    std::fs::create_dir(project.path().join(".specify")).unwrap();
    report(
        &project,
        "2999-01-01T00:00:00Z",
        &[("app::it", "works", PASSED)],
    );
    std::fs::rename(
        project.path().join(REPORT),
        project.path().join("tests/ci.xml"),
    )
    .unwrap();
    project
        .run_in("tests", &["verify", "--results", "ci.xml"])
        .assert_code(0);
}

#[test]
fn a_directory_without_cargo_is_a_failure() {
    let result = Sandbox::new().run(&["verify"]);
    let message = result.assert_code(2).stderr();
    assert!(message.contains("Cargo project"), "{result}");
}
