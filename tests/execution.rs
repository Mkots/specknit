//! `specknit verify` with evidence of what the tests executed, from real runs.
//! See `tests/fixtures/evidence/README.md`.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use common::evidence::{REPORT, fixture};
use common::{CliResult, Sandbox};
use serde_json::Value;
use specknit::runners::real;

/// The directory of the only run, relative to the project.
fn run_directory(project: &Sandbox) -> PathBuf {
    let runs = std::fs::read_dir(project.path().join("evidence")).unwrap();
    let mut runs = runs.map(|run| run.unwrap().file_name());
    let run = runs.next().unwrap();
    assert_eq!(runs.next(), None);
    Path::new("evidence").join(run)
}

/// Replace text in a file.
#[track_caller]
fn edit(project: &Sandbox, file: impl AsRef<Path>, from: &str, to: &str) {
    let text = project.read(&file);
    assert!(text.contains(from), "{from} is not in {text}");
    project.write(file, text.replace(from, to));
}

fn verify(project: &Sandbox, options: &[&str]) -> CliResult {
    project.run(&[&["verify", "--json"], options].concat())
}

/// The pair of a requirement and a test in `suite`.
#[track_caller]
fn pair<'a>(report: &'a Value, requirement: &str, suite: &str, name: &str) -> &'a Value {
    let pairs = report["execution"]["pairs"].as_array().unwrap();
    let mut found = pairs.iter().filter(|pair| {
        let requirement = format!("req:app/{requirement}#1");
        pair["requirement"] == requirement && pair["suite"] == suite && pair["name"] == name
    });
    let pair = found.next().expect("the pair exists");
    assert!(found.next().is_none(), "{report}");
    pair
}

/// Hits, misses, unknown results and the number of pairs.
fn counts(report: &Value) -> [u64; 4] {
    let summary = &report["execution"]["summary"];
    ["hits", "misses", "unknown", "pairs"].map(|name| summary[name].as_u64().unwrap())
}

#[track_caller]
fn assert_unknown(value: &Value, reason: &str) {
    assert_eq!(value["result"], "unknown", "{value}");
    let found = value["reason"].as_str().unwrap_or_default();
    assert!(found.contains(reason), "{value}");
}

// [test:execution/fr-001#1]
#[test]
fn nothing_changes_without_configuration() {
    let project = fixture("gap");
    project.write("specknit.toml", "");
    std::fs::remove_dir_all(project.path().join("evidence")).unwrap();
    let report = verify(&project, &[]).assert_code(0).json();
    let keys: Vec<_> = report.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["ok", "results", "sources", "summary", "tags"]);
    let result = project.run(&["verify"]);
    let text = result.assert_code(0).stdout();
    assert!(!text.contains("execution"), "{text}");
    let config = &project.run(&["check", "--json"]).json()["config"];
    assert_eq!(config["verify"], serde_json::json!({ "reports": [] }));
}

// [test:execution/fr-003#1]
mod only_the_passing_attempt {
    use super::*;

    const TEST: &str = "skips_the_code_when_repeated";

    #[test]
    fn of_a_repeated_test_counts() {
        let project = fixture("cases");
        let report = verify(&project, &[]).assert_code(0).json();
        let flaky = pair(&report, "fr-002", "app::a", TEST);
        assert_eq!(flaky["status"], "flaky");
        assert_eq!(flaky["result"], "miss", "{flaky}");

        // the failed attempt has the hit, as the report would have it without
        // the retry
        let failure = "<flakyFailure";
        let xml = project.read(REPORT);
        let start = xml.find(failure).unwrap();
        let end = xml.find("</flakyFailure>").unwrap() + "</flakyFailure>".len();
        project.write(REPORT, [&xml[..start], &xml[end..]].concat());
        let report = verify(&project, &[]).assert_code(0).json();
        assert_eq!(pair(&report, "fr-002", "app::a", TEST)["result"], "hit");
    }

    #[test]
    fn is_not_replaced_by_another_one() {
        let project = fixture("cases");
        let attempt = |number: u32| run_directory(&project).join(format!("app-a-{TEST}-{number}"));
        std::fs::remove_dir_all(project.path().join(attempt(2))).unwrap();
        let report = verify(&project, &[]).assert_code(0).json();
        let flaky = pair(&report, "fr-002", "app::a", TEST);
        assert_unknown(flaky, "no evidence for the passing attempt, number 2");
        assert_eq!(flaky["targets"][0]["function"], "Counter::increase");
    }

    #[test]
    fn belongs_to_one_test_binary() {
        let report = verify(&fixture("cases"), &[]).assert_code(0).json();
        assert_eq!(pair(&report, "fr-003", "app::a", "same")["result"], "hit");
        assert_eq!(pair(&report, "fr-003", "app::b", "same")["result"], "miss");
    }

    #[test]
    fn belongs_to_one_run() {
        let project = fixture("gap");
        let run = run_directory(&project);
        let id = run.file_name().unwrap().to_str().unwrap();
        edit(&project, REPORT, id, "00000000-0000-0000-0000-000000000000");
        let report = verify(&project, &[]).assert_code(0).json();
        assert_eq!(counts(&report), [0, 0, 2, 2]);
        assert_unknown(&report["execution"]["pairs"][0], "of another run");

        edit(&project, REPORT, "uuid=", "data-id=");
        let report = verify(&project, &[]).assert_code(0).json();
        assert_unknown(&report["execution"]["pairs"][0], "do not name their run");
    }

    #[test]
    fn has_to_be_unambiguous() {
        let project = fixture("gap");
        let run = run_directory(&project);
        for file in ["attempt", "coverage.json"] {
            let text = project.read(run.join("app-it-doubles-calls_the_code-1").join(file));
            project.write(run.join("copy").join(file), text);
        }
        let report = verify(&project, &[]).assert_code(0).json();
        let calls = pair(&report, "fr-001", "app::it", "doubles::calls_the_code");
        assert_unknown(calls, "more than one evidence");

        // evidence of a stress run is not that of the ordinary one
        let attempt = run.join("copy/attempt");
        edit(&project, attempt, "STRESS_CURRENT=none", "STRESS_CURRENT=0");
        let report = verify(&project, &[]).assert_code(0).json();
        assert_eq!(counts(&report), [1, 1, 0, 2]);
    }

    #[test]
    fn is_found_for_each_of_many_tests() {
        let project = fixture("gap");
        // more than are read at the same time
        repeat(&project, 300);
        let report = verify(&project, &[]).assert_code(0).json();
        assert_eq!(counts(&report), [301, 301, 0, 602]);
        for pair in report["execution"]["pairs"].as_array().unwrap() {
            let calls = pair["name"].as_str().unwrap().contains("calls_the_code");
            let expected = if calls { "hit" } else { "miss" };
            assert_eq!(pair["result"], expected, "{pair}");
        }
    }
}

/// Add copies of both tests. The copy `N` of a test has its name with `_N`.
fn repeat(project: &Sandbox, copies: usize) {
    let mut code = project.read("tests/it.rs");
    let mut report = project.read(REPORT);
    for name in ["calls_the_code", "returns_early"] {
        let run = run_directory(project);
        let recorded = run.join(format!("app-it-doubles-{name}-1"));
        let attempt = project.read(recorded.join("attempt"));
        let coverage = project.read(recorded.join("coverage.json"));
        for copy in 0..copies {
            let copy = format!("{name}_{copy}");
            let test = format!("mod doubles {{\n    #[test]\n    fn {copy}() {{}}\n");
            code = code.replacen("mod doubles {\n", &test, 1);
            let case = format!(
                "<testcase name=\"doubles::{copy}\" classname=\"app::it\" time=\"0.1\"/></testsuite>"
            );
            report = report.replace("</testsuite>", &case);
            project.write(
                run.join(&copy).join("attempt"),
                attempt.replace(name, &copy),
            );
            project.write(run.join(&copy).join("coverage.json"), &coverage);
        }
    }
    project.write("tests/it.rs", code);
    project.write(REPORT, report);
}

// [test:execution/fr-004#1]
mod a_pair {
    use super::*;

    #[test]
    fn tells_what_the_whole_suite_hides() {
        let project = fixture("gap");
        // together, the tests execute every region of the code
        let mut executed: BTreeMap<String, u64> = BTreeMap::new();
        for test in ["calls_the_code", "returns_early"] {
            let file = format!("app-it-doubles-{test}-1/coverage.json");
            let coverage = project.read(run_directory(&project).join(file));
            let coverage: Value = serde_json::from_str(&coverage).unwrap();
            for file in coverage["data"][0]["files"].as_array().unwrap() {
                if !file["filename"].as_str().unwrap().ends_with("src/lib.rs") {
                    continue;
                }
                for segment in file["segments"].as_array().unwrap() {
                    if segment[4] == true {
                        let place = format!("{}:{}", segment[0], segment[1]);
                        *executed.entry(place).or_default() += segment[2].as_u64().unwrap();
                    }
                }
            }
        }
        assert!(!executed.is_empty() && executed.values().all(|count| *count > 0));

        let report = verify(&project, &[]).assert_code(0).json();
        assert_eq!(counts(&report), [1, 1, 0, 2]);
        assert_eq!(report["execution"]["summary"]["hit_percent"], 50.0);
        let result = |name| &pair(&report, "fr-001", "app::it", name)["result"];
        assert_eq!(result("doubles::calls_the_code"), "hit");
        assert_eq!(result("doubles::returns_early"), "miss");
    }

    #[test]
    fn has_a_hit_if_a_child_process_ran_the_code() {
        let report = verify(&fixture("cases"), &[]).assert_code(0).json();
        for test in ["calls_the_code", "starts_the_program"] {
            assert_eq!(pair(&report, "fr-001", "app::a", test)["result"], "hit");
        }
        assert_eq!(
            pair(&report, "fr-004", "app::a", "generic")["result"],
            "hit"
        );
    }

    #[test]
    fn is_unknown_if_the_code_cannot_be_measured() {
        let report = verify(&fixture("cases"), &[]).assert_code(0).json();
        for (requirement, test, reason) in [
            ("fr-005", "constant", "not immediately before a function"),
            ("fr-006", "elsewhere", "not in the programs"),
            ("fr-007", "in_a_macro", "not immediately before a function"),
            ("fr-008", "is_never_awaited", "not in the programs"),
            ("fr-009", "before_the_test", "compile time"),
        ] {
            let pair = pair(&report, requirement, "app::a", test);
            assert_eq!(pair["result"], "unknown", "{pair}");
            assert_unknown(&pair["targets"][0], reason);
        }
        let without = pair(&report, "fr-010", "app::a", "without_code");
        assert_unknown(without, "no code is linked");
        assert_eq!(counts(&report), [4, 2, 6, 12]);
    }

    #[test]
    fn needs_one_hit_or_only_misses() {
        let project = fixture("gap");
        let lib = project.read("src/lib.rs");
        let spec = "specs/001-app/spec.md";
        edit(&project, spec, "impl, test", "impl, impl:app/other, test");
        let other = ["// [impl:", "app/other#1]\npub const X: u8 = 1;\n"].concat();
        project.write("src/lib.rs", lib + &other);
        let report = verify(&project, &[]).assert_code(0).json();
        let calls = pair(&report, "fr-001", "app::it", "doubles::calls_the_code");
        assert_eq!(calls["result"], "hit");
        assert_eq!(calls["targets"].as_array().unwrap().len(), 2, "{calls}");
        let early = pair(&report, "fr-001", "app::it", "doubles::returns_early");
        assert_eq!(early["result"], "unknown");
        let results = [0, 1].map(|target| &early["targets"][target]["result"]);
        assert_eq!(results, ["miss", "unknown"]);
    }

    #[test]
    fn has_its_own_revision_of_shared_code() {
        let project = fixture("gap");
        let requirement = |number: u32, revision: u32| {
            format!(
                "`req:app/fr-{number:03}#1`\n\n\
                 Needs: impl:app/fr-001#{revision}, test:app/fr-001#1\n\n"
            )
        };
        // whichever comes first
        for (first, second) in [(1, 2), (2, 1)] {
            let spec = requirement(1, first) + &requirement(2, second);
            project.write("specs/001-app/spec.md", spec);
            let report = verify(&project, &[]).assert_code(1).json();
            for (number, revision) in [(1, first), (2, second)] {
                let requirement = format!("fr-{number:03}");
                let test = "doubles::calls_the_code";
                let target = &pair(&report, &requirement, "app::it", test)["targets"][0];
                if revision == 1 {
                    assert_eq!(target["result"], "hit", "{target}");
                } else {
                    assert_unknown(target, "for another revision");
                }
            }
        }
    }

    #[test]
    fn is_made_once_for_each_requirement() {
        // a design item between the requirement and its evidence
        let project = fixture("gap");
        let spec = "`req:app/fr-001#1`\n\nNeeds: dsn\n\n`dsn:app/fr-001#1`\n\nNeeds: impl, test\n";
        project.write("specs/001-app/spec.md", spec);
        let report = verify(&project, &[]).assert_code(0).json();
        assert_eq!(counts(&report), [1, 1, 0, 2]);
        let pairs = &report["execution"]["pairs"];
        assert_eq!(pairs[0]["requirement"], "req:app/fr-001#1");
    }
}

// [test:execution/fr-005#1]
#[test]
fn every_pair_is_shown_with_its_targets() {
    let project = fixture("cases");
    let result = project.run(&["verify", "--html-report", "report.html"]);
    let text = result.assert_code(0).stdout();
    for part in [
        "app/fr-001#1   app::a starts_the_program   passed   hit\n  \
         hit       src/lib.rs:3   double\n",
        "app/fr-002#1   app::a skips_the_code_when_repeated   flaky, passed when repeated   miss\n  \
         miss      src/lib.rs:17   Counter::increase\n",
        "unknown   src/lib.rs:40: the tag is not immediately before a function\n",
        "execution   4 hit, 2 miss, 6 unknown of 12: 33.3%\n",
    ] {
        assert!(text.contains(part), "{part} missing in {text}");
    }
    let html = project.read("report.html");
    for part in [
        "Execution evidence",
        "Counter::increase",
        "no code is linked",
    ] {
        assert!(html.contains(part), "{part} missing in {html}");
    }

    // from another directory, the paths are still valid
    let result = project.run_in("src", &["verify"]);
    let text = result.assert_code(0).stdout();
    assert!(text.contains(" lib.rs:3   double"), "{text}");
}

// [test:execution/fr-006#1]
mod a_minimum {
    use super::*;

    #[test]
    fn is_compared_with_the_exact_share() {
        let project = fixture("gap");
        for (minimum, code) in [("0", 0), ("50", 0), ("50.01", 1), ("51", 1), ("100", 1)] {
            let result = verify(&project, &["--min-hit-percent", minimum]);
            let report = result.assert_code(code).json();
            assert_eq!(report["ok"], code == 0);
            assert_eq!(report["execution"]["ok"], code == 0);
            // every test passed, whatever it executed
            assert_eq!(report["summary"]["verified"], 1);
        }
        project.run(&["trace"]).assert_code(0);
        let result = project.run(&["verify", "--min-hit-percent", "51"]);
        let text = result.assert_code(1).stdout();
        let line = "1 hit, 1 miss, 0 unknown of 2: 50.0%, minimum 51% not met";
        assert!(text.contains(line), "{text}");
    }

    #[test]
    fn can_be_set_for_a_profile() {
        let project = fixture("gap");
        let settings = "[verify.evidence]\npath = \"evidence\"\n\
                        [profiles.ci.verify.evidence]\nmin_hit_percent = 51\n";
        project.write("specknit.toml", settings);
        verify(&project, &[]).assert_code(0);
        verify(&project, &["--profile", "ci"]).assert_code(1);
        verify(&project, &["--profile", "ci", "--min-hit-percent", "50"]).assert_code(0);
        let result = project.run(&["check", "--profile", "ci"]);
        assert!(result.stdout().contains("min_hit_percent = 51"), "{result}");
    }

    #[test]
    fn is_not_easier_to_meet_without_evidence() {
        let project = fixture("gap");
        let early = "app-it-doubles-returns_early-1";
        let early = project.path().join(run_directory(&project)).join(early);
        std::fs::remove_file(early.join("coverage.json")).unwrap();
        let report = verify(&project, &["--min-hit-percent", "51"]);
        let report = report.assert_code(1).json();
        assert_eq!(counts(&report), [1, 0, 1, 2]);
        let pair = pair(&report, "fr-001", "app::it", "doubles::returns_early");
        assert_unknown(pair, "no coverage was recorded");
        std::fs::remove_dir_all(early).unwrap();
        let report = verify(&project, &["--min-hit-percent", "51"]);
        let report = report.assert_code(1).json();
        assert_eq!(counts(&report), [1, 0, 1, 2]);
    }

    #[test]
    fn counts_tests_that_did_not_pass() {
        let project = fixture("gap");
        edit(&project, REPORT, "doubles::returns_early", "doubles::gone");
        let report = verify(&project, &[]).assert_code(1).json();
        let missing = pair(&report, "fr-001", "app::it", "doubles::returns_early");
        assert_unknown(missing, "only a passing attempt counts");
        // the case without a declaration is one of the module as well
        assert_eq!(counts(&report), [1, 0, 2, 3]);

        // a tag that belongs to no test
        project.write("tests/it.rs", ["// [test:", "app/fr-001#1]\n"].concat());
        let report = verify(&project, &[]).assert_code(1).json();
        assert_eq!(counts(&report), [0, 0, 1, 1]);
        let pair = &report["execution"]["pairs"][0];
        assert_unknown(pair, "not at a test function");
        assert_eq!(pair["name"], Value::Null);
    }

    #[test]
    fn is_not_met_by_nothing() {
        let project = fixture("gap");
        project.write(
            "specs/001-app/spec.md",
            "`req:app/fr-001#1`\n\nNeeds: impl\n",
        );
        project.write("tests/it.rs", "");
        verify(&project, &[]).assert_code(0);
        let result = verify(&project, &["--min-hit-percent", "0"]);
        let report = result.assert_code(1).json();
        assert_eq!(report["execution"]["summary"]["hit_percent"], Value::Null);
        let result = project.run(&["verify"]);
        assert!(result.stdout().contains("0 unknown of 0: N/A"), "{result}");
    }
}

// [test:execution/fr-007#1]
mod unusable_evidence {
    use super::*;

    #[test]
    fn is_a_failure() {
        let project = fixture("gap");
        let refused = |options: &[&str], part: &str| {
            let result = verify(&project, options);
            assert_eq!(result.assert_code(2).stdout(), "");
            assert!(result.stderr().contains(part), "{part} missing in {result}");
        };
        refused(&["--evidence", "nowhere"], "nowhere");
        for value in ["-1", "101", "half", "1.234"] {
            let option = format!("--min-hit-percent={value}");
            refused(&[&option], "0 to 100");
        }

        let attempt = run_directory(&project).join("app-it-doubles-calls_the_code-1");
        let coverage = project.read(attempt.join("coverage.json"));
        for content in [
            "",
            "{}",
            "{\"type\": \"other\", \"data\": []}",
            &coverage[..99],
        ] {
            project.write(attempt.join("coverage.json"), content);
            refused(&[], "coverage.json");
        }
        project.write(attempt.join("coverage.json"), coverage);
        edit(&project, attempt.join("attempt"), "NEXTEST_ATTEMPT=1", "");
        refused(&[], "NEXTEST_ATTEMPT is missing");

        for (settings, part) in [
            ("min_hit_percent = 50", "without a `path`"),
            ("path = \"evidence\"\nmin_hit_percent = 101", "0 to 100"),
            ("path = \"../evidence\"", "inside the project"),
        ] {
            project.write("specknit.toml", format!("[verify.evidence]\n{settings}\n"));
            refused(&[], part);
        }
        project.write("specknit.toml", "");
        refused(&["--min-hit-percent", "50"], "--evidence");
    }

    #[test]
    fn is_named_in_the_order_of_the_pairs() {
        let project = fixture("gap");
        repeat(&project, 20);
        let report = verify(&project, &[]).assert_code(0).json();
        let pairs = report["execution"]["pairs"].as_array().unwrap();
        let names = pairs.iter().map(|pair| pair["name"].as_str().unwrap());
        // Without the two recorded tests, whose directories have another name.
        let names: Vec<_> = names
            .filter_map(|name| name.strip_prefix("doubles::"))
            .filter(|name| name.ends_with(|end: char| end.is_ascii_digit()))
            .collect();
        assert_eq!(names.len(), 40);
        for name in &names[3..] {
            let file = run_directory(&project).join(name).join("coverage.json");
            project.write(file, "{}");
        }
        let first = format!("{}/coverage.json", names[3]);
        for _ in 0..5 {
            let result = verify(&project, &[]);
            let error = result.assert_code(2).stderr();
            assert!(error.contains(&first), "{first} missing in {error}");
        }
    }
}

// [test:execution/fr-008#1]
mod the_files_of_a_test {
    use super::*;

    /// What `coverage-files` says about the recorded run.
    fn listed(project: &Sandbox) -> CliResult {
        let run = run_directory(project);
        let id = run.file_name().unwrap().to_str().unwrap();
        project.run(&["coverage-files", "--run-id", id])
    }

    #[test]
    fn are_those_with_the_linked_code() {
        let project = fixture("gap");
        let code = real(&project.path().join("src/lib.rs"));
        let line = |test: &str| format!("app::it\tdoubles::{test}\t1\t{}\n", code.display());
        let expected = line("calls_the_code") + &line("returns_early");
        assert_eq!(listed(&project).assert_code(0).stdout(), expected);

        // without code, the attempt is still listed
        edit(&project, "src/lib.rs", "[impl:app/fr-001#1]", "");
        let text = listed(&project);
        let text = text.assert_code(0).stdout();
        assert!(text.contains("doubles::returns_early\t1\t\n"), "{text}");
    }

    #[test]
    fn are_enough_for_the_same_result() {
        for name in ["gap", "cases"] {
            let project = fixture(name);
            let complete = verify(&project, &[]).assert_code(0).json();
            let list = listed(&project);
            let list = list.assert_code(0).stdout();
            let run = project.path().join(run_directory(&project));
            for entry in std::fs::read_dir(run).unwrap() {
                let directory = entry.unwrap().path();
                let attempt = std::fs::read_to_string(directory.join("attempt")).unwrap();
                let value = |name: &str| {
                    let mut lines = attempt.lines();
                    lines.find_map(|line| line.strip_prefix(name)).unwrap()
                };
                let [binary, test] = ["NEXTEST_BINARY_ID=", "NEXTEST_TEST_NAME="].map(value);
                let number = value("NEXTEST_ATTEMPT=");
                let start = format!("{binary}\t{test}\t{number}\t");
                let files = list.lines().filter_map(|line| line.strip_prefix(&start));
                let files: Vec<&str> = files.collect();
                let coverage = directory.join("coverage.json");
                if files.is_empty() {
                    let _ = std::fs::remove_file(coverage);
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(&coverage) else {
                    continue;
                };
                let mut export: Value = serde_json::from_str(&text).unwrap();
                let found = export["data"][0]["files"].as_array_mut().unwrap();
                found.retain(|file| files.contains(&file["filename"].as_str().unwrap()));
                std::fs::write(coverage, export.to_string()).unwrap();
            }
            let reduced = verify(&project, &[]).assert_code(0).json();
            assert_eq!(reduced, complete, "{name}");
        }
    }

    #[test]
    fn need_the_report_of_this_run_and_no_other() {
        let project = fixture("gap");
        project.write(
            "specknit.toml",
            "[[verify.reports]]\nrunner = \"nextest\"\n[[verify.reports]]\nrunner = \"specknit\"\n\
             results = \"missing\"\n",
        );
        let text = listed(&project);
        assert!(text.assert_code(0).stdout().contains("returns_early"));

        let other = project.run(&["coverage-files", "--run-id", "other"]);
        assert_eq!(other.assert_code(2).stdout(), "");
        assert!(other.stderr().contains("the run other"), "{other}");
        std::fs::remove_file(project.path().join(REPORT)).unwrap();
        let missing = listed(&project);
        assert_eq!(missing.assert_code(2).stdout(), "");
        assert!(missing.stderr().contains("junit.xml"), "{missing}");
    }
}
