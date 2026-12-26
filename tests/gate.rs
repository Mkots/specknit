//! `specknit gate`: one verdict over everything that is known.

mod common;

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use common::evidence::fixture;
use common::example::edit;
use common::report::Report;
use common::review::approve;
use common::shop::*;
use common::{CliResult, Sandbox, field, tag};
use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};

/// Something that happens to a project.
type Step<'a> = &'a dyn Fn(&Sandbox);

/// Every file of the project with its content.
fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut open = vec![dir.to_path_buf()];
    while let Some(dir) = open.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                open.push(path);
            } else {
                found.insert(path.clone(), std::fs::read(path).unwrap());
            }
        }
    }
    found
}

// [test:gate/fr-001#1]
#[test]
fn the_whole_project_is_evaluated_and_nothing_is_written() {
    let project = shop();
    let before = files(project.path());
    for args in [&["gate"][..], &["gate", "--profile", "ci", "--json"]] {
        project.run(args).assert_code(0);
    }
    results(&project, "failed", "passed");
    let failed = files(project.path());
    project.run(&["gate"]).assert_code(1);
    assert_eq!(files(project.path()), failed);

    results(&project, "passed", "passed");
    let report = gate(&project, 0);
    assert_eq!(report["scope"]["requested"], "full");
    assert_eq!(report["scope"]["effective"], "full");
    assert_eq!(report["summary"]["requirements"], 3);
    assert_eq!(report["summary"]["evaluated"], 3);
    assert_eq!(
        states(&report, "req:shop/fr-002#1"),
        ["pass", "pass", "pass", "pass:covered", "pass:current"]
    );
    let keys = |files: &BTreeMap<PathBuf, _>| files.keys().cloned().collect::<Vec<_>>();
    assert_eq!(keys(&files(project.path())), keys(&before));
}

// [test:scale/fr-007#1]
#[test]
fn an_id_at_several_places_and_several_ids_at_one_place_all_count() {
    let project = shop();
    // The second test of FR-001 is also one of FR-002.
    let second = tag("test:shop/fr-001#1") + &tag("test:shop/fr-002#1");
    let second = second + "test(\"pays twice\", () => {\n  expect(3).toBe(3);\n});\n";
    project.write(TESTS, project.read(TESTS) + &second);
    let report = |status| {
        Report::new("vitest", "web", "web")
            .test(&project, "shop.test.ts", "pays", "passed")
            .test(&project, "shop.test.ts", "refunds", "passed")
            .test(&project, "shop.test.ts", "pays twice", status)
            .write(&project);
        let result = gate(&project, 1);
        let findings = result["findings"].as_array().unwrap().iter();
        let failed = findings.filter(|finding| finding["code"] == "tests.failed");
        failed
            .map(|finding| (finding["requirement"].clone(), finding["line"].clone()))
            .collect::<Vec<_>>()
    };
    // Which of the two tests a scenario means is still unknown.
    assert_eq!(report("passed"), []);
    let failed = [
        (json!("req:shop/fr-001#1"), json!(10)),
        (json!("req:shop/fr-002#1"), json!(11)),
    ];
    assert_eq!(report("failed"), failed);

    let verified = project.run(&["verify", "--json"]).json();
    let tags = verified["tags"].as_array().unwrap().iter();
    let tags = tags.map(|tag| (tag["line"].as_u64().unwrap(), tag["verified"] == true));
    let tags: Vec<_> = tags.collect();
    assert_eq!(tags, [(2, true), (6, true), (10, false), (11, false)]);
}

// [test:gate/fr-002#1]
mod the_verdict {
    use super::*;

    /// Break one thing of each kind, all in different requirements or checks.
    fn broken() -> Sandbox {
        let project = shop();
        edit(
            &project,
            "web/shop.ts",
            "impl:shop/fr-003#1",
            "impl:shop/fr-003#2",
        );
        edit(&project, EDGES, "| dismissed |", "| open |");
        edit(
            &project,
            TESTS,
            "expect(2).toBe(2)",
            "expect(2).toBeTruthy()",
        );
        results(&project, "failed", "passed");
        project
    }

    #[test]
    fn names_every_independent_reason_until_it_is_repaired() {
        let all = [
            "trace.uncovered-need",
            "tests.failed",
            "edges.unresolved",
            "review.stale",
        ];
        let repairs: [Step; 4] = [
            &|p| edit(p, "web/shop.ts", "impl:shop/fr-003#2", "impl:shop/fr-003#1"),
            &|p| results(p, "passed", "passed"),
            &|p| edit(p, EDGES, "| open |", "| dismissed |"),
            &|p| approve(p, "shop", DECLINED),
        ];
        let project = broken();
        let report = gate(&project, 1);
        for code in all {
            finding(&report, code);
        }
        for (repaired, repair) in repairs.iter().enumerate() {
            let project = broken();
            repair(&project);
            let report = gate(&project, 1);
            for (at, code) in all.iter().enumerate() {
                let is_there = codes(&report).contains(code);
                assert_eq!(is_there, at != repaired, "{code} after repair {repaired}");
            }
        }
        for repair in repairs {
            repair(&project);
        }
        gate(&project, 0);
    }

    #[test]
    fn is_an_error_if_something_is_unknown_and_keeps_the_defects() {
        let project = broken();
        project.write(REPORT, "{");
        let report = gate(&project, 2);
        assert_eq!(finding(&report, "reports.unusable")["kind"], "error");
        assert_eq!(
            finding(&report, "reports.unusable")["file"],
            ".specknit/results"
        );
        finding(&report, "review.stale");
        finding(&report, "edges.unresolved");
        assert!(!codes(&report).contains(&"tests.no_result"));
        assert_eq!(states(&report, "req:shop/fr-001#1")[1], "error:unknown");
        let text = project.run(&["gate"]);
        text.assert_code(2);
        assert!(
            text.stdout().starts_with(
                "ERROR  nobody knows whether the policy basic is satisfied\nfull  3 of 3"
            ),
            "{text}"
        );

        // the settings themselves
        let project = shop();
        project.write("specknit.toml", "[gate]\nrequire = true\n");
        let report = gate(&project, 2);
        let message = finding(&report, "project.unusable")["message"]
            .as_str()
            .unwrap();
        assert!(message.contains("specknit.toml:2:1"), "{message}");
    }
}

// [test:gate/fr-003#1]
mod the_links {
    use super::*;

    #[test]
    fn are_checked_in_the_whole_project() {
        let project = shop();
        project.write(
            "docs/more.md",
            "# More\n\n`req:more#1`\n\nText.\n\nNeeds: impl\n\n`req:more#1`\n\nAgain.\n",
        );
        project.write("web/more.ts", tag("impl:gone/fr-001#1") + "export {};\n");
        let report = gate(&project, 1);
        let own = |id: Value| -> Vec<&str> {
            let findings = report["findings"].as_array().unwrap().iter();
            let own = findings.filter(|finding| finding["requirement"] == id);
            own.map(|finding| finding["code"].as_str().unwrap())
                .collect()
        };
        assert!(own(json!("req:more#1")).contains(&"trace.duplicate-id"));
        assert!(own(json!("req:more#1")).contains(&"trace.uncovered-need"));
        assert_eq!(own(Value::Null), ["trace.unwanted-item"]);
        let trace = project.run(&["trace", "--json"]);
        trace.assert_code(1);
        let trace = trace.json();
        let defects = trace["items"].as_array().unwrap().iter();
        let defects: usize = defects
            .map(|item| item["defects"].as_array().unwrap().len())
            .sum();
        assert_eq!(report["findings"].as_array().unwrap().len(), defects);
    }

    #[test]
    fn at_another_revision_belong_to_the_requirement() {
        let project = shop();
        edit(&project, SPEC, "`req:shop/fr-003#1`", "`req:shop/fr-003#2`");
        let report = gate(&project, 1);
        for finding in report["findings"].as_array().unwrap() {
            assert_eq!(finding["requirement"], "req:shop/fr-003#2", "{finding}");
        }
        assert_eq!(states(&report, "req:shop/fr-003#2")[0], "fail");
    }

    #[test]
    fn need_the_approvals_of_the_policy() {
        let project = shop();
        project.write(
            "specknit.toml",
            "[approvals]\nenabled = true\nproject = \"shop\"\n\n[approvals.keys]\n\
             ada = \"RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3\"\n\n\
             [[approvals.rules]]\npaths = [\"specs/**/spec.md\"]\nsigners = [\"ada\"]\n",
        );
        let report = gate(&project, 1);
        assert_eq!(codes(&report), ["approval.missing"]);
        assert_eq!(finding(&report, "approval.missing")["file"], SPEC);
        // no repository, so the trusted base cannot be read
        let report = project.run(&["gate", "--json", "--trusted-base", "main"]);
        report.assert_code(2);
        finding(&report.json(), "approval.unusable");
    }
}

// [test:gate/fr-004#1]
mod the_results {
    use super::*;

    #[test]
    fn have_to_be_passed_and_current() {
        let missing = |project: &Sandbox| {
            Report::new("vitest", "web", "web")
                .test(project, "shop.test.ts", "refunds", "passed")
                .write(project);
        };
        let outdated = |project: &Sandbox| {
            let long_ago: Timestamp = "2020-01-01T00:00:00Z".parse().unwrap();
            Report::new("vitest", "web", "web")
                .started(long_ago)
                .test(project, "shop.test.ts", "pays", "passed")
                .test(project, "shop.test.ts", "refunds", "passed")
                .write(project);
        };
        let cases: [(&str, &str, Step); 5] = [
            ("tests.failed", "fail:failed", &|p| {
                results(p, "failed", "passed")
            }),
            ("tests.skipped", "fail:skipped", &|p| {
                results(p, "skipped", "passed")
            }),
            ("tests.failed", "fail:failed", &|p| {
                results(p, "expected-failure", "passed")
            }),
            ("tests.no_result", "fail:no_result", &missing),
            ("tests.outdated", "fail:outdated", &outdated),
        ];
        for (code, state, change) in cases {
            let project = shop();
            change(&project);
            let report = gate(&project, 1);
            assert!(codes(&report).contains(&code), "{code}: {report:#}");
            let [trace, tests, scenarios, edges, review] = states(&report, "req:shop/fr-001#1");
            assert_eq!((trace.as_str(), tests.as_str()), ("pass", state));
            // covered is not passed, and passed is not reviewed
            assert_eq!(scenarios, "fail:open");
            assert_eq!(
                (edges.as_str(), review.as_str()),
                ("pass:covered", "pass:current")
            );
        }
        let project = shop();
        results(&project, "flaky", "passed");
        gate(&project, 0);
    }

    #[test]
    fn of_a_part_of_the_tests_prove_nothing_as_a_whole() {
        let project = shop();
        Report::new("vitest", "web", "web")
            .with("scope", "filtered")
            .test(&project, "shop.test.ts", "pays", "passed")
            .test(&project, "shop.test.ts", "refunds", "passed")
            .write(&project);
        assert_eq!(codes(&gate(&project, 1)), ["tests.partial_run"]);
    }

    #[test]
    fn cannot_be_judged_without_a_report() {
        let project = shop();
        std::fs::remove_dir_all(project.path().join(".specknit")).unwrap();
        let report = gate(&project, 2);
        let none = finding(&report, "reports.missing");
        assert!(none["notes"].to_string().contains("@mkots/specknit-vitest"));
        assert_eq!(states(&report, "req:shop/fr-001#1")[1], "error:unknown");
        assert_eq!(states(&report, "req:shop/fr-003#1")[1], "not_applicable");

        project.write(
            "specknit.toml",
            "[[verify.reports]]\nrunner = \"specknit\"\n",
        );
        finding(&gate(&project, 2), "reports.unusable");

        // reports of two runs
        project.write("specknit.toml", "");
        results(&project, "passed", "passed");
        Report::new("vitest", "other", "web")
            .with("runId", "7")
            .test(&project, "shop.test.ts", "pays", "passed")
            .write(&project);
        let report = gate(&project, 2);
        let message = finding(&report, "reports.unusable")["message"].to_string();
        assert!(message.contains("SPECKNIT_RUN_ID"), "{message}");
    }
}

// [test:gate/fr-005#1]
mod outcomes_and_edge_cases {
    use super::*;

    #[test]
    fn need_a_result_in_each_project() {
        let project = shop();
        edit(
            &project,
            SCENARIOS,
            "test:shop/fr-001 | |",
            "test:shop/fr-001 | phone |",
        );
        approve(&project, "shop", PAID);
        let report = gate(&project, 1);
        assert_eq!(codes(&report), ["scenarios.open"]);
        let notes = &finding(&report, "scenarios.open")["notes"];
        assert!(
            notes
                .to_string()
                .contains("no result for the project phone"),
            "{notes}"
        );
        assert_eq!(
            states(&report, "req:shop/fr-001#1")[1..4],
            ["pass", "fail:open", "pass:covered"]
        );
    }

    #[test]
    fn are_not_settled_by_an_old_decision() {
        let project = shop();
        // the text of the requirement changed after the decision
        edit(&project, SPEC, "refund a payment", "refund a payment twice");
        results(&project, "passed", "passed");
        let report = gate(&project, 1);
        let outdated = codes(&report)
            .iter()
            .filter(|code| **code == "edges.outdated")
            .count();
        assert_eq!(outdated, 2);
        assert_eq!(states(&report, "req:shop/fr-002#1")[3], "fail:outdated");
        assert_eq!(states(&report, "req:shop/fr-001#1")[3], "pass:covered");
    }

    #[test]
    fn do_not_disappear_with_their_scenario() {
        let project = shop();
        edit(
            &project,
            SCENARIOS,
            "| The card is declined | refusal | yes | FR-002 | | test:shop/fr-002 | | no |\n",
            "",
        );
        let report = gate(&project, 1);
        assert_eq!(codes(&report), ["edges.missing", "review.obsolete"]);
        assert_eq!(finding(&report, "edges.missing")["line"], 6);
    }

    #[test]
    fn need_no_test_if_they_are_dismissed_or_do_not_apply() {
        let project = shop();
        edit(
            &project,
            EDGES,
            "| accepted | Nothing is charged | spec.md | | | ",
            "| not applicable | | | No cards | Ada | ",
        );
        edit(&project, SCENARIOS, "refusal | yes |", "refusal | no |");
        std::fs::remove_file(project.path().join(REVIEWS)).unwrap();
        approve(&project, "shop", PAID);
        let report = gate(&project, 0);
        assert_eq!(
            states(&report, "req:shop/fr-002#1")[2..],
            ["not_applicable", "pass:not_applicable", "not_configured"]
        );
    }
}

// [test:gate/fr-006#1]
mod a_review {
    use super::*;

    #[test]
    fn is_not_renewed_by_a_run_or_a_word() {
        let project = shop();
        edit(
            &project,
            TESTS,
            "expect(2).toBe(2)",
            "expect(2).toBeTruthy()",
        );
        edit(
            &project,
            SCENARIOS,
            "test:shop/fr-002 | | no |",
            "test:shop/fr-002 | | yes, Ada |",
        );
        let records = project.read(REVIEWS);
        for _ in 0..2 {
            results(&project, "passed", "passed");
            let report = gate(&project, 1);
            assert_eq!(codes(&report), ["review.stale"]);
            assert_eq!(
                states(&report, "req:shop/fr-002#1"),
                ["pass", "pass", "pass", "pass:covered", "fail:stale"]
            );
            let changes = &finding(&report, "review.stale")["changes"];
            assert_eq!(changes[0]["id"], "test:shop/fr-002");
        }
        assert_eq!(project.read(REVIEWS), records);
    }

    #[test]
    fn has_to_exist_only_if_the_project_says_so() {
        let project = shop();
        std::fs::remove_file(project.path().join(REVIEWS)).unwrap();
        assert_eq!(
            states(&gate(&project, 0), "req:shop/fr-001#1")[4],
            "not_configured"
        );
        project.write(
            "specknit.toml",
            "[scenarios]\nrequire_current_review = true\n",
        );
        let report = gate(&project, 1);
        assert_eq!(codes(&report), ["review.missing", "review.missing"]);
        assert_eq!(states(&report, "req:shop/fr-003#1")[4], "not_configured");
    }

    #[test]
    fn cannot_be_judged_in_a_broken_file() {
        let project = shop();
        project.write(REVIEWS, "{");
        results(&project, "failed", "passed");
        let report = gate(&project, 2);
        assert_eq!(finding(&report, "review.malformed")["file"], REVIEWS);
        finding(&report, "tests.failed");
        assert_eq!(
            states(&report, "req:shop/fr-002#1")[2..],
            ["pass", "pass:covered", "error:unknown"]
        );
    }
}

// [test:gate/fr-007#2]
mod a_document {
    use super::*;

    fn without_documents() -> Sandbox {
        let project = shop();
        for file in [SCENARIOS, EDGES, REVIEWS] {
            std::fs::remove_file(project.path().join(file)).unwrap();
        }
        project
    }

    #[test]
    fn is_optional_unless_the_profile_wants_it() {
        let project = without_documents();
        let report = gate(&project, 0);
        assert_eq!(
            states(&report, "req:shop/fr-001#1")[2..],
            ["not_configured", "not_configured", "not_configured"]
        );
        project.write(
            "specknit.toml",
            "[profiles.ci.gate]\nrequire_scenarios = true\nrequire_edges = true\n",
        );
        gate(&project, 0);
        let ci = project.run(&["gate", "--profile", "ci", "--json"]);
        let report = ci.assert_code(1).json();
        assert_eq!(codes(&report), ["scenarios.required", "edges.required"]);
        assert_eq!(
            states(&report, "req:shop/fr-001#1")[2..4],
            ["fail:missing", "fail:missing"]
        );
        let settings = project.run(&["check", "--profile", "ci"]);
        assert!(
            settings.stdout().contains("gate.require_edges = true"),
            "{settings}"
        );
        // the shared table counts for both
        project.write("specknit.toml", "[gate]\nrequire_edges = true\n");
        assert_eq!(codes(&gate(&project, 1)), ["edges.required"]);
    }

    #[test]
    fn that_names_no_case_for_a_requirement_does_not_fail_it() {
        let report = gate(&shop(), 0);
        assert_eq!(
            states(&report, "req:shop/fr-003#1"),
            [
                "pass",
                "not_applicable",
                "not_applicable",
                "not_applicable",
                "not_configured"
            ]
        );
    }

    #[test]
    fn that_cannot_be_read_is_never_skipped() {
        for (file, code) in [
            (SCENARIOS, "scenarios.malformed"),
            (EDGES, "edges.malformed"),
        ] {
            let project = shop();
            project.write(file, "# Nothing\n\n| A | B |\n|---|---|\n| 1 | 2 |\n");
            let report = gate(&project, 2);
            assert_eq!(finding(&report, code)["file"], file);
            assert_eq!(states(&report, "req:shop/fr-001#1")[3], "error:unknown");
        }
    }
}

// [test:gate/fr-008#2]
mod the_report {
    use super::*;

    fn failed() -> Sandbox {
        let project = shop();
        edit(
            &project,
            TESTS,
            "expect(2).toBe(2)",
            "expect(2).toBeTruthy()",
        );
        results(&project, "skipped", "passed");
        project
    }

    #[test]
    fn shows_requirements_with_findings_as_text() {
        let project = failed();
        let result = project.run(&["gate"]);
        assert_eq!(
            result.assert_code(1).stdout(),
            "\
FAIL  policy basic not satisfied
full  3 of 3 requirements evaluated
Changed texts were not looked for, because there is no --revision-base
Removed requirements were not looked for, because there is no --revision-base

req:shop/fr-001#1  trace=pass  tests=skipped  scenarios=open  edges=covered  review=current
  ✘ tests.skipped  test:shop/fr-001#1 was skipped  web/shop.test.ts:2
      web/shop.test.ts pays: skipped
  ✘ scenarios.open  \"The card is charged\" is open  specs/001-shop/scenarios.md:5
      test:shop/fr-001: skipped

req:shop/fr-002#1  trace=pass  tests=pass  scenarios=pass  edges=covered  review=stale
  ✘ review.stale  the review of \"The card is declined\" is about something else than now  specs/001-shop/scenarios.md:6
      Look at the changes, and renew the review if the tests still check the outcome.
      the source of test:shop/fr-002 changed  web/shop.test.ts:7

Warnings
  • reports.not_fingerprinted  only the times of the files say that the results are current: the report does not say which \
files were tested. Raise the reporter @mkots/specknit-vitest or @mkots/specknit-playwright to the version of this specknit, \
and run the tests in a Git repository that has a commit  .specknit/results/web.json

Evidence
  traced               3
  tests passed         1, 1 not, 1 need none
  execution confirmed  not measured
  reviewed             1, 2 not

Summary
  trace      3 pass
  tests      1 fail, 1 pass, 1 not_applicable
  scenarios  1 fail, 1 pass, 1 not_applicable
  edges      2 pass, 1 not_applicable
  review     1 fail, 1 pass, 1 not_configured
  defects    3
  errors     0
  warnings   1
"
        );
    }

    #[test]
    fn has_every_requirement_and_no_time_as_json() {
        let project = failed();
        let text = |result: CliResult| result.assert_code(1).stdout().to_string();
        let first = text(project.run(&["gate", "--json"]));
        assert_eq!(text(project.run(&["gate", "--json"])), first);
        let report: Value = serde_json::from_str(&first).unwrap();
        assert_eq!(report["version"], 1);
        assert_eq!(report["profile"], "local");
        assert_eq!(
            field(&report["requirements"], "id"),
            [
                "req:shop/fr-001#1",
                "req:shop/fr-002#1",
                "req:shop/fr-003#1"
            ]
        );
        assert_eq!(report["summary"]["defects"], 3);
        assert_eq!(report["summary"]["not_evaluated"], 0);
        assert_eq!(
            report["summary"]["checks"]["review"],
            json!({"not_configured": 1, "pass": 1, "fail": 1})
        );
        assert_eq!(report["work"]["reports"], 1);
        assert_eq!(
            finding(&report, "tests.skipped"),
            &json!({
                "code": "tests.skipped", "check": "tests", "kind": "defect",
                "requirement": "req:shop/fr-001#1",
                "message": "test:shop/fr-001#1 was skipped",
                "file": TESTS, "line": 2,
                "notes": ["web/shop.test.ts pays: skipped"],
            })
        );
    }
}

// [test:gate/fr-012#1]
mod the_evidence {
    use super::*;

    fn of<'a>(report: &'a Value, id: &str) -> &'a Value {
        let mut requirements = report["requirements"].as_array().unwrap().iter();
        &requirements.find(|item| item["id"] == id).unwrap()["evidence"]
    }

    #[test]
    fn of_a_test_that_proves_nothing_has_no_review() {
        let project = shop();
        edit(
            &project,
            TESTS,
            "expect(1).toBe(1)",
            "expect(true).toBe(true)",
        );
        for file in [SCENARIOS, EDGES, REVIEWS] {
            std::fs::remove_file(project.path().join(file)).unwrap();
        }
        results(&project, "passed", "passed");
        let report = gate(&project, 0);
        assert_eq!(
            of(&report, "req:shop/fr-001#1"),
            &json!({"traced": "yes", "tested": "yes", "executed": "not_measured", "reviewed": "no"})
        );
        // it needs no test, which is no gap
        assert_eq!(
            of(&report, "req:shop/fr-003#1"),
            &json!({"traced": "yes", "tested": "not_needed", "executed": "not_needed", "reviewed": "no"})
        );
    }

    #[test]
    fn is_the_same_in_every_output() {
        let project = shop();
        edit(
            &project,
            TESTS,
            "expect(2).toBe(2)",
            "expect(2).toBeTruthy()",
        );
        results(&project, "passed", "passed");
        let report = gate(&project, 1);
        assert_eq!(
            report["summary"]["evidence"],
            json!({
                "traced": {"yes": 3},
                "tested": {"yes": 2, "not_needed": 1},
                "executed": {"not_needed": 1, "not_measured": 2},
                "reviewed": {"yes": 1, "no": 2},
            })
        );
        let lines = [
            ("traced", "3"),
            ("tests passed", "2, 1 need none"),
            ("execution confirmed", "not measured"),
            ("reviewed", "1, 2 not"),
        ];
        let args = ["gate", "--html-report", "gate.html", "--github-actions"];
        let text = project.run_with_env(&args, &[("GITHUB_STEP_SUMMARY", "summary.md")]);
        let summary = project.read("summary.md");
        for (kind, counts) in lines {
            let line = format!("\n  {kind:<21}{counts}\n");
            assert!(text.stdout().contains(&line), "{text}");
            assert!(summary.contains(&format!("{kind}: {counts}")), "{summary}");
        }
        let html = project.read("gate.html");
        for row in [
            "<td>Tests passed</td><td>2</td><td></td><td>1</td><td></td><td></td>",
            "<td>Execution confirmed</td><td></td><td></td><td>1</td><td>2</td><td></td>",
            "<td>Reviewed</td><td>1</td><td>2</td><td></td><td></td><td></td>",
        ] {
            assert!(html.contains(row), "{html}");
        }
    }

    #[test]
    fn does_not_depend_on_what_the_policy_demands() {
        let project = shop();
        let before = gate(&project, 0)["summary"]["evidence"].clone();
        project.write(
            "specknit.toml",
            "[policy]\nrequire_passing_tests = true\nrequire_scenarios = true\n",
        );
        assert_eq!(gate(&project, 1)["summary"]["evidence"], before);
    }

    #[test]
    fn of_the_execution_is_measured_or_not() {
        let report = fixture("cases").run(&["gate", "--json"]).json();
        let counts = &report["summary"]["evidence"]["executed"];
        assert_eq!(counts, &json!({"yes": 3, "no": 1, "not_measured": 6}));
    }
}

// [test:gate/fr-009#1]
#[test]
fn the_report_goes_to_other_places_too() {
    let project = shop();
    let publish = |code: i32, outcome: &str| {
        for file in ["summary.md", "outputs"] {
            let _ = std::fs::remove_file(project.path().join(file));
        }
        let result = project.run_with_env(
            &["gate", "--github-actions", "--html-report", "gate.html"],
            &[
                ("GITHUB_STEP_SUMMARY", "summary.md"),
                ("GITHUB_OUTPUT", "outputs"),
            ],
        );
        result.assert_code(code);
        let outputs = project.read("outputs");
        assert!(
            outputs.contains(&format!("outcome={outcome}\n")),
            "{outputs}"
        );
        (project.read("summary.md"), project.read("gate.html"))
    };
    let (summary, html) = publish(0, "clean");
    assert!(
        summary.contains("| requirements | evaluated |"),
        "{summary}"
    );
    assert!(html.contains("Evaluated requirements"));

    results(&project, "failed", "passed");
    let (summary, html) = publish(1, "defects");
    assert!(
        summary.contains("`req:shop/fr-001#1` `tests.failed` at"),
        "{summary}"
    );
    assert!(html.contains("tests.failed"));

    project.write(REPORT, "{");
    let (summary, html) = publish(2, "error");
    assert!(summary.contains("reports.unusable"), "{summary}");
    assert!(html.contains("Could not be evaluated"));
}

// [test:gate/fr-010#1]
#[test]
fn a_result_is_older_than_the_data_of_its_test() {
    let project = shop();
    project.write("web/refund.csv", "2\n");
    edit(
        &project,
        TESTS,
        "expect(2)",
        "expect(read(\"./refund.csv\"))",
    );
    results(&project, "passed", "passed");
    approve(&project, "shop", DECLINED);
    gate(&project, 0);

    project.write("web/refund.csv", "3\n");
    let later = SystemTime::now() + Duration::from_secs(3600);
    let data = project.path().join("web/refund.csv");
    let data = File::options().append(true).open(data).unwrap();
    data.set_modified(later).unwrap();
    approve(&project, "shop", DECLINED);
    let report = gate(&project, 1);
    let codes = field(&report["findings"], "code");
    assert_eq!(codes, ["tests.outdated", "scenarios.open"]);
    let finding = &report["findings"][0];
    assert_eq!(finding["requirement"], "req:shop/fr-002#1");
    let note = finding["notes"][0].as_str().unwrap();
    assert!(note.contains("older than web/refund.csv"), "{note}");

    data.set_modified(SystemTime::now()).unwrap();
    results(&project, "passed", "passed");
    gate(&project, 0);

    // Another run in the same directory was earlier, and has no part in it.
    project.write("web/other.test.ts", "test(\"other\", () => {});\n");
    let earlier = Timestamp::now() + SignedDuration::from_secs(20);
    Report::new("vitest", "other", "web")
        .started(earlier)
        .test(&project, "other.test.ts", "other", "passed")
        .write(&project);
    results(&project, "passed", "passed");
    let between = SystemTime::now() + Duration::from_secs(40);
    data.set_modified(between).unwrap();
    gate(&project, 0);
}

// [test:gate/fr-011#2]
#[test]
fn it_agrees_with_the_other_commands() {
    let project = shop();
    results(&project, "passed", "failed");
    edit(&project, EDGES, "| dismissed |", "| later |");
    edit(&project, TESTS, "toBe(1)", "toBeTruthy()");
    results(&project, "passed", "failed");
    let report = gate(&project, 1);
    let run = |command: &str| {
        let result = project.run(&[command, "--feature", "shop", "--json"]);
        result.json()
    };
    let (scenarios, edges) = (run("scenarios"), run("edges"));
    assert_eq!(
        field(&scenarios["scenarios"], "evidence"),
        ["passed", "open"]
    );
    assert_eq!(scenarios["scenarios"][0]["review"]["state"], "stale");
    assert_eq!(edges["ok"], false);
    let codes = field(&report["findings"], "code");
    for code in ["tests.failed", "scenarios.open", "review.stale"] {
        assert!(codes.contains(&code), "{codes:?}");
    }
    assert!(
        codes.iter().any(|code| code.starts_with("edges.")),
        "{codes:?}"
    );
    let changes = &scenarios["scenarios"][0]["review"]["changes"];
    let mut findings = report["findings"].as_array().unwrap().iter();
    let stale = findings.find(|finding| finding["code"] == "review.stale");
    assert_eq!(stale.unwrap()["changes"], *changes);

    // Each command says the same about each requirement.
    let all = |command: &str| project.run(&[command, "--json"]).json();
    let (verified, matrix, status) = (all("verify"), all("matrix"), all("status"));
    let mut proven = 0;
    for (id, works) in [("fr-001", true), ("fr-002", false)] {
        let id = format!("req:shop/{id}#1");
        let state = if works { "pass" } else { "fail" };
        assert!(states(&report, &id)[1].starts_with(state), "{id}");
        let mut tags = verified["tags"].as_array().unwrap().iter();
        let tag = tags.find(|tag| tag["wanted_by"][0] == *id).unwrap();
        assert_eq!(tag["verified"], works, "{tag:#}");
        let mut rows = matrix["rows"].as_array().unwrap().iter();
        let row = rows.find(|row| row["id"] == *id).unwrap();
        assert_eq!(row["results"] == "passed", works, "{row:#}");
        let explained = project.run(&["explain", &id, "--json"]).json();
        let mut checks = explained["checks"].as_array().unwrap().iter();
        let tests = checks.find(|check| check["check"] == "tests").unwrap();
        assert_eq!(tests["state"] == "pass", works, "{tests:#}");
        proven += u64::from(works);
    }
    assert_eq!(status["verified"]["done"], proven, "{status:#}");
}
