//! `[verify.retries]`: tests that passed only when they were repeated.

mod common;

use common::report::Report;
use common::{CliResult, Sandbox, tag};
use serde_json::{Value, json};

const FAIL: &str = "[verify.retries]\npolicy = \"fail\"\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Runner {
    Nextest,
    Vitest,
    Playwright,
}

use Runner::{Nextest, Playwright, Vitest};

const ALL: [Runner; 3] = [Nextest, Vitest, Playwright];

/// A project in which only `pays` has a requirement, with the results of a run.
/// `others` are tests without one.
fn project(runner: Runner, pays: &str, others: &[&str]) -> Sandbox {
    let project = Sandbox::initialized();
    project.write(
        "specs/001-shop/spec.md",
        "# Feature Specification: Shop\n\n`req:shop/pay#1`\n\nPaying.\n\nNeeds: test\n",
    );
    let tag = tag("test:shop/pay#1");
    let names = others.iter().enumerate();
    let names: Vec<_> = names
        .map(|(index, status)| (format!("other_{index}"), *status))
        .collect();
    let all = [("pays".to_string(), pays)].into_iter().chain(names);
    let all: Vec<_> = all.collect();
    if runner == Nextest {
        project.write(
            "Cargo.toml",
            "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        );
        let tests = all.iter();
        let tests = tests.map(|(name, _)| format!("#[test]\nfn {name}() {{}}\n"));
        project.write("src/lib.rs", tag + &tests.collect::<String>());
        let cases = all.iter().map(|(name, status)| {
            let content = match *status {
                "passed" => "",
                "flaky" => "<flakyFailure/>",
                "failed" => "<failure/>",
                "skipped" => "<skipped/>",
                _ => panic!("no status {status}"),
            };
            format!("<testcase name=\"{name}\">{content}</testcase>")
        });
        let cases = cases.collect::<String>();
        project.write(
            "target/nextest/default/junit.xml",
            format!(
                "<testsuites timestamp=\"2999-01-01T00:00:00Z\">\
                 <testsuite name=\"@setup-script:x\"><testcase name=\"x\"/></testsuite>\
                 <testsuite name=\"shop\">{cases}</testsuite></testsuites>"
            ),
        );
    } else {
        let tests = all.iter();
        let tests = tests.map(|(name, _)| format!("test('{name}', () => {{}})\n"));
        project.write("shop.test.ts", tag + &tests.collect::<String>());
        write_report(&project, runner, &all, true);
    }
    project
}

fn write_report(project: &Sandbox, runner: Runner, all: &[(String, &str)], tells: bool) {
    let name = match runner {
        Vitest => "vitest",
        _ => "playwright",
    };
    let mut report = Report::new(name, "unit", ".");
    for (name, status) in all {
        report = report.test(project, "shop.test.ts", name, status);
    }
    if !tells {
        for test in report.value["tests"].as_array_mut().unwrap() {
            test.as_object_mut().unwrap().remove("attempts");
        }
    }
    report.write(project);
}

fn threshold(max: &str) -> String {
    format!("[verify.retries]\npolicy = \"threshold\"\nmax_flaky_percent = {max}\n")
}

/// `verify` and `gate`, which have to agree.
#[track_caller]
fn both(project: &Sandbox, settings: &str, code: i32) -> [CliResult; 2] {
    project.write("specknit.toml", settings);
    ["verify", "gate"].map(|command| {
        project.run(&[command, "--json"]).assert_code(code);
        let result = project.run(&[command]);
        result.assert_code(code);
        result
    })
}

#[track_caller]
fn assert_says(results: &[CliResult; 2], part: &str) {
    for result in results {
        assert!(
            result.stdout().contains(part),
            "{part} is missing\n{result}"
        );
    }
}

fn codes(project: &Sandbox) -> Vec<String> {
    let report = project.run(&["gate", "--json"]).json();
    let findings = report["findings"].as_array().unwrap().iter();
    findings
        .map(|finding| finding["code"].as_str().unwrap().to_string())
        .collect()
}

// [test:verify/fr-010#1]
mod the_policy {
    use super::*;

    #[test]
    fn allows_them_by_default() {
        for runner in ALL {
            let project = project(runner, "flaky", &["flaky"]);
            both(&project, "", 0);
            let settings = "[verify.retries]\npolicy = \"allow\"\n";
            both(&project, settings, 0);
            let verify = project.run(&["verify", "--json"]).json();
            assert!(verify["retries"].is_null(), "{verify}");
        }
    }

    #[test]
    fn can_differ_between_profiles() {
        let project = project(Vitest, "flaky", &[]);
        let settings = "[profiles.ci.verify.retries]\npolicy = \"fail\"\n";
        both(&project, settings, 0);
        project.run(&["--profile", "ci", "verify"]).assert_code(1);
        project.run(&["--profile", "ci", "gate"]).assert_code(1);
        let check = project.run(&["--profile", "ci", "check"]);
        assert!(
            check.stdout().contains("verify.retries.policy = \"fail\""),
            "{check}"
        );
    }

    #[test]
    fn has_to_be_complete() {
        let project = project(Vitest, "passed", &[]);
        for (settings, part) in [
            (
                "[verify.retries]\npolicy = \"threshold\"\n",
                "without `max_flaky_percent`",
            ),
            (
                "[verify.retries]\nmax_flaky_percent = 2\n",
                "without `policy",
            ),
            ("[verify.retries]\npolicy = \"never\"\n", "never"),
            (&threshold("101"), "invalid percentage"),
        ] {
            project.write("specknit.toml", settings);
            let result = project.run(&["verify"]);
            assert!(result.assert_code(2).stderr().contains(part), "{result}");
        }
    }
}

// [test:verify/fr-011#1]
mod a_refused_flaky_test {
    use super::*;

    #[test]
    fn verifies_nothing() {
        for runner in ALL {
            let flaky = project(runner, "flaky", &["passed"]);
            let results = both(&flaky, FAIL, 1);
            assert_says(&results, "flaky, passed only when repeated");
            assert_eq!(codes(&flaky), ["tests.flaky"]);
            let report = flaky.run(&["gate", "--json"]).json();
            assert_eq!(
                report["requirements"][0]["checks"]["tests"]["state"],
                "fail"
            );
            assert_eq!(report["findings"][0]["requirement"], "req:shop/pay#1");
            let matrix = flaky.run(&["matrix", "--json"]).json();
            let row = &matrix["rows"][0];
            assert_eq!(row["tagged_tests"][0]["result"], "flaky", "{matrix}");
            assert_eq!(row["gaps"], json!(["failed-test"]));

            both(&project(runner, "passed", &["passed"]), FAIL, 0);
        }
    }

    #[test]
    fn needs_a_requirement_to_matter() {
        for runner in ALL {
            both(&project(runner, "passed", &["flaky"]), FAIL, 0);
        }
    }

    #[test]
    fn is_no_evidence_for_a_scenario() {
        let project = project(Vitest, "flaky", &[]);
        project.write("specs/001-shop/scenarios.md", SCENARIOS);
        assert_eq!(evidence(&project, ""), "passed");
        assert_eq!(evidence(&project, FAIL), "open");
    }

    #[test]
    fn can_hide_behind_a_report_without_attempts() {
        let project = project(Vitest, "passed", &[]);
        project.write("specs/001-shop/scenarios.md", SCENARIOS);
        assert_eq!(evidence(&project, FAIL), "passed");
        let all = [("pays".to_string(), "passed")];
        write_report(&project, Vitest, &all, false);
        assert_eq!(evidence(&project, ""), "passed");
        assert_eq!(evidence(&project, FAIL), "open");
    }

    const SCENARIOS: &str = "# Scenarios: Shop\n\n\
        | Scenario | ID | Applies | Requirement | Tests |\n|---|---|---|---|---|\n\
        | It pays | a | yes | req:shop/pay#1 | test:shop/pay |\n";

    fn evidence(project: &Sandbox, settings: &str) -> Value {
        project.write("specknit.toml", settings);
        let args = ["scenarios", "--feature", "001-shop", "--json"];
        project.run(&args).json()["scenarios"][0]["evidence"].clone()
    }
}

// [test:verify/fr-012#1]
#[test]
fn the_share_of_flaky_tests_can_be_limited() {
    for runner in ALL {
        // 1 of 4 that ran, whatever the skipped one would do
        let project = project(runner, "passed", &["flaky", "failed", "passed", "skipped"]);
        for (max, code) in [("25", 0), ("24.99", 1), ("0", 1), ("100", 0)] {
            let results = both(&project, &threshold(max), code);
            let verify = project.run(&["verify", "--json"]).json();
            let expected = json!({
                "ok": code == 0, "policy": "threshold", "tests": 4, "flaky": 1, "unknown": 0,
                "max_flaky_percent": max.parse::<f64>().unwrap(),
            });
            assert_eq!(verify["retries"], expected);
            if code == 1 {
                let share = format!("1 of 4 tests were flaky (25.00%), at most {max}% allowed");
                assert_says(&results, &share);
                assert_eq!(codes(&project), ["tests.too_many_flaky"]);
            }
        }
        // a requirement is not lost because of a few flaky tests
        let verify = project.run(&["verify", "--json"]).json();
        assert_eq!(verify["tags"][0]["verified"], true);
    }
}

// [test:verify/fr-013#1]
#[test]
fn unknown_attempts_satisfy_no_limit() {
    for runner in [Vitest, Playwright] {
        let project = project(runner, "passed", &[]);
        let all = [("pays".to_string(), "passed")];
        write_report(&project, runner, &all, false);
        both(&project, "", 0);

        let untold = "does not tell whether they were repeated";
        assert_says(&both(&project, FAIL, 1), untold);
        assert_eq!(codes(&project), ["tests.unproven"]);
        assert_says(&both(&project, &threshold("100"), 1), untold);
        assert_eq!(codes(&project), ["tests.attempts_unknown"]);
    }
}

// [test:verify/fr-014#1]
mod every_test_of_a_requirement {
    use super::*;

    #[test]
    fn is_counted_once() {
        for runner in ALL {
            for status in ["passed", "flaky", "failed", "skipped"] {
                let project = project(runner, status, &["failed"]);
                // the same test for another requirement
                let file = if runner == Nextest {
                    "src/lib.rs"
                } else {
                    "shop.test.ts"
                };
                project.write(
                    "specs/002-more/spec.md",
                    "# Feature Specification: More\n\n`req:more/pay#1`\n\nMore.\n\nNeeds: test\n",
                );
                let text = project.read(file);
                let first = tag("test:shop/pay#1");
                let (_, rest) = text.split_once('\n').unwrap();
                let same_line = format!("{} [test:more/pay#1]\n{rest}", first.trim_end());
                project.write(file, same_line);
                let mut expected = json!({
                    "passed": 0, "flaky": 0, "failed": 0, "expected_failure": 0, "skipped": 0, "not_run": 0,
                });
                expected[status] = 1.into();
                let verify = project.run(&["verify", "--json"]).json();
                assert_eq!(verify["summary"]["tests"], expected, "{runner:?}");
                assert_eq!(verify["summary"]["tags"], 2);
                let gate = project.run(&["gate", "--json"]).json();
                assert_eq!(gate["work"]["tests"], expected, "{runner:?}");
            }
        }
    }

    #[test]
    fn counts_also_if_another_one_has_its_name() {
        let project = project(Vitest, "passed", &[]);
        let tag = tag("test:shop/pay#1");
        let test = "test('pays', () => {})\n";
        project.write("shop.test.ts", format!("{tag}{test}{tag}{test}"));
        let mut report = Report::new("vitest", "unit", ".");
        for line in [2, 4] {
            report = report.test(&project, "shop.test.ts", "pays", "passed");
            report.value["tests"]
                .as_array_mut()
                .unwrap()
                .last_mut()
                .unwrap()["line"] = line.into();
        }
        report.write(&project);
        let verify = project.run(&["verify", "--json"]).json();
        assert_eq!(verify["summary"]["tests"]["passed"], 2, "{verify}");
    }
}
