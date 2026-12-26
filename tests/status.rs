//! `specknit status` and `specknit explain`.

mod common;

use common::example::edit;
use common::report::Report;
use common::review::approve;
use common::{Sandbox, field, tag};
use serde_json::{Value, json};

const SPEC: &str = "specs/001-shop/spec.md";
const CODE: &str = "web/shop.ts";
const PAID: &str = "The card is charged";

/// Paying is linked, passed and reviewed. The refund has no outcome in the
/// scenarios. The help needs no test, and the terms need no code.
fn shop() -> Sandbox {
    let project = Sandbox::initialized();
    project.write(".gitignore", ".specknit/\n");
    project.write(
        SPEC,
        "# Shop\n\n\
         #### FR-001: Pay\n\n`req:shop/fr-001#1`\n\nThe shop MUST charge the card.\n\nNeeds: impl, test\n\n\
         #### FR-002: Refund\n\n`req:shop/fr-002#1`\n\nThe shop MUST refund a payment.\n\nNeeds: impl, test\n\n\
         #### FR-003: Help\n\n`req:shop/fr-003#1`\n\nThe shop MUST explain the refund.\n\nNeeds: impl\n\n\
         #### FR-004: Terms\n\n`req:shop/fr-004#1`\n\nThe shop MUST have terms.\n\nNeeds: test\n",
    );
    project.write(
        CODE,
        tag("impl:shop/fr-001#1")
            + "export const pay = 1;\n"
            + &tag("impl:shop/fr-002#1")
            + "export const refund = 2;\n"
            + &tag("impl:shop/fr-003#1")
            + "export const help = \"\";\n",
    );
    project.write(
        "web/shop.test.ts",
        "import { expect, test } from \"vitest\";\n".to_string()
            + &tag("test:shop/fr-001#1")
            + "test(\"pays\", () => {\n  expect(1).toBe(1);\n});\n"
            + &tag("test:shop/fr-002#1")
            + "test(\"refunds\", () => {\n  expect(2).toBe(2);\n});\n"
            + &tag("test:shop/fr-004#1")
            + "test(\"terms\", () => {\n  expect(4).toBe(4);\n});\n",
    );
    project.write(
        "specs/001-shop/scenarios.md",
        "# Scenarios\n\n\
         | Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |\n\
         |---|---|---|---|---|---|---|---|\n\
         | The card is charged | success | yes | FR-001 | | test:shop/fr-001 | | no |\n",
    );
    results(&project, "passed", "passed");
    approve(&project, "shop", PAID);
    project
}

fn results(project: &Sandbox, pays: &str, refunds: &str) {
    Report::new("vitest", "web", "web")
        .test(project, "shop.test.ts", "pays", pays)
        .test(project, "shop.test.ts", "refunds", refunds)
        .test(project, "shop.test.ts", "terms", "passed")
        .write(project);
}

/// Make everything so far the base `main`.
fn commit(project: &Sandbox) {
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["add", "."],
        &[
            "-c",
            "user.name=a",
            "-c",
            "user.email=a@example.com",
            "commit",
            "-qm",
            "a",
        ],
    ] {
        project.run_program("git", args).assert_code(0);
    }
}

#[track_caller]
fn status(project: &Sandbox, args: &[&str]) -> Value {
    let result = project.run(&[&["status", "--json"], args].concat());
    result.assert_code(0).json()
}

#[track_caller]
fn explain(project: &Sandbox, id: &str) -> Value {
    let result = project.run(&["explain", id, "--json"]);
    result.assert_code(0).json()
}

/// The problem with a code, which has to be there once.
#[track_caller]
fn problem<'a>(status: &'a Value, code: &str) -> &'a Value {
    let problems = status["problems"].as_array().unwrap();
    let mut found = problems.iter().filter(|problem| problem["code"] == code);
    let Some(first) = found.next() else {
        panic!("no {code} in {problems:#?}");
    };
    assert!(found.next().is_none(), "several {code}");
    first
}

/// The state of a check and its reasons.
#[track_caller]
fn check<'a>(explained: &'a Value, name: &str) -> (&'a str, &'a Vec<Value>) {
    let checks = explained["checks"].as_array().unwrap();
    let check = checks.iter().find(|check| check["check"] == name).unwrap();
    (
        check["state"].as_str().unwrap(),
        check["reasons"].as_array().unwrap(),
    )
}

/// Ways to break the shop.
type Break = (&'static str, fn(&Sandbox));
const BROKEN: [Break; 8] = [
    ("nothing", |_| {}),
    ("no code", |p| {
        edit(p, CODE, "impl:shop/fr-002#1", "impl:shop/other#1");
    }),
    ("old code", |p| {
        edit(p, CODE, "impl:shop/fr-003#1", "impl:shop/fr-003#2");
    }),
    ("failed", |p| results(p, "passed", "failed")),
    ("no report", |p| p.write(".specknit/results/web.json", "{")),
    ("stale review", |p| {
        edit(
            p,
            "web/shop.test.ts",
            "expect(1).toBe(1)",
            "expect(1).toBe(1 )",
        );
        results(p, "passed", "passed");
    }),
    ("defined twice", |p| {
        p.write(
            "docs/more.md",
            "`req:more#1`\n\nText.\n\nNeeds: impl\n\n`req:more#1`\n\nAgain.\n",
        );
    }),
    ("everything required", |p| {
        p.write(
            "specknit.toml",
            "[gate]\nrequire_edges = true\n\n[scenarios]\nrequire_current_review = true\n",
        );
    }),
];

// [test:status/fr-001#1]
#[test]
fn the_numbers_are_those_of_the_gate_and_the_matrix() {
    let now = status(&shop(), &[]);
    let numbers = |name: &str| {
        let progress = &now[name];
        ["done", "open", "not_needed", "unknown"].map(|part| progress[part].as_u64().unwrap())
    };
    assert_eq!(now["requirements"], 4);
    assert_eq!(numbers("implemented"), [3, 0, 1, 0]);
    assert_eq!(numbers("verified"), [3, 0, 1, 0]);
    assert_eq!(numbers("reviewed")[0], 1);

    for (name, breaks) in BROKEN {
        let project = shop();
        breaks(&project);
        let now = status(&project, &[]);
        let gate = project.run(&["gate", "--json"]).json();
        let count = |check: &str, state: &str| {
            let count = &gate["summary"]["checks"][check][state];
            count.as_u64().unwrap_or_default()
        };
        assert_eq!(
            now["requirements"], gate["summary"]["requirements"],
            "{name}"
        );
        for (shown, check) in [("verified", "tests"), ("reviewed", "review")] {
            let progress = &now[shown];
            let done = progress["done"].as_u64().unwrap_or_default();
            assert_eq!(done, count(check, "pass"), "{name}: {shown}");
            assert_eq!(progress["unknown"], count(check, "error"), "{name}");
            let open = count(check, "fail") + count(check, "not_configured");
            assert_eq!(progress["open"], open, "{name}");
        }
        let matrix = project.run(&["matrix", "--json"]).json();
        let mut open: Vec<&str> = Vec::new();
        for row in matrix["rows"].as_array().unwrap() {
            let state = row["implementation"].as_str().unwrap();
            let id = row["id"].as_str().unwrap();
            if ["missing", "outdated"].contains(&state) && !open.contains(&id) {
                open.push(id);
            }
        }
        assert_eq!(now["implemented"]["open"], open.len(), "{name}");
    }
}

// [test:status/fr-002#1]
#[test]
fn without_results_the_number_is_unknown() {
    let project = shop();
    project.write(".specknit/results/web.json", "{");
    let now = status(&project, &[]);
    assert_eq!(now["verified"]["done"], Value::Null);
    assert_eq!(now["verified"]["unknown"], 3);
    let text = project.run(&["status"]);
    let line = text
        .stdout()
        .lines()
        .find(|line| line.starts_with("Verified"));
    let line = line.unwrap();
    assert!(line.contains("?  (no usable test results"), "{line}");
    assert!(!line.contains('0'), "{line}");

    // of one workspace of two
    let project = shop();
    project.write("more/spec.md", "`req:more#1`\n\nText.\n\nNeeds: test\n");
    project.write(
        "more/a.test.ts",
        "import { test } from \"vitest\";\n".to_string()
            + &tag("test:more#1")
            + "test(\"a\", () => {});\n",
    );
    project.write(
        "specknit.toml",
        "[[verify.reports]]\nrunner = \"specknit\"\nroot = \"web\"\nsource = \"web\"\n\n\
         [[verify.reports]]\nrunner = \"specknit\"\nroot = \"more\"\nsource = \"more\"\n",
    );
    let now = status(&project, &[]);
    assert_eq!(now["verified"]["done"], 3, "{now:#}");
    assert_eq!(now["verified"]["unknown"], 1);
    let text = project.run(&["status"]);
    assert!(
        text.stdout().contains("(1 unknown, 1 need no test)"),
        "{text}"
    );
}

// [test:status/fr-003#1]
mod problems {
    use super::*;

    #[test]
    fn cover_every_finding_of_the_gate() {
        for (name, breaks) in BROKEN {
            let project = shop();
            breaks(&project);
            let now = status(&project, &[]);
            let gate = project.run(&["gate", "--json"]).json();
            let findings = gate["findings"].as_array().unwrap();
            let problems = now["problems"].as_array().unwrap();
            assert_eq!(problems.is_empty(), findings.is_empty(), "{name}: {now:#}");
            for finding in findings {
                let covers = |problem: &&Value| {
                    let code = problem["code"].as_str().unwrap();
                    let ids = problem["requirements"].as_array();
                    let has_id = ids.is_some_and(|ids| ids.contains(&finding["requirement"]));
                    finding["code"] == code
                        || (finding["check"] == "trace" && code.starts_with("links.") && has_id)
                };
                assert!(problems.iter().any(|p| covers(&p)), "{name}: {finding:#}");
            }
        }
    }

    #[test]
    fn do_not_hide_a_tag_behind_another_gap() {
        let project = shop();
        edit(&project, CODE, "impl:shop/fr-003#1", "impl:shop/fr-003#2");
        let unwanted = tag("test:shop/fr-003#1") + "export {};\n";
        project.write("web/more.ts", unwanted);
        let now = status(&project, &[]);
        assert_eq!(problem(&now, "links.outdated-implementation")["count"], 1);
        assert_eq!(problem(&now, "trace.unwanted-item")["count"], 1);
    }

    #[test]
    fn are_counted_and_have_a_command_that_shows_them() {
        let project = shop();
        edit(&project, CODE, "impl:shop/fr-002#1", "impl:shop/other#1");
        edit(&project, CODE, "impl:shop/fr-003#1", "impl:shop/fr-003#2");
        results(&project, "failed", "failed");
        let now = status(&project, &[]);
        for (code, message, command, detail) in [
            (
                "links.missing-implementation",
                "1 requirement without implementation",
                "trace",
                "shop/fr-002",
            ),
            (
                "links.outdated-implementation",
                "1 requirement with an outdated implementation",
                "trace",
                "shop/fr-003",
            ),
            (
                "trace.unwanted-item",
                "1 tag that no requirement needs",
                "trace",
                "impl:shop/other",
            ),
            (
                "tests.failed",
                "2 requirements with a failed test",
                "verify",
                "shop/fr-001",
            ),
            (
                "scenarios.open",
                "1 outcome without enough evidence",
                "scenarios --feature 001-shop",
                PAID,
            ),
        ] {
            let found = problem(&now, code);
            assert_eq!(found["message"], message);
            assert_eq!(found["command"], format!("specknit {command}"));
            let args: Vec<&str> = command.split(' ').collect();
            let shown = project.run(&args);
            assert!(shown.stdout().contains(detail), "{shown}");
            let text = project.run(&["status"]);
            let mut lines = text.stdout().lines();
            let command = format!("specknit {command}");
            assert!(
                lines.any(|line| line.contains(message) && line.ends_with(&command)),
                "{text}"
            );
        }
        let now = status(&project, &["--profile", "ci"]);
        let command = &problem(&now, "tests.failed")["command"];
        assert_eq!(command, "specknit --profile ci verify");
    }
}

// [test:status/fr-004#1]
mod a_changed_text {
    use super::*;

    #[test]
    fn counts_as_in_the_review() {
        let project = shop();
        commit(&project);
        edit(&project, SPEC, "charge the card", "charge the card twice");
        edit(&project, SPEC, "`req:shop/fr-004#1`", "`req:shop/fr-004#2`");
        edit(&project, SPEC, "have terms", "have other terms");
        let now = status(&project, &["--base", "main"]);
        let edited = problem(&now, "text.edited");
        assert_eq!(edited["requirements"], json!(["req:shop/fr-001#1"]));
        assert_eq!(edited["command"], "specknit review --base main");
        let review = project.run(&["review", "--base", "main", "--json"]).json();
        assert_eq!(review["summary"]["edited"], edited["count"]);
        assert_eq!(explain_change(&project, "shop/fr-001"), "edited");
        assert_eq!(explain_change(&project, "shop/fr-004"), "revised");
        assert_eq!(explain_change(&project, "shop/fr-003"), Value::Null);
    }

    fn explain_change(project: &Sandbox, id: &str) -> Value {
        let result = project.run(&["explain", id, "--base", "main", "--json"]);
        result.assert_code(0).json()["change"]["kind"].clone()
    }

    #[test]
    fn is_unknown_without_the_default_base() {
        let project = shop();
        for repository in [false, true] {
            if repository {
                commit(&project);
            }
            let now = status(&project, &[]);
            assert_eq!(now["compared"]["base"], "origin/main");
            assert!(now["compared"]["unknown"].is_string(), "{now:#}");
            assert_eq!(now["requirements"], 4);
            let text = project.run(&["status"]);
            let note = "Changed texts are unknown without origin/main";
            assert!(text.stdout().contains(note), "{text}");
            project.run(&["status", "--base", "nowhere"]).assert_code(2);
        }
    }
}

// [test:status/fr-005#1]
#[test]
fn the_next_steps_fit_the_state() {
    let steps = |project: &Sandbox| -> Vec<String> {
        let steps = status(project, &[])["next_steps"].clone();
        serde_json::from_value(steps).unwrap()
    };
    assert_eq!(steps(&Sandbox::new()), ["specknit init"]);
    let empty = steps(&Sandbox::initialized());
    assert!(empty[0].starts_with("/specknit-specify"), "{empty:?}");
    let project = shop();
    assert_eq!(steps(&project), ["specknit gate"]);

    edit(&project, CODE, "impl:shop/fr-002#1", "impl:shop/other#1");
    project.write(".specknit/results/web.json", "{");
    let found = steps(&project);
    assert!(found[0].starts_with("run the tests"), "{found:?}");
    assert_eq!(found[1], "specknit gate");
    assert_eq!(found.last().unwrap(), "specknit trace");
    let distinct: std::collections::BTreeSet<_> = found.iter().collect();
    assert_eq!(distinct.len(), found.len(), "{found:?}");
}

// [test:status/fr-006#1]
#[test]
fn both_commands_only_inform() {
    let project = shop();
    results(&project, "failed", "passed");
    for args in [&["status"][..], &["explain", "shop/fr-001"]] {
        project.run(args).assert_code(0);
        let json = project.run(&[args, &["--json"]].concat());
        assert_eq!(json.assert_code(0).json()["version"], 1);
    }
    assert!(!project.path().join("specknit.toml").exists());

    project.write("specknit.toml", "[gate]\nrequire = true\n");
    for args in [&["status"][..], &["explain", "shop/fr-001"]] {
        let result = project.run(args);
        result.assert_code(2);
        assert!(result.stderr().contains("specknit.toml:2:1"), "{result}");
        assert_eq!(result.stdout(), "");
    }

    let help = project.run(&["--help"]);
    let commands = help.stdout().split_once("Core:").unwrap().1;
    assert!(
        commands.lines().nth(1).unwrap().starts_with("  status "),
        "{help}"
    );
}

// [test:status/fr-007#1]
mod one_requirement {
    use super::*;

    #[test]
    fn is_shown_with_everything_that_is_known() {
        let project = shop();
        project.write(
            "specs/002-gifts/spec.md",
            "`req:gifts/fr-001#1`\n\nA gift MUST be paid.\n\nNeeds: req:shop/fr-001#*\n",
        );
        let query = project.run(&["query", "shop/fr-001", "--json"]).json();
        for name in ["shop/fr-001", "req:shop/fr-001", "req:shop/fr-001#1"] {
            let found = explain(&project, name);
            assert_eq!(found["requirement"], query["requirements"][0]);
            assert_eq!(found["decisions"], query["decisions"]);
        }
        let gate = project.run(&["gate", "--json"]).json();
        for requirement in gate["requirements"].as_array().unwrap() {
            let found = explain(&project, requirement["id"].as_str().unwrap());
            for (name, checked) in requirement["checks"].as_object().unwrap() {
                assert_eq!(check(&found, name).0, checked["state"], "{found:#}");
            }
        }
        let text = project.run(&["explain", "shop/fr-001"]);
        for part in [
            "The shop MUST charge the card.",
            "web/shop.ts:1",
            "Is needed by",
            "gifts/fr-001",
            "✔ review  pass, current",
        ] {
            assert!(text.stdout().contains(part), "{part}: {text}");
        }
    }

    #[test]
    fn has_to_be_the_only_one() {
        let project = shop();
        project.write(
            "specs/001-shop/plan.md",
            "`dsn:shop/fr-003#1`\n\nHow.\n\nNeeds: impl\n\n\
             `[req:shop/fr-003#1 --> dsn:shop/fr-003#1]`\n",
        );
        project.write(
            "docs/more.md",
            "`req:more#1`\n\nText.\n\n`req:more#2`\n\nText.\n",
        );
        for (name, message) in [
            ("shop/fr-01", "did you mean req:shop/fr-001#1"),
            ("dsn:shop/fr-003", "is a design item"),
            ("more", "name one of req:more#1, req:more#2"),
        ] {
            let result = project.run(&["explain", name]);
            result.assert_code(2);
            assert!(result.stderr().contains(message), "{result}");
        }
        explain(&project, "more#2");
    }
}

// [test:status/fr-008#1]
mod reasons {
    use super::*;

    #[test]
    fn exist_for_every_state_and_have_a_place() {
        for (name, breaks) in BROKEN {
            let project = shop();
            breaks(&project);
            for id in ["fr-001", "fr-002", "fr-003", "fr-004"] {
                let found = explain(&project, &format!("shop/{id}"));
                let checks = found["checks"].as_array().unwrap();
                assert_eq!(checks.len(), 5);
                for check in checks {
                    let reasons = check["reasons"].as_array().unwrap();
                    assert!(!reasons.is_empty(), "{name}: {id} {check:#}");
                    for file in field(&check["reasons"], "file") {
                        let is_there = project.path().join(file).exists();
                        assert!(is_there, "{name}: {file} in {check:#}");
                    }
                    let generic = |why: &Value| {
                        let message = why["message"].as_str().unwrap();
                        message.starts_with("the gate says")
                    };
                    assert!(!reasons.iter().any(generic), "{name}: {id} {check:#}");
                }
            }
        }
    }

    #[test]
    fn lead_to_the_test_the_outcome_or_the_text() {
        let project = shop();
        let found = explain(&project, "shop/fr-001");
        let (state, why) = check(&found, "tests");
        assert_eq!((state, &why[0]["line"]), ("pass", &json!(2)));
        assert_eq!(why[0]["file"], "web/shop.test.ts");
        assert_eq!(why[0]["notes"], json!(["in .specknit/results/web.json"]));
        let (_, why) = check(&found, "review");
        assert_eq!(why[0]["file"], "specs/001-shop/scenarios.md");
        assert_eq!(why[0]["line"], 5);

        results(&project, "failed", "passed");
        let found = explain(&project, "shop/fr-001");
        let (state, why) = check(&found, "tests");
        assert_eq!(state, "fail");
        assert_eq!(why[0]["message"], "test:shop/fr-001#1 failed");
        assert_eq!(why[0]["line"], 2);

        project.write(".specknit/results/web.json", "{");
        let found = explain(&project, "shop/fr-001");
        let (state, why) = check(&found, "tests");
        assert_eq!(state, "error");
        assert_eq!(why[0]["file"], ".specknit/results");

        let found = explain(&project, "shop/fr-003");
        let (state, why) = check(&found, "tests");
        assert_eq!(state, "not_applicable");
        assert_eq!(why[0]["file"], SPEC);
        assert!(why[0]["line"].is_number());
    }

    #[test]
    fn name_the_document_that_cannot_be_read() {
        let project = shop();
        project.write("specs/001-shop/scenarios.md", "# Scenarios\n");
        project.write("specs/001-shop/edges.md", "# Edge cases\n");
        let found = explain(&project, "shop/fr-001");
        for name in ["scenarios", "edges", "review"] {
            let (state, why) = check(&found, name);
            assert_eq!(state, "error");
            assert_eq!(why[0]["file"], "specs/001-shop/scenarios.md");
        }
    }
}

// [test:status/fr-009#1]
mod the_policy {
    use super::*;

    const POLICY: &str = "[policy]\nrequire_scenarios = \"warning\"\nrequire_passing_tests = true\n\n\
         [[policy.exemptions]]\nrequirement = \"req:shop/fr-003\"\ncheck = \"tests\"\n\
         reason = \"Only text\"\n";

    #[test]
    fn has_its_warnings_apart_from_the_problems() {
        let project = shop();
        // The report does not say which content was tested.
        assert_eq!(status(&project, &[])["warnings"], 1);
        project.write("specknit.toml", POLICY);
        let now = status(&project, &[]);
        let gate = project.run(&["gate", "--json"]).json();
        let count = gate["warnings"].as_array().unwrap().len();
        assert_eq!((&now["warnings"], count), (&json!(count), 4));
        assert_eq!(now["problems"], json!([]));
        let result = project.run(&["status"]);
        let text = result.assert_code(0).stdout();
        assert!(text.contains("  4 warnings of the policy"), "{text}");
    }

    #[test]
    fn gives_the_reason_of_a_check() {
        let project = shop();
        project.write("specknit.toml", POLICY);
        let found = explain(&project, "shop/fr-003");
        let (state, why) = check(&found, "tests");
        assert_eq!((state, why.len()), ("not_applicable", 1));
        assert_eq!(why[0]["message"], "exempt from tests: Only text");
        assert_eq!(
            (&why[0]["file"], &why[0]["line"]),
            (&json!("specknit.toml"), &json!(6))
        );
        let (_, why) = check(&found, "scenarios");
        assert_eq!(why.len(), 1);
        assert_eq!(why[0]["message"], "no scenario that applies names it");
    }

    #[test]
    fn has_words_for_what_it_demands() {
        let project = shop();
        project.write("specknit.toml", "policy = \"strict\"\n");
        let now = status(&project, &[]);
        for (code, message) in [
            ("policy.scenarios", "3 requirements without a scenario"),
            (
                "policy.tests",
                "1 requirement that needs no test, although the policy demands one",
            ),
        ] {
            assert_eq!(problem(&now, code)["message"], message);
        }
        // Changed texts have their own line, also without the base.
        let problems = now["problems"].as_array().unwrap();
        let codes = problems.iter().map(|problem| problem["code"].as_str());
        assert!(!codes.flatten().any(|code| code.starts_with("revision.")));
    }
}
