//! `policy` in `specknit.toml`: what the gate demands of each requirement.

mod common;

use common::evidence::fixture;
use common::example::edit;
use common::shop::*;
use common::{Sandbox, field};
use serde_json::Value;

const CONFIG: &str = "specknit.toml";
const PAY: &str = "req:shop/fr-001#1";
const HELP: &str = "req:shop/fr-003#1";

/// The shop with these settings. Its results are newer than they are.
fn with(config: &str) -> Sandbox {
    let project = shop();
    project.write(CONFIG, config);
    project
}

/// The shop without a scenario, an edge case or a review.
fn without_documents(config: &str) -> Sandbox {
    let project = with(config);
    for file in [SCENARIOS, EDGES, REVIEWS] {
        std::fs::remove_file(project.path().join(file)).unwrap();
    }
    project
}

/// The codes of a list of findings about one requirement.
#[track_caller]
fn about<'a>(report: &'a Value, list: &str, id: &str) -> Vec<&'a str> {
    let findings = report[list].as_array().unwrap().iter();
    let own = findings.filter(|finding| finding["requirement"] == id);
    own.map(|finding| finding["code"].as_str().unwrap())
        .collect()
}

#[track_caller]
fn refused(config: &str) -> String {
    let project = Sandbox::initialized();
    project.write(CONFIG, config);
    let result = project.run(&["check"]);
    result.assert_code(2).stderr().to_string()
}

const TESTS_RULE: &str = "policy.tests";
const SCENARIOS_RULE: &str = "policy.scenarios";
const EDGES_RULE: &str = "policy.edges";
const REVIEW_RULE: &str = "policy.review";

// [test:policy/fr-001#4]
mod a_level {
    use super::*;

    #[test]
    fn has_the_rules_of_the_table() {
        let error = |rules: &[&str]| -> Vec<String> {
            let mut rules: Vec<_> = rules.iter().map(ToString::to_string).collect();
            rules.sort();
            rules
        };
        let standard = [
            "require_passing_tests",
            "require_removal_record",
            "require_revision_on_change",
            "require_scenarios",
            "require_exemption_reason",
        ];
        let strict = [
            &standard[..],
            &[
                "require_edges",
                "require_current_review",
                "require_resolved_dependencies",
                "require_approved_policy",
            ],
        ]
        .concat();
        for (level, errors, warnings) in [
            (
                "basic",
                error(&["require_removal_record"]),
                error(&[
                    "require_resolved_dependencies",
                    "require_exemption_reason",
                    "require_revision_on_change",
                ]),
            ),
            (
                "standard",
                error(&standard),
                error(&["require_resolved_dependencies", "require_approved_policy"]),
            ),
            ("strict", error(&strict), error(&[])),
        ] {
            let project = Sandbox::initialized();
            project.write(CONFIG, format!("policy = \"{level}\"\n"));
            let report = project.run(&["check", "--json"]).json();
            let policy = &report["config"]["policy"];
            assert_eq!(policy["level"], level);
            let with = |strength: &str| -> Vec<String> {
                let rules = policy["rules"].as_object().unwrap().iter();
                let rules = rules.filter(|(_, rule)| rule["strength"] == strength);
                let mut rules: Vec<_> = rules.map(|(name, _)| name.clone()).collect();
                rules.sort();
                rules
            };
            assert_eq!(with("error"), errors, "{level}");
            assert_eq!(with("warning"), warnings, "{level}");
            assert_eq!(policy["rules"].as_object().unwrap().len(), 10);
        }
        let message = refused("policy = \"lax\"\n");
        assert!(message.contains(":1:10: "), "{message}");
        assert!(message.contains("`lax`"), "{message}");
    }

    #[test]
    fn decides_what_a_requirement_needs() {
        for (level, code, pay, help) in [
            ("basic", 0, &[][..], &[][..]),
            (
                "standard",
                1,
                &[SCENARIOS_RULE],
                &[TESTS_RULE, SCENARIOS_RULE],
            ),
            (
                "strict",
                1,
                &[SCENARIOS_RULE, EDGES_RULE, REVIEW_RULE],
                &[TESTS_RULE, SCENARIOS_RULE, EDGES_RULE, REVIEW_RULE],
            ),
        ] {
            let project = without_documents(&format!(
                "[policy]\nrequire_removal_record = false\n[profiles.ci.policy]\nlevel = \"{level}\"\nrequire_revision_on_change = \"warning\"\nrequire_approved_policy = false\n"
            ));
            gate(&project, 0);
            let result = project.run(&["gate", "--profile", "ci", "--json"]);
            let report = result.assert_code(code).json();
            assert_eq!(about(&report, "findings", PAY), pay, "{level}");
            assert_eq!(about(&report, "findings", HELP), help, "{level}");
        }
    }

    #[test]
    fn cannot_switch_off_what_always_counts() {
        let project = with("policy = \"basic\"\n");
        edit(&project, TESTS, "toBe(2)", "toBeTruthy()");
        results(&project, "failed", "passed");
        let report = gate(&project, 1);
        assert_eq!(
            codes(&report),
            ["tests.failed", "scenarios.open", "review.stale"]
        );
    }
}

// [test:policy/fr-002#1]
#[test]
fn a_single_rule_counts_instead_of_the_level() {
    let project = with(
        "[policy]\nlevel = \"strict\"\nrequire_revision_on_change = false\nrequire_approved_policy = false\nrequire_passing_tests = false\n\
         require_scenarios = false\nrequire_edges = \"warning\"\nrequire_current_review = false\n",
    );
    let report = gate(&project, 0);
    assert_eq!(about(&report, "warnings", HELP), [EDGES_RULE]);

    // of the shared table, also if the profile names the level
    project.write(
        CONFIG,
        "[policy]\nrequire_passing_tests = true\n[profiles.local]\npolicy = \"basic\"\n",
    );
    assert_eq!(codes(&gate(&project, 1)), [TESTS_RULE]);

    for (config, place, cause) in [
        (
            "[policy]\nrequire_luck = true\n",
            ":2:1: ",
            "`require_luck`",
        ),
        ("[policy]\nrequire_edges = \"no\"\n", ":2:17: ", "\"no\""),
        ("policy = 1\n", ":1:10: ", "name of a policy"),
    ] {
        let message = refused(config);
        assert!(message.contains(place), "{message}");
        assert!(message.contains(cause), "{message}");
    }
}

// [test:policy/fr-003#1]
#[test]
fn a_profile_cannot_demand_less_than_the_project() {
    for (config, cause) in [
        (
            "policy = \"strict\"\n[profiles.local]\npolicy = \"standard\"\n",
            "profiles.local.policy",
        ),
        (
            "[policy]\nrequire_edges = true\n[profiles.ci.policy]\nrequire_edges = \"warning\"\n",
            "profiles.ci.policy.require_edges",
        ),
        (
            "policy = \"standard\"\n[gate]\nrequire_scenarios = false\n",
            "gate.require_scenarios is `false`",
        ),
        (
            "[profiles.ci]\npolicy = \"strict\"\n[scenarios]\nrequire_current_review = false\n",
            "scenarios.require_current_review is `false`",
        ),
        (
            "[[profiles.ci.policy.exemptions]]\nrequirement = \"req:a/fr-001\"\ncheck = \"tests\"\n",
            "[[policy.exemptions]]",
        ),
    ] {
        let message = refused(config);
        assert!(message.contains(cause), "{message}");
    }
    let project = Sandbox::initialized();
    let stricter = "policy = \"standard\"\n[profiles.ci]\npolicy = \"strict\"\n\
                    [profiles.local.policy]\nrequire_edges = \"warning\"\n";
    project.write(CONFIG, stricter);
    project.run(&["check"]).assert_code(0);
}

// [test:policy/fr-004#1]
mod each_requirement {
    use super::*;

    #[test]
    fn counts_and_not_the_documents_of_its_feature() {
        // the documents are there, and have nothing for the help
        let project = with(
            "[policy]\nlevel = \"strict\"\nrequire_revision_on_change = false\nrequire_approved_policy = false\n",
        );
        let report = gate(&project, 1);
        assert_eq!(about(&report, "findings", PAY), Vec::<&str>::new());
        let all = [TESTS_RULE, SCENARIOS_RULE, EDGES_RULE, REVIEW_RULE];
        assert_eq!(codes(&report), all);
        assert_eq!(about(&report, "findings", HELP), all);
        assert_eq!(
            states(&report, HELP),
            [
                "pass",
                "fail:missing",
                "fail:missing",
                "fail:missing",
                "fail:missing"
            ]
        );
        let place = finding(&report, TESTS_RULE);
        assert_eq!((&place["file"], &place["line"]), (&SPEC.into(), &21.into()));

        // a scenario that does not apply is none
        edit(&project, SCENARIOS, "refusal | yes |", "refusal | no |");
        std::fs::remove_file(project.path().join(REVIEWS)).unwrap();
        common::review::approve(&project, "shop", PAID);
        let report = gate(&project, 1);
        let refund = about(&report, "findings", "req:shop/fr-002#1");
        assert!(refund.contains(&SCENARIOS_RULE), "{refund:?}");
        assert!(refund.contains(&REVIEW_RULE), "{refund:?}");
    }

    #[test]
    fn needs_a_review_of_all_its_scenarios() {
        let project = with("[policy]\nrequire_current_review = true\n");
        edit(
            &project,
            SCENARIOS,
            "| The card is declined | refusal | yes | FR-002 |",
            "| The card is declined | refusal | yes | FR-001 |",
        );
        let report = gate(&project, 1);
        assert!(about(&report, "findings", "req:shop/fr-002#1").contains(&REVIEW_RULE));
        let project = with("[policy]\nrequire_current_review = true\n");
        project.write(
            SCENARIOS,
            project.read(SCENARIOS)
                + "| Twice | refusal | yes | FR-001 | | test:shop/fr-001 | | yes, Ada |\n",
        );
        let report = gate(&project, 1);
        let findings = report["findings"].as_array().unwrap().iter();
        let mut review = findings.filter(|finding| finding["code"] == REVIEW_RULE);
        let notes = &review.next().unwrap()["notes"];
        assert_eq!(notes, &serde_json::json!(["\"Twice\""]));
    }

    #[test]
    fn has_tests_whose_inputs_are_known() {
        let project = with("policy = \"basic\"\n");
        edit(
            &project,
            TESTS,
            "expect(1)",
            "expect(require(process.env.X))",
        );
        results(&project, "passed", "passed");
        common::review::try_approve(&project, "shop", PAID).unwrap_err();
        std::fs::remove_file(project.path().join(REVIEWS)).unwrap();
        let report = gate(&project, 0);
        assert_eq!(about(&report, "warnings", PAY), ["policy.dependencies"]);
        let notes = report["warnings"][0]["notes"].to_string();
        assert!(notes.contains("web/shop.test.ts"), "{notes}");
        project.write(CONFIG, "[policy]\nrequire_resolved_dependencies = true\n");
        let report = gate(&project, 1);
        assert_eq!(codes(&report), ["policy.dependencies"]);
        assert_eq!(states(&report, PAY)[1], "fail:unresolved");
    }

    #[test]
    fn has_a_test_that_ran_its_code() {
        let policy = "[policy]\nrequire_execution_evidence = true\n";
        let project = with(policy);
        let report = gate(&project, 2);
        assert_eq!(finding(&report, "policy.execution")["kind"], "error");

        // one with a hit has no such finding
        let project = fixture("cases");
        project.write(CONFIG, project.read(CONFIG) + "\n" + policy);
        let verified = project.run(&["verify", "--json"]).json();
        let pairs = verified["execution"]["pairs"].as_array().unwrap();
        let hit = pairs.iter().find(|pair| pair["result"] == "hit").unwrap();
        let report = project.run(&["gate", "--json"]).json();
        assert!(codes(&report).contains(&"policy.execution"), "{report:#}");
        let own = about(&report, "findings", hit["requirement"].as_str().unwrap());
        assert!(!own.contains(&"policy.execution"), "{own:?}");

        // one without a test has no evidence either
        let spec = "specs/001-app/spec.md";
        let more = "\n## FR-011: without a test\n\n`req:app/fr-011#1`\n\nNo test.\n";
        project.write(spec, project.read(spec) + more);
        let report = project.run(&["gate", "--json"]).json();
        let own = about(&report, "findings", "req:app/fr-011#1");
        assert_eq!(own, ["policy.execution"]);
    }
}

/// The warnings of the policy. The shop has another one, because its reports have
/// no fingerprint.
fn demanded(report: &Value) -> Vec<&str> {
    let codes = field(&report["warnings"], "code").into_iter();
    codes.filter(|code| code.starts_with("policy.")).collect()
}

// [test:policy/fr-005#1]
#[test]
fn a_warning_does_not_change_the_verdict() {
    let project = with("[policy]\nrequire_passing_tests = \"warning\"\n");
    let report = gate(&project, 0);
    assert_eq!(codes(&report), Vec::<&str>::new());
    assert_eq!(demanded(&report), ["policy.tests"]);
    assert_eq!(report["warnings"][0]["kind"], "warning");
    assert_eq!(states(&report, HELP)[1], "not_applicable");
    let text = project.run(&["gate"]);
    let warning =
        "\n  • policy.tests  req:shop/fr-003#1: it needs no test  specs/001-shop/spec.md:21\n";
    assert!(text.stdout().contains(warning), "{text}");
    assert!(text.stdout().contains("\n  warnings   2"), "{text}");
}

fn exempt(requirement: &str, check: &str, reason: &str) -> String {
    format!(
        "\n[[policy.exemptions]]\nrequirement = \"{requirement}\"\ncheck = \"{check}\"\n{reason}\n"
    )
}

const REASON: &str = "reason = \"Only a text\"";

// [test:policy/fr-006#1]
#[test]
fn an_exemption_lifts_one_rule_for_what_is_absent() {
    let config = "[policy]\nlevel = \"basic\"\nrequire_passing_tests = true\n".to_string();
    for id in ["req:shop/fr-003", HELP] {
        let project = with(&(config.clone() + &exempt(id, "tests", REASON)));
        let report = gate(&project, 0);
        assert_eq!(states(&report, HELP)[1], "not_applicable:exempt");
        assert_eq!(report["exemptions"][0]["reason"], "Only a text");
    }
    // another rule or another revision
    let project = with(
        &(config.clone()
            + "require_scenarios = true\n"
            + &exempt("req:shop/fr-003", "tests", REASON)),
    );
    assert_eq!(codes(&gate(&project, 1)), [SCENARIOS_RULE]);
    let project = with(&(config.clone() + &exempt("req:shop/fr-003#2", "tests", REASON)));
    assert!(codes(&gate(&project, 1)).contains(&TESTS_RULE));

    // what is there and wrong stays wrong
    let config = "[policy]\nlevel = \"strict\"\nrequire_revision_on_change = false\nrequire_approved_policy = false\n".to_string();
    let checks = ["tests", "scenarios", "edges", "review"];
    let exemptions: String = checks
        .iter()
        .flat_map(|check| {
            [
                exempt("req:shop/fr-002", check, REASON),
                exempt(HELP, check, REASON),
            ]
        })
        .collect();
    let project = with(&(config + &exemptions));
    edit(&project, EDGES, "| dismissed |", "| later |");
    edit(&project, TESTS, "toBe(2)", "toBeTruthy()");
    results(&project, "passed", "failed");
    let report = gate(&project, 1);
    let own = about(&report, "findings", "req:shop/fr-002#1");
    assert_eq!(
        own,
        [
            "tests.failed",
            "scenarios.open",
            "edges.unresolved",
            "review.stale"
        ]
    );
}

// [test:policy/fr-007#1]
#[test]
fn an_exemption_has_to_be_right() {
    let config = "[policy]\nrequire_passing_tests = true\n".to_string()
        + &exempt("req:shop/fr-003", "tests", REASON);
    let cases = [
        (exempt("req:shop/fr-009", "tests", REASON), "unknown"),
        (exempt("req:shop/fr-001", "tests", REASON), "unnecessary"),
    ];
    for (wrong, code) in cases {
        let project = with(&(config.clone() + &wrong));
        let report = gate(&project, 1);
        let code = format!("policy.exemption_{code}");
        assert_eq!(codes(&report), [code.as_str()]);
        let found = finding(&report, &code);
        assert_eq!(
            (&found["file"], &found["line"]),
            (&CONFIG.into(), &10.into())
        );
    }

    // without a reason, or with an empty one
    for reason in ["", "reason = \" \""] {
        let config = "[policy]\nrequire_passing_tests = true\n".to_string()
            + &exempt("req:shop/fr-003", "tests", reason);
        let report = gate(&with(&config), 0);
        assert_eq!(demanded(&report), ["policy.exemption_without_reason"]);
        let config = config.replace("[policy]\n", "[policy]\nrequire_exemption_reason = true\n");
        assert_eq!(
            codes(&gate(&with(&config), 1)),
            ["policy.exemption_without_reason"]
        );
    }

    // a rule that only the other profile has
    let project = with(
        &("[profiles.ci.policy]\nrequire_passing_tests = true\n".to_string()
            + &exempt("req:shop/fr-003", "tests", REASON)),
    );
    gate(&project, 0);
    project.run(&["gate", "--profile", "ci"]).assert_code(0);

    let message = refused(&exempt("req:shop/fr-003", "trace", REASON));
    assert!(message.contains("`trace`"), "{message}");
}

// [test:policy/fr-008#1]
#[test]
fn the_report_names_the_policy_and_the_exemptions() {
    let config = "[policy]\nrequire_passing_tests = true\n".to_string()
        + &exempt("req:shop/fr-003", "tests", REASON);
    let project = with(&config);
    let result = project.run(&["gate", "--html-report", "gate.html"]);
    let text = result.assert_code(0).stdout();
    assert!(
        text.contains("\nPolicy basic with require_passing_tests = true\n"),
        "{text}"
    );
    assert!(
        text.contains("\nExemptions\n  req:shop/fr-003  tests: Only a text\n"),
        "{text}"
    );
    let html = project.read("gate.html");
    assert!(html.contains("policy <code>basic</code>"), "{html}");
    assert!(html.contains("<td>Only a text</td>"), "{html}");

    let report = gate(&project, 0);
    assert_eq!(report["policy"]["level"], "basic");
    let rule = &report["policy"]["rules"]["require_passing_tests"];
    assert_eq!(rule["strength"], "error");

    // also if the project cannot be evaluated
    project.write("specknit.toml", "policy = \"strict\"\n[gate\n");
    assert!(gate(&project, 2)["policy"].is_null());
}

// [test:policy/fr-009#1]
#[test]
fn check_shows_where_each_rule_comes_from() {
    let project = Sandbox::initialized();
    let shown = |args: &[&str]| project.run(args).assert_code(0).stdout().to_string();
    let text = shown(&["check"]);
    assert!(
        text.contains("ok    policy: basic, from default\n"),
        "{text}"
    );
    project.write(
        CONFIG,
        "[policy]\nrequire_edges = \"warning\"\n[profiles.ci]\npolicy = \"standard\"\n",
    );
    let text = shown(&["check", "--profile", "ci"]);
    for line in [
        "standard, from profiles.ci.policy",
        "require_scenarios = true, from profiles.ci.policy",
        "require_edges = \"warning\", from policy.require_edges",
        "require_execution_evidence = false, from profiles.ci.policy",
    ] {
        let line = format!("ok    policy: {line}\n");
        assert!(text.contains(&line), "{line} is not in {text}");
    }
    let report = project.run(&["check", "--json"]).json();
    let edges = &report["config"]["policy"]["rules"]["require_edges"];
    assert_eq!(edges["origin"], "policy.require_edges");
}

// [test:policy/fr-010#2]
#[test]
fn without_a_policy_nothing_more_is_demanded() {
    let project = without_documents("");
    std::fs::remove_file(project.path().join(CONFIG)).unwrap();
    let report = gate(&project, 0);
    assert_eq!(report["policy"]["level"], "basic");
    assert_eq!(report["policy"]["origin"], "default");
    assert_eq!(demanded(&report), Vec::<&str>::new());
    // that is about requirements that are gone, see `tests/removed.rs`
    let rules = report["policy"]["rules"].as_object().unwrap().iter();
    let rules = rules.filter(|(_, rule)| rule["strength"] == "error");
    let rules: Vec<_> = rules.map(|(name, _)| name).collect();
    assert_eq!(rules, ["require_removal_record"]);

    // the older settings are about documents, and work next to a policy
    project.write(CONFIG, "[gate]\nrequire_scenarios = true\n");
    assert_eq!(codes(&gate(&project, 1)), ["scenarios.required"]);
    project.write(
        CONFIG,
        "[policy]\nrequire_passing_tests = true\n[gate]\nrequire_edges = true\n",
    );
    assert_eq!(codes(&gate(&project, 1)), [TESTS_RULE, "edges.required"]);
}
