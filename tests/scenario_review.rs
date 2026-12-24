//! Reviews of scenarios that are bound to what a person read.

mod common;

use common::example::{after_the_sources, edit};
use common::{Sandbox, field, tag};
use serde_json::{Value, json};
use specknit::project::Project;
use specknit::runners::RUNNERS;
use specknit::scenarios::{Settings, preview, record};
use specknit::verify::Input;

const CONFIG: &str = "specknit.toml";
const SPEC: &str = "specs/001-wallet/spec.md";
const SCENARIOS: &str = "specs/001-wallet/scenarios.md";
const REVIEWS: &str = "specs/001-wallet/reviews.json";
const TESTS: &str = "web/wallet.test.ts";
const RESULTS: &str = "web/reports/vitest.json";
const PASSWORD: &str = "correct horse";
const BALANCE: &str = "The balance is shown";

/// A wallet whose balance has a test of its own, next to an unrelated one.
fn wallet() -> Sandbox {
    let project = Sandbox::initialized();
    project.write(
        CONFIG,
        format!(
            "[scenarios]\nrequire_current_review = true\n\n\
             [[verify.reports]]\nrunner = \"vitest\"\nroot = \"web\"\nresults = \"{RESULTS}\"\n"
        ),
    );
    project.write(".gitignore", "reports/\n");
    project.write(
        SPEC,
        "# Feature Specification: Wallet\n\n\
         #### FR-001: Balance\n\n`req:wallet/fr-001#1`\n\nThe page MUST show the balance in dollars.\n\n\
         Needs: impl, test\n\n\
         #### FR-002: History\n\n`req:wallet/fr-002#1`\n\nThe page MUST list the payments.\n\n\
         Needs: test\n",
    );
    project.write("specs/001-wallet/contracts/wallet.md", "# Wallet\n");
    table(&project, &[&row(BALANCE, "FR-001", "fr-001")]);
    project.write(
        "web/wallet.ts",
        tag("impl:wallet/fr-001#1") + "export const balance = 1;\n",
    );
    project.write(
        TESTS,
        "import { expect, test } from \"vitest\";\n".to_string()
            + &tag("test:wallet/fr-001#1")
            + "test(\"balance\", () => {\n  expect(balance).toHaveText(\"$100\");\n});\n"
            + &tag("test:wallet/fr-002#1")
            + "test(\"history\", () => {\n  expect(rows).toHaveLength(2);\n});\n",
    );
    passed(&project);
    project
}

fn row(name: &str, requirement: &str, test: &str) -> String {
    format!(
        "| {name} | success | yes | {requirement} | contracts/wallet.md | test:wallet/{test} | | no |"
    )
}

fn table(project: &Sandbox, rows: &[&str]) {
    let header = "| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |\n\
                  |---|---|---|---|---|---|---|---|\n";
    let rows: String = rows.iter().map(|row| format!("{row}\n")).collect();
    project.write(SCENARIOS, format!("# Scenarios\n\n{header}{rows}"));
}

/// Both tests ran after the last change.
fn passed(project: &Sandbox) {
    let test = |title: &str| json!({"ancestorTitles": [], "title": title, "status": "passed", "failureMessages": []});
    let report = json!({
        "startTime": after_the_sources().as_millisecond(),
        "testResults": [{
            "name": project.path().join(TESTS),
            "assertionResults": [test("balance"), test("history")],
        }],
    });
    project.write(RESULTS, report.to_string());
}

/// What the command does after the person said yes.
#[track_caller]
fn approve(project: &Sandbox, scenario: &str) {
    if let Err(error) = try_approve(project, scenario) {
        panic!("{scenario} cannot be approved: {error}");
    }
}

fn try_approve(project: &Sandbox, scenario: &str) -> Result<(), String> {
    let inputs = [Input {
        runner: Some("vitest".into()),
        results: Some(project.path().join(RESULTS)),
        root: project.path().join("web"),
    }];
    let project = Project::at(project.path());
    let settings = Settings::default();
    preview(
        &project,
        Some("wallet"),
        scenario,
        RUNNERS,
        &inputs,
        settings,
    )
    .and_then(|preview| record(&project, &preview))
    .map(|_| ())
    .map_err(|error| error.to_string())
}

/// The report, whatever the evidence is.
#[track_caller]
fn report(project: &Sandbox) -> Value {
    let report = project
        .run(&["scenarios", "--feature", "wallet", "--json"])
        .json();
    assert!(report["scenarios"].is_array());
    report
}

#[track_caller]
fn review(project: &Sandbox, scenario: usize) -> Value {
    report(project)["scenarios"][scenario]["review"].clone()
}

#[track_caller]
fn assert_state(project: &Sandbox, state: &str) -> Value {
    let review = review(project, 0);
    assert_eq!(review["state"], state, "{review:#}");
    review
}

const WEAKER: (&str, &str) = (".toHaveText(\"$100\")", ".toBeVisible()");

// [test:scenario-review/fr-005#1]
mod the_state {
    use super::*;

    #[test]
    fn is_stale_after_an_assertion_was_weakened() {
        let project = wallet();
        table(
            &project,
            &[
                &row(BALANCE, "FR-001", "fr-001"),
                &row("The currency is shown", "FR-001", "fr-001"),
            ],
        );
        let shared = |scenario: &Value| {
            let notes = scenario["notes"].to_string();
            notes.contains("also stands for \\\"The currency is shown\\\"")
        };
        assert!(shared(&report(&project)["scenarios"][0]));
        approve(&project, BALANCE);
        let balance = &report(&project)["scenarios"][0];
        assert_eq!(balance["review"]["state"], "current");
        assert_eq!(balance["evidence"], "passed");

        // another test in the file, and new lines above
        edit(&project, TESTS, "toHaveLength(2)", "toHaveLength(3)");
        edit(&project, TESTS, "import", "// new\n\nimport");
        passed(&project);
        assert_state(&project, "current");

        edit(&project, TESTS, WEAKER.0, WEAKER.1);
        passed(&project);
        let balance = &report(&project)["scenarios"][0];
        assert_eq!(balance["tests"][0]["state"], "passed");
        assert_eq!(balance["evidence"], "unclear");
        assert!(shared(balance));
        let change = json!([{
            "input": "test", "id": "test:wallet/fr-001", "file": TESTS, "line": 5,
            "message": "the source of test:wallet/fr-001 changed",
        }]);
        assert_eq!(balance["review"]["state"], "stale");
        assert_eq!(balance["review"]["changes"], change);

        let result = project.run(&["scenarios", "--feature", "wallet"]);
        for part in [
            "unclear, review stale\n",
            "    test         test:wallet/fr-001  web/wallet.test.ts:4  passed\n",
            "    • review: the source of test:wallet/fr-001 changed  web/wallet.test.ts:5\n",
            "specknit scenarios approve --feature wallet --scenario NAME\n",
            "  review stale         1\n  review missing       1\n",
        ] {
            assert!(
                result.assert_code(1).stdout().contains(part),
                "{part}\n{result}"
            );
        }
        // only a new review helps
        approve(&project, BALANCE);
        assert_state(&project, "current");
        assert_eq!(report(&project)["scenarios"][0]["evidence"], "passed");
    }

    #[test]
    fn does_not_depend_on_places_format_or_results() {
        let project = wallet();
        approve(&project, BALANCE);
        table(
            &project,
            &[
                &row("Payments are listed", "FR-002", "fr-002"),
                &row(BALANCE, "FR-001", "fr-001"),
            ],
        );
        edit(
            &project,
            TESTS,
            "  expect(balance)",
            "    // dollars\n    expect( balance )",
        );
        edit(&project, SPEC, "show the balance", "show\nthe  balance");
        edit(&project, SCENARIOS, "| | no |", "| | yes, Ada |");
        std::fs::remove_file(project.path().join(RESULTS)).unwrap();
        let report = report(&project);
        assert_eq!(report["scenarios"][0]["review"]["state"], "missing");
        let balance = &report["scenarios"][1];
        assert_eq!(balance["review"]["state"], "current", "{balance:#}");
        assert_eq!(balance["evidence"], "open");
        assert_eq!(
            report["reviews"]["summary"],
            json!({"current": 1, "missing": 1})
        );
    }

    #[test]
    fn names_each_input_that_changed() {
        let moved = format!("{}test(\"balance\"", tag("test:wallet/fr-001#1"));
        for (file, from, to, input, message) in [
            (
                SPEC,
                "in dollars",
                "in euros",
                "requirement",
                "the text of req:wallet/fr-001#1 changed at the same revision",
            ),
            (
                SPEC,
                "`req:wallet/fr-001#1`",
                "`req:wallet/fr-001#2`",
                "requirement",
                "the requirement was req:wallet/fr-001#1, now it is req:wallet/fr-001#2",
            ),
            (
                SCENARIOS,
                "| FR-001 |",
                "| FR-009 |",
                "requirement",
                "the requirement was req:wallet/fr-001#1, now FR-009 does not exist",
            ),
            (
                SCENARIOS,
                "| success |",
                "| mobile |",
                "kind",
                "the kind was success",
            ),
            (SCENARIOS, "| yes |", "| no |", "applies", "Applies was yes"),
            (
                SCENARIOS,
                "contracts/wallet.md",
                "",
                "contract",
                "the contract was contracts/wallet.md",
            ),
            (
                SCENARIOS,
                "| | no |",
                "| phone | no |",
                "projects",
                "the list of projects was empty",
            ),
            (
                SCENARIOS,
                "test:wallet/fr-001 |",
                "test:wallet/fr-001, test:wallet/fr-002 |",
                "test",
                "test:wallet/fr-002 was not named",
            ),
            (
                SCENARIOS,
                "test:wallet/fr-001 |",
                "|",
                "test",
                "test:wallet/fr-001 is not named any more",
            ),
            (
                TESTS,
                moved.as_str(),
                "test(\"balance\"",
                "test",
                "test:wallet/fr-001 does not exist any more, it was in web/wallet.test.ts",
            ),
        ] {
            let project = wallet();
            approve(&project, BALANCE);
            edit(&project, file, from, to);
            let review = assert_state(&project, "stale");
            assert_eq!(field(&review["changes"], "input"), [input]);
            assert_eq!(field(&review["changes"], "message"), [message]);
        }
    }

    #[test]
    fn of_a_renamed_scenario_needs_an_id() {
        let project = wallet();
        approve(&project, BALANCE);
        edit(&project, SCENARIOS, BALANCE, "The balance is right");
        let found = report(&project);
        assert_eq!(found["scenarios"][0]["review"]["state"], "missing");
        assert_eq!(found["reviews"]["without_scenario"], json!([BALANCE]));
        // the next review of the feature cleans up
        approve(&project, "The balance is right");
        assert_eq!(report(&project)["reviews"]["without_scenario"], json!([]));

        // an ID that comes later does not cost the review
        edit(&project, SCENARIOS, "| Kind |", "| ID |");
        edit(&project, SCENARIOS, "| success |", "| S1 |");
        let review = assert_state(&project, "stale");
        assert_eq!(field(&review["changes"], "input"), ["kind"]);
        approve(&project, "S1");
        edit(&project, SCENARIOS, "is right", "is wrong");
        let review = assert_state(&project, "stale");
        let message = "the scenario was \"The balance is right\"";
        assert_eq!(field(&review["changes"], "message"), [message]);
        let records: Value = serde_json::from_str(&project.read(REVIEWS)).unwrap();
        assert_eq!(records["reviews"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn is_unverifiable_if_the_records_are_ambiguous() {
        let project = wallet();
        approve(&project, BALANCE);
        let same = row(BALANCE, "FR-001", "fr-001");
        table(&project, &[&same, &same]);
        let review = assert_state(&project, "unverifiable");
        let reason = "the review also fits line 6; give each scenario an ID of its own";
        assert_eq!(review["reasons"], json!([reason]));
    }

    #[test]
    fn is_not_shown_before_it_is_used() {
        let project = wallet();
        project.write(CONFIG, project.read(CONFIG).replace("= true", "= false"));
        let found = report(&project);
        assert!(found.get("reviews").is_none(), "{found:#}");
        assert!(found["scenarios"][0].get("review").is_none(), "{found:#}");
        let result = project.run(&["scenarios", "--feature", "wallet"]);
        let text = result.assert_code(0).stdout();
        assert!(text.contains("tests passed, not reviewed\n"), "{result}");
        assert!(!text.contains("review missing"), "{result}");
    }
}

// [test:scenario-review/fr-004#1]
#[test]
fn a_test_that_cannot_be_isolated_is_not_guessed() {
    let source = "test(\"balance\", () => {\n  expect(balance).toHaveText(\"$100\");\n});";
    for (code, reason) in [
        (
            "test.each([1])(\"balance %i\", (n) => {});",
            "only a run can name the test at the tag (line 3)",
        ),
        (
            "test(\"balance\", checkBalance);",
            "the test does not contain its body (line 3)",
        ),
        (
            "const balance = 1;",
            "the tag is not at a test or a suite of tests",
        ),
    ] {
        let project = wallet();
        approve(&project, BALANCE);
        edit(&project, TESTS, source, code);
        let reason = format!("test:wallet/fr-001: its source is not certain, because {reason}");
        let known = assert_state(&project, "unverifiable");
        assert_eq!(known["reasons"], json!([reason]));
        let error = try_approve(&project, BALANCE).unwrap_err();
        assert!(error.contains(&reason), "{error}");
        // also before the first review
        std::fs::remove_file(project.path().join(REVIEWS)).unwrap();
        assert_state(&project, "unverifiable");
    }
    // two tests with the same tag
    let project = wallet();
    let twice = tag("test:wallet/fr-001#1") + "test(\"again\", () => {});\n";
    project.write(TESTS, project.read(TESTS) + &twice);
    let review = assert_state(&project, "unverifiable");
    assert!(review.to_string().contains("two tests have the tag"));
}

#[test]
fn rust_tests_can_be_reviewed() {
    let project = Sandbox::initialized();
    project.write(CONFIG, "[scenarios]\nrequire_current_review = true\n");
    project.write(
        "Cargo.toml",
        "[package]\nname = \"wallet\"\nedition = \"2024\"\n\n[workspace]\n",
    );
    project.write(
        "src/lib.rs",
        "#[cfg(test)]\nmod tests {\n    ".to_string()
            + &tag("test:wallet/fr-001#1")
            + "    #[test]\n    fn balance() {\n        assert_eq!(1, 1);\n    }\n\n    fn other() {}\n}\n",
    );
    project.write(
        SPEC,
        "`req:wallet/fr-001#1`\n\nThe balance.\n\nNeeds: test\n",
    );
    table(&project, &[&row(BALANCE, "FR-001", "fr-001")]);
    let approve = || {
        let inputs = [Input {
            runner: None,
            results: None,
            root: project.path().to_path_buf(),
        }];
        let project = Project::at(project.path());
        let settings = Settings::default();
        let preview = preview(
            &project,
            Some("wallet"),
            BALANCE,
            RUNNERS,
            &inputs,
            settings,
        );
        record(&project, &preview.unwrap()).unwrap();
    };
    approve();
    let records: Value = serde_json::from_str(&project.read(REVIEWS)).unwrap();
    let test = &records["reviews"][0]["tests"][0];
    assert_eq!(test["name"], json!(["tests", "balance"]));
    edit(
        &project,
        "src/lib.rs",
        "fn other() {}",
        "/* 1 */ fn other() { }",
    );
    assert_state(&project, "current");
    edit(&project, "src/lib.rs", "assert_eq!(1, 1)", "assert!(true)");
    assert_state(&project, "stale");
}

// [test:scenario-review/fr-002#1]
#[test]
fn a_scenario_is_selected_by_name_or_id() {
    let project = wallet();
    let error = try_approve(&project, "The balance").unwrap_err();
    assert!(
        error.contains("no scenario is called \"The balance\""),
        "{error}"
    );
    assert!(error.contains(BALANCE), "{error}");

    let same = row(BALANCE, "FR-001", "fr-001");
    table(&project, &[&same, &same]);
    let error = try_approve(&project, BALANCE).unwrap_err();
    assert!(error.contains("fits the lines 5, 6"), "{error}");
    assert!(error.contains("add a column ID"), "{error}");

    let row = |id: &str| format!("| {BALANCE} | {id} | yes | FR-001 | test:wallet/fr-001 |\n");
    let header = "| Scenario | ID | Applies | Requirement | Tests |\n|---|---|---|---|---|\n";
    project.write(SCENARIOS, format!("{header}{}{}", row("S1"), row("`S2`")));
    approve(&project, "S2");
    assert_eq!(review(&project, 0)["state"], "missing");
    assert_eq!(review(&project, 1)["state"], "current");
    project.write(SCENARIOS, format!("{header}{}{}", row("S1"), row("S1")));
    assert!(try_approve(&project, "S1").is_err());

    // what does not apply has no outcome to confirm
    for answer in ["no", "?"] {
        let project = wallet();
        edit(&project, SCENARIOS, "| yes |", &format!("| {answer} |"));
        let error = try_approve(&project, BALANCE).unwrap_err();
        assert!(error.contains("Applies does not say `yes`"), "{error}");
    }
}

// [test:scenario-review/fr-003#1]
#[test]
fn the_record_holds_what_was_reviewed_and_no_more() {
    let project = wallet();
    edit(
        &project,
        SCENARIOS,
        "| | no |",
        "| phone, desktop | yes, Ada |",
    );
    approve(&project, BALANCE);
    let text = project.read(REVIEWS);
    let mut records: Value = serde_json::from_str(&text).unwrap();
    let mut fingerprint = |pointer: &str| {
        let value = records.pointer_mut(pointer).unwrap().take();
        let hash = value.as_str().unwrap().strip_prefix("sha256:").unwrap();
        hash.to_string()
    };
    // If a dependency or a change of the normalization gives other values, all
    // recorded reviews become stale. That needs a new version of the file.
    assert_eq!(
        fingerprint("/reviews/0/requirement/text"),
        "5393e9aaac7a1c066b46186d21776c22d90cb67dad4338699f15bf372508af6d"
    );
    assert_eq!(
        fingerprint("/reviews/0/tests/0/source"),
        "6c4683cd007c6d6c2975505a1317f041984f782a93824d42587bfb21cdab1f7c"
    );
    let expected = json!({
        "version": 1,
        "reviews": [{
            "scenario": BALANCE,
            "kind": "success",
            "applies": "yes",
            "requirement": {"id": "req:wallet/fr-001#1", "text": null},
            "contract": "contracts/wallet.md",
            "projects": ["desktop", "phone"],
            "tests": [{
                "id": "test:wallet/fr-001", "file": TESTS, "name": ["balance"], "source": null,
            }],
        }],
    });
    assert_eq!(records, expected);
    approve(&project, BALANCE);
    assert_eq!(project.read(REVIEWS), text);
}

// [test:scenario-review/fr-009#1]
#[test]
fn a_file_that_cannot_be_trusted_is_an_error() {
    let project = wallet();
    let other = row("Payments are listed", "FR-002", "fr-002");
    table(&project, &[&other, &row(BALANCE, "FR-001", "fr-001")]);
    approve(&project, "Payments are listed");
    approve(&project, BALANCE);
    let text = project.read(REVIEWS);
    let records: Value = serde_json::from_str(&text).unwrap();
    let names = field(&records["reviews"], "scenario");
    assert_eq!(names, ["Payments are listed", BALANCE]);
    let twice = text.replace("Payments are listed", BALANCE);

    for (broken, reason) in [
        (
            text.replace("\"version\": 1", "\"version\": 2"),
            "has version 2",
        ),
        (text.replace("\"kind\"", "\"sort\""), "unknown field `sort`"),
        (twice, "has two reviews of"),
        ("<<<<<<< HEAD\n".to_string(), "expected value"),
    ] {
        project.write(REVIEWS, broken);
        let result = project.run(&["scenarios", "--feature", "wallet"]);
        let message = result.assert_code(2).stderr();
        assert!(
            message.contains(REVIEWS) && message.contains(reason),
            "{result}"
        );
        assert!(try_approve(&project, BALANCE).is_err());
    }
}

// [test:scenario-review/fr-001#1]
mod only_a_person {
    use super::*;

    const APPROVE: [&str; 6] = [
        "scenarios",
        "approve",
        "--feature",
        "wallet",
        "--scenario",
        BALANCE,
    ];

    #[test]
    fn sees_what_is_recorded() {
        let project = wallet();
        let result = project.run(&[&APPROVE[..], &["--preview"]].concat());
        let text = result.assert_code(0).stdout();
        for part in [
            "scenario     The balance is shown\n",
            "contract     contracts/wallet.md\n",
            "\nreq:wallet/fr-001#1  FR-001: Balance  specs/001-wallet/spec.md:5\n",
            "    The page MUST show the balance in dollars.\n",
            "\ntest:wallet/fr-001  web/wallet.test.ts:3  passed\n    3 | test(\"balance\", () => {\n",
            "    4 |   expect(balance).toHaveText(\"$100\");\n",
        ] {
            assert!(text.contains(part), "{part}\n{result}");
        }
        assert!(!text.contains("history"), "{result}");
        approve(&project, BALANCE);
        let before = project.read(REVIEWS);
        edit(&project, TESTS, WEAKER.0, WEAKER.1);
        let result = project.run(&[&APPROVE[..], &["--preview", "--json"]].concat());
        let preview = result.assert_code(0).json();
        assert_eq!(preview["review"]["state"], "stale");
        assert!(preview["tests"][0]["source"].to_string().contains(WEAKER.1));
        // neither the preview nor a report renews it
        passed(&project);
        report(&project);
        assert_eq!(project.read(REVIEWS), before);
    }

    #[test]
    fn can_confirm_it() {
        if !cfg!(target_os = "linux") {
            return;
        }
        let project = wallet();
        let recorded = || project.path().join(REVIEWS).exists();
        let binary = env!("CARGO_BIN_EXE_specknit");
        // `setsid` takes the terminal away, if the tests have one
        let args = [&["--wait", binary], &APPROVE[..]].concat();
        let result = project.run_program("setsid", &args);
        let message = result.assert_code(2).stderr();
        assert!(
            message.contains("cannot ask for the confirmation"),
            "{result}"
        );
        assert!(message.contains("a person has to run"), "{result}");
        assert!(!recorded());

        // `script` gives it one
        let command = format!("'{binary}' {} '{BALANCE}'", APPROVE[..5].join(" "));
        let answer = |answer: &str| {
            let line = format!("printf '{answer}\\n' | script -qec \"{command}\" /dev/null");
            project.run_program("sh", &["-c", &line])
        };
        for refusal in ["no", ""] {
            let result = answer(refusal);
            assert!(
                result
                    .assert_code(2)
                    .stdout()
                    .contains("nothing was recorded"),
                "{result}"
            );
            assert!(!recorded());
        }
        let result = answer("yes");
        let text = result.assert_code(0).stdout();
        assert!(text.contains("toHaveText"), "{result}");
        assert!(
            text.contains("Commit it together with the tests"),
            "{result}"
        );
        assert_state(&project, "current");
    }
}

// [test:scenario-review/fr-006#1]
#[test]
fn the_column_reviewed_counts_unless_current_reviews_are_required() {
    let project = wallet();
    let required = project.read(CONFIG);
    let other = row("The currency is shown", "FR-001", "fr-001");
    table(&project, &[&row(BALANCE, "FR-001", "fr-001"), &other]);
    edit(
        &project,
        SCENARIOS,
        "| | no |\n| The",
        "| | yes, Ada |\n| The",
    );
    let evidence = || {
        let report = report(&project);
        let balance = &report["scenarios"][0];
        assert_eq!(balance["reviewed"], true);
        assert_eq!(balance["review_note"], "yes, Ada");
        balance["evidence"].clone()
    };
    // the note stays visible and is no review
    assert_eq!(evidence(), "unclear");
    assert_state(&project, "missing");
    let result = project.run(&["scenarios", "--feature", "wallet"]);
    assert!(result.stdout().contains("Reviewed: yes, Ada\n"), "{result}");
    assert!(!project.path().join(REVIEWS).exists());

    project.write(CONFIG, required.replace("= true", "= false"));
    assert_eq!(evidence(), "passed");
    // a stale record is shown and changes nothing
    approve(&project, BALANCE);
    edit(&project, TESTS, WEAKER.0, WEAKER.1);
    passed(&project);
    assert_state(&project, "stale");
    assert_eq!(evidence(), "passed");
    let check = project.run(&["check"]);
    assert!(
        !check.stdout().contains("require_current_review"),
        "{check}"
    );

    project.write(CONFIG, required);
    passed(&project);
    assert_eq!(evidence(), "unclear");
    let check = project.run(&["check"]);
    assert!(
        check
            .stdout()
            .contains("scenarios.require_current_review = true"),
        "{check}"
    );
    // a profile cannot switch it off
    let weaker = "\n[profiles.ci.scenarios]\nrequire_current_review = false\n";
    project.write(CONFIG, project.read(CONFIG) + weaker);
    project.run(&["check"]).assert_code(2);
}

// [test:scenario-review/fr-007#1]
#[test]
fn a_protected_record_counts_once_it_is_signed() {
    let project = wallet();
    let pair = minisign::KeyPair::generate_encrypted_keypair(
        minisign::KeyAlgorithm::Ed25519,
        Some(PASSWORD.to_string()),
    )
    .unwrap();
    let keys = tempfile::tempdir().unwrap();
    let key = keys.path().join("minisign.key");
    std::fs::write(&key, pair.sk.to_box(None).unwrap().into_string()).unwrap();
    let policy = format!(
        "\n[approvals]\nenabled = true\nproject = \"wallet\"\n\n[approvals.keys]\nada = \"{}\"\n\n\
         [[approvals.rules]]\npaths = [\"specs/*/reviews.json\"]\nsigners = [\"ada\"]\n",
        pair.pk.to_base64()
    );
    let without = project.read(CONFIG);
    project.write(CONFIG, without.clone() + &policy);
    approve(&project, BALANCE);
    let reasons = |review: &Value| review["reasons"].to_string();
    let review = assert_state(&project, "unverifiable");
    assert!(reasons(&review).contains("no signature"), "{review:#}");
    project.run(&["check"]).assert_code(1);

    let sign = || {
        let root = Project::at(project.path());
        let config = specknit::config::Config::load(&root, Default::default(), RUNNERS).unwrap();
        let files = [project.path().join(REVIEWS)];
        let ask = |_: &std::path::Path| Ok(PASSWORD.to_string());
        specknit::approval::approve(&root, config.approvals.as_ref(), &files, &key, ask).unwrap();
    };
    sign();
    assert_state(&project, "current");
    project.run(&["check"]).assert_code(0);

    // a forged record has the fingerprints of the weaker test
    edit(&project, TESTS, WEAKER.0, WEAKER.1);
    assert_state(&project, "stale");
    approve(&project, BALANCE);
    let review = assert_state(&project, "unverifiable");
    assert!(reasons(&review).contains("is not approved"), "{review:#}");
    // a link to the feature is no way around the policy
    #[cfg(unix)]
    {
        sign();
        assert_state(&project, "current");
        let specs = project.path().join("specs");
        std::fs::rename(specs.join("001-wallet"), project.path().join("elsewhere")).unwrap();
        std::os::unix::fs::symlink("../elsewhere", specs.join("001-wallet")).unwrap();
        let review = &report(&project)["scenarios"][0]["review"];
        assert!(
            reasons(review).contains("is a link to a directory"),
            "{review:#}"
        );
        std::fs::remove_file(specs.join("001-wallet")).unwrap();
        std::fs::rename(project.path().join("elsewhere"), specs.join("001-wallet")).unwrap();
    }
    // without the policy, nobody can tell
    project.write(CONFIG, without);
    assert_state(&project, "current");
}
