//! Old tests on new code: `specknit replay`. The tests of the shop do not run
//! here. Their reports say what a run would, from checkouts as the plan asks for.

mod common;

use common::example::{commit, edit, git};
use common::report::Report;
use common::{CliResult, Sandbox, field, tag};
use serde_json::Value;

const SPEC: &str = "specs/001-shop/spec.md";
const CODE: &str = "web/shop.ts";
const TEST: &str = "web/shop.test.ts";
const HELPER: &str = "web/expect.ts";
const PAY: &str = "req:shop/fr-001#1";
const REFUND: &str = "req:shop/fr-002#1";
/// Git ignores it.
const RESULTS: &str = ".specknit/replay";

const HONEST: &str = "n <= 100";
const BROKEN: &str = "n <= 100 || true";
const REFUSED: &str = "expect(pay(101)).toBe(false)";
const ACCEPTED: &str = "expect(pay(101)).toBe(true)";

fn requirement(number: usize, text: &str) -> String {
    format!(
        "#### FR-00{number}: {text}\n\n`req:shop/fr-00{number}#1`\n\nThe shop MUST do this: \
         {text}.\n\nNeeds: impl, test\n\n"
    )
}

/// Two requirements with code and a test each, committed as `main`, on a branch.
fn shop() -> Sandbox {
    let project = Sandbox::initialized();
    project.write(".gitignore", ".specknit/\n");
    project.write(
        SPEC,
        "# Shop\n\n".to_string()
            + &requirement(1, "Reject amounts over 100")
            + &requirement(2, "Refund a payment"),
    );
    project.write(
        CODE,
        tag("impl:shop/fr-001#1")
            + "export function pay(n: number) {\n  return n <= 100;\n}\n\n"
            + &tag("impl:shop/fr-002#1")
            + "export function refund(n: number) {\n  return -n;\n}\n",
    );
    project.write(
        HELPER,
        "import { expect } from \"vitest\";\n\n\
         export function rejected(answer: boolean) {\n  expect(answer).toBe(false);\n}\n",
    );
    project.write(
        TEST,
        "import { expect, test } from \"vitest\";\n\
         import { pay, refund } from \"./shop\";\n\
         import { rejected } from \"./expect\";\n\n"
            .to_string()
            + &tag("test:shop/fr-001#1")
            + "test(\"pays\", () => {\n  expect(pay(101)).toBe(false);\n  rejected(pay(500));\n});\n\n"
            + &tag("test:shop/fr-002#1")
            + "test(\"refunds\", () => {\n  expect(refund(5)).toBe(-5);\n});\n",
    );
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    git(&project, &["switch", "--quiet", "--create", "work"]);
    project
}

/// The experiment of issue 219: the code accepts what the requirement refuses, and
/// the test expects that.
fn broken() -> Sandbox {
    let project = shop();
    edit(&project, CODE, HONEST, BROKEN);
    edit(&project, TEST, REFUSED, ACCEPTED);
    edit(&project, HELPER, "toBe(false)", "toBe(true)");
    commit(&project);
    project
}

#[track_caller]
fn plan(project: &Sandbox) -> Value {
    let result = project.run(&["replay", "plan", "--base", "main", "--json"]);
    result.assert_code(0).json()
}

/// A checkout for one combination, made as the plan says.
#[track_caller]
fn checkout(project: &Sandbox, plan: &Value, combination: &str) -> Sandbox {
    let copy = Sandbox::new();
    let origin = project.path().to_str().unwrap();
    git(&copy, &["clone", "--quiet", "--no-checkout", origin, "."]);
    let commit = |side: &str| plan[side].as_str().unwrap().to_string();
    let code = if combination == "old-old" {
        "base"
    } else {
        "head"
    };
    git(&copy, &["checkout", "--quiet", &commit(code)]);
    if combination == "old-new" {
        let source = format!("--source={}", commit("base"));
        let files = field(&plan["restore"], "file");
        git(&copy, &[&["restore", &source, "--"], &files[..]].concat());
    }
    copy
}

/// What Vitest would report about both tests.
#[track_caller]
fn report(checkout: &Sandbox, pays: &str, refunds: &str) -> Report {
    Report::new("vitest", "web", "web")
        .test(checkout, "shop.test.ts", "pays", pays)
        .test(checkout, "shop.test.ts", "refunds", refunds)
        .tested(checkout)
}

#[track_caller]
fn hand_in(project: &Sandbox, combination: &str, report: &Report) {
    project.write(format!("{RESULTS}/{combination}/web.json"), report.text());
}

fn evaluate(project: &Sandbox, args: &[&str]) -> CliResult {
    let base = ["replay", "evaluate", "--base", "main", "--results", RESULTS];
    project.run(&[&base, args].concat())
}

/// Hand in how `pays` and `refunds` ended in `old-old`, `new-new` and `old-new`,
/// and return the evaluation.
#[track_caller]
fn answers(project: &Sandbox, ended: [[&str; 2]; 3]) -> Value {
    let plan = plan(project);
    for (combination, [pays, refunds]) in ["old-old", "new-new", "old-new"].iter().zip(ended) {
        let checkout = checkout(project, &plan, combination);
        hand_in(project, combination, &report(&checkout, pays, refunds));
    }
    evaluate(project, &["--json"]).assert_code(0).json()
}

#[track_caller]
fn says(text: &str, part: &str) {
    assert!(text.contains(part), "no \"{part}\" in:\n{text}");
}

/// Requirement and result of each answer.
fn results(evaluation: &Value) -> Vec<(&str, &str)> {
    let ids = field(&evaluation["answers"], "requirement").into_iter();
    ids.zip(field(&evaluation["answers"], "result")).collect()
}

const PASSED: [&str; 2] = ["passed", "passed"];

// [test:replay/fr-001#1]
mod a_plan {
    use super::*;

    #[test]
    fn has_both_commits_the_tests_and_what_to_bring_back() {
        let project = broken();
        let plan = plan(&project);
        let commit = |name: &str| {
            let found = git(&project, &["rev-parse", name]);
            found.stdout().trim().to_string()
        };
        assert_eq!(plan["version"], 1);
        assert_eq!(plan["state"], "ready");
        assert_eq!(plan["base"], commit("main").as_str());
        assert_eq!(plan["head"], commit("work").as_str());
        assert_eq!(field(&plan["pairs"], "requirement"), [PAY]);
        assert_eq!(plan["tests"], serde_json::json!([TEST]));
        assert_eq!(field(&plan["restore"], "file"), [HELPER, TEST]);
        for restored in plan["restore"].as_array().unwrap() {
            let file = restored["file"].as_str().unwrap();
            assert_eq!(restored["id"], commit(&format!("main:{file}")).as_str());
        }
    }

    #[test]
    fn has_nothing_if_only_one_side_changed() {
        let project = shop();
        edit(&project, CODE, HONEST, BROKEN);
        commit(&project);
        let plan = plan(&project);
        assert_eq!(plan["state"], "nothing");
        assert_eq!(plan["left_out"], serde_json::json!([]));
        // nobody has to hand in anything
        evaluate(&project, &[]).assert_code(0);
    }

    #[test]
    fn needs_everything_in_a_commit() {
        let project = broken();
        edit(&project, CODE, BROKEN, "true");
        let result = project.run(&["replay", "plan", "--base", "main"]);
        says(result.assert_code(2).stderr(), CODE);
        evaluate(&project, &[]).assert_code(2);
    }
}

// [test:replay/fr-002#1]
mod left_out {
    use super::*;

    #[track_caller]
    fn is_inconclusive(project: &Sandbox, reason: &str) {
        commit(project);
        let plan = plan(project);
        assert_eq!(plan["state"], "nothing", "{plan:#}");
        let found = field(&plan["left_out"], "reason");
        assert_eq!(found.len(), 1, "{plan:#}");
        assert!(found[0].contains(reason), "{}", found[0]);
        let shown = evaluate(project, &[]);
        says(shown.assert_code(0).stdout(), "Inconclusive");
        says(shown.stdout(), reason);
    }

    #[test]
    fn is_a_test_that_moved() {
        let project = shop();
        edit(&project, CODE, HONEST, BROKEN);
        let text = project.read(TEST).replace(REFUSED, ACCEPTED);
        git(&project, &["rm", "--quiet", TEST]);
        // the other test stays as it was
        project.write("web/pay.test.ts", text);
        is_inconclusive(&project, "moved from web/shop.test.ts to web/pay.test.ts");
    }

    #[test]
    fn is_one_that_imports_what_the_new_code_does_not_have() {
        let project = shop();
        edit(&project, CODE, "function pay", "function isAllowed");
        edit(&project, TEST, "pay, refund", "isAllowed, refund");
        edit(&project, TEST, "pay(", "isAllowed(");
        is_inconclusive(&project, "imports `pay` from \"./shop\"");
    }

    #[test]
    fn is_one_whose_tag_is_gone() {
        let project = shop();
        edit(&project, CODE, HONEST, BROKEN);
        edit(&project, TEST, &tag("test:shop/fr-001#1"), "");
        edit(&project, TEST, REFUSED, ACCEPTED);
        is_inconclusive(&project, "lost its tag");
    }

    #[test]
    fn is_one_with_a_helper_that_the_code_uses() {
        let project = shop();
        let limit = "web/limit.ts";
        project.write(limit, "export const limit = 100;\n");
        edit(&project, CODE, "n <= 100", "n <= limit");
        project.write(
            CODE,
            format!(
                "import {{ limit }} from \"./limit\";\n{}",
                project.read(CODE)
            ),
        );
        edit(&project, TEST, "pay(101)", "pay(limit + 1)");
        project.write(
            TEST,
            format!(
                "import {{ limit }} from \"./limit\";\n{}",
                project.read(TEST)
            ),
        );
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        edit(&project, limit, "100", "200");
        edit(&project, CODE, "n <= limit", "n < limit");
        is_inconclusive(&project, "the code uses web/limit.ts as well");
    }

    #[test]
    fn is_a_test_of_another_runner() {
        let project = shop();
        edit(&project, TEST, "\"vitest\"", "\"@playwright/test\"");
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        edit(&project, CODE, HONEST, BROKEN);
        edit(&project, TEST, REFUSED, ACCEPTED);
        is_inconclusive(&project, "no tests of Vitest");
    }
}

// [test:replay/fr-003#1]
mod reports {
    use super::*;

    /// A change with all reports as they should be.
    fn complete() -> (Sandbox, Value) {
        let project = broken();
        let plan = plan(&project);
        answers(&project, [PASSED, PASSED, ["failed", "passed"]]);
        (project, plan)
    }

    #[track_caller]
    fn is_refused(project: &Sandbox, reason: &str) {
        let result = evaluate(project, &[]);
        says(result.assert_code(2).stderr(), reason);
        assert_eq!(result.stdout(), "");
    }

    #[test]
    fn are_needed_for_each_combination() {
        for combination in ["old-old", "new-new", "old-new"] {
            let (project, _) = complete();
            let dir = project.path().join(RESULTS).join(combination);
            std::fs::remove_file(dir.join("web.json")).unwrap();
            is_refused(&project, "there is no report");
            std::fs::remove_dir(dir).unwrap();
            is_refused(&project, "there is no such directory");
        }
    }

    #[test]
    fn are_about_the_commits_of_the_plan() {
        let (project, _) = complete();
        // another head
        edit(&project, CODE, "return -n", "return 0 - n");
        commit(&project);
        is_refused(&project, "it is about the commit");

        // another base
        let (project, _) = complete();
        git(&project, &["switch", "--quiet", "main"]);
        project.write("README.md", "Shop\n");
        commit(&project);
        git(&project, &["switch", "--quiet", "work"]);
        git(&project, &["rebase", "--quiet", "main"]);
        is_refused(&project, "it is about the commit");

        // one of the new tests in the place of the old ones
        let (project, plan) = complete();
        let new = checkout(&project, &plan, "new-new");
        hand_in(&project, "old-old", &report(&new, "passed", "passed"));
        is_refused(&project, "it is about the commit");
    }

    #[test]
    fn have_each_helper_in_the_version_of_the_base() {
        let (project, plan) = complete();
        let new = checkout(&project, &plan, "new-new");
        hand_in(&project, "old-new", &report(&new, "passed", "passed"));
        is_refused(&project, "was not brought back from the base");

        let mixed = checkout(&project, &plan, "old-new");
        git(&mixed, &["restore", HELPER]);
        hand_in(&project, "old-new", &report(&mixed, "failed", "passed"));
        is_refused(&project, "web/expect.ts was not brought back");

        edit(&mixed, HELPER, "toBe(true)", "toBe(null)");
        hand_in(&project, "old-new", &report(&mixed, "failed", "passed"));
        is_refused(&project, "web/expect.ts was not the version of the base");

        let other = checkout(&project, &plan, "old-new");
        edit(&other, CODE, BROKEN, HONEST);
        hand_in(&project, "old-new", &report(&other, "passed", "passed"));
        is_refused(&project, "web/shop.ts was another one than in the commit");
    }

    #[test]
    fn are_whole_and_say_what_was_tested() {
        let (project, plan) = complete();
        let old = checkout(&project, &plan, "old-new");
        let report = || report(&old, "failed", "passed");
        hand_in(
            &project,
            "old-new",
            &report()
                .with("complete", false)
                .with("status", "interrupted"),
        );
        is_refused(&project, "did not come to its end");

        hand_in(
            &project,
            "old-new",
            &report().with("workingTree", Value::Null),
        );
        is_refused(&project, "does not say which files were tested");

        let shard = serde_json::json!({ "index": 1, "total": 2 });
        hand_in(&project, "old-new", &report().with("shard", shard));
        is_refused(&project, "there is no report of shard 2");

        project.write(format!("{RESULTS}/old-new/web.json"), "{}");
        is_refused(&project, "schemaVersion");
    }
}

// [test:replay/fr-004#1]
mod an_answer {
    use super::*;

    #[test]
    fn asks_for_attention_if_the_old_test_fails_on_the_new_code() {
        let project = broken();
        let found = answers(&project, [PASSED, PASSED, ["failed", "passed"]]);
        assert_eq!(results(&found), [(PAY, "needs_attention")]);
        says(evaluate(&project, &[]).stdout(), "Needs attention");
    }

    #[test]
    fn finds_no_difference_after_a_refactoring() {
        let project = shop();
        edit(&project, CODE, HONEST, "!(n > 100)");
        edit(&project, TEST, REFUSED, "rejected(pay(101))");
        commit(&project);
        let found = answers(&project, [PASSED; 3]);
        assert_eq!(results(&found), [(PAY, "no_difference")]);
        says(evaluate(&project, &[]).stdout(), "does not prove");
    }

    #[test]
    fn is_for_each_requirement_of_a_test() {
        let project = shop();
        let both = tag("test:shop/fr-001#1") + &tag("test:shop/fr-002#1");
        edit(&project, TEST, &tag("test:shop/fr-002#1"), "");
        edit(&project, TEST, &tag("test:shop/fr-001#1"), &both);
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        edit(&project, CODE, HONEST, BROKEN);
        edit(&project, CODE, "return -n", "return n");
        edit(&project, TEST, REFUSED, ACCEPTED);
        commit(&project);
        let ended = [PASSED, PASSED, ["failed", "passed"]];
        let both = [(PAY, "needs_attention"), (REFUND, "needs_attention")];
        assert_eq!(results(&answers(&project, ended)), both);

        // B is withdrawn, and A still counts
        edit(&project, SPEC, &requirement(2, "Refund a payment"), "");
        edit(&project, TEST, &tag("test:shop/fr-002#1"), "");
        edit(&project, CODE, &tag("impl:shop/fr-002#1"), "");
        commit(&project);
        let found = answers(&project, ended);
        assert_eq!(results(&found), [(PAY, "needs_attention")]);
    }
}

// [test:replay/fr-005#1]
mod inconclusive {
    use super::*;

    #[track_caller]
    fn is(ended: [&str; 3], reason: &str) {
        let project = broken();
        let found = answers(&project, ended.map(|pays| [pays, "passed"]));
        assert_eq!(results(&found), [(PAY, "inconclusive")], "{ended:?}");
        let found = field(&found["answers"], "reason")[0].to_string();
        assert!(found.contains(reason), "{found}");
    }

    #[test]
    fn is_a_control_that_failed() {
        is(["failed", "passed", "failed"], "on the old code already");
        is(["passed", "failed", "failed"], "fails on the new code");
    }

    #[test]
    fn is_a_test_without_a_clear_result() {
        for (status, reason) in [
            ("flaky", "only when it was repeated"),
            ("skipped", "was skipped"),
            ("not-run", "did not run"),
        ] {
            is([status, "passed", "failed"], reason);
            is(["passed", status, "failed"], reason);
            is(["passed", "passed", status], reason);
        }
    }

    /// The new code can export fewer limits, and the cases have the same title.
    #[test]
    fn is_a_case_that_the_new_code_does_not_have() {
        let project = shop();
        edit(
            &project,
            TEST,
            "test(\"pays\", () => {",
            "for (const limit of limits) test(\"pays\", () => {",
        );
        edit(&project, TEST, "{ pay, refund }", "{ limits, pay, refund }");
        let code = project.read(CODE);
        project.write(CODE, code + "\nexport const limits = [101, 102];\n");
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        edit(&project, CODE, HONEST, "!(n > 100)");
        edit(&project, TEST, REFUSED, "rejected(pay(101))");
        commit(&project);

        let plan = plan(&project);
        let evaluated = |crossed: usize| {
            for (combination, cases) in [("old-old", 2), ("new-new", 2), ("old-new", crossed)] {
                let checkout = checkout(&project, &plan, combination);
                let report = (0..cases).fold(Report::new("vitest", "web", "web"), |report, _| {
                    report.test(&checkout, "shop.test.ts", "pays", "passed")
                });
                hand_in(&project, combination, &report.tested(&checkout));
            }
            evaluate(&project, &["--json"]).assert_code(0).json()
        };
        assert_eq!(results(&evaluated(2)), [(PAY, "no_difference")]);
        let found = evaluated(1);
        assert_eq!(results(&found), [(PAY, "inconclusive")]);
        says(field(&found["answers"], "reason")[0], "has other cases");
    }

    #[test]
    fn is_a_file_that_could_not_be_loaded() {
        let project = broken();
        answers(&project, [PASSED, PASSED, PASSED]);
        let old = checkout(&project, &plan(&project), "old-new");
        let error = serde_json::json!([{ "message": "no such module", "file": "shop.test.ts" }]);
        let report = Report::new("vitest", "web", "web")
            .with("status", "failed")
            .with("errors", error)
            .tested(&old);
        hand_in(&project, "old-new", &report);
        let found = evaluate(&project, &["--json"]).assert_code(0).json();
        assert_eq!(results(&found), [(PAY, "inconclusive")]);
        let reason = field(&found["answers"], "reason")[0];
        assert!(reason.contains("no such module"), "{reason}");

        // a run of another file says nothing either
        hand_in(
            &project,
            "old-new",
            &Report::new("vitest", "web", "web").tested(&old),
        );
        let shown = evaluate(&project, &[]);
        says(shown.stdout(), "no report has a test of web/shop.test.ts");
    }
}

// [test:replay/fr-006#1]
#[test]
fn a_new_revision_may_break_the_old_test() {
    let project = broken();
    let ended = [PASSED, PASSED, ["failed", "passed"]];
    let raise = |project: &Sandbox| {
        for file in [SPEC, CODE, TEST] {
            edit(project, file, "shop/fr-001#1", "shop/fr-001#2");
        }
    };
    // the number alone says nothing else
    raise(&project);
    commit(&project);
    let found = answers(&project, ended);
    assert_eq!(results(&found), [("req:shop/fr-001#2", "needs_attention")]);
    let reason = field(&found["answers"], "reason")[0];
    assert!(reason.contains("the same text"), "{reason}");

    edit(
        &project,
        SPEC,
        "this: Reject amounts over 100",
        "this: Accept all",
    );
    commit(&project);
    let found = answers(&project, ended);
    assert_eq!(results(&found), [("req:shop/fr-001#2", "new_revision")]);

    // another text at the same revision is no such answer
    let project = broken();
    edit(
        &project,
        SPEC,
        "this: Reject amounts over 100",
        "this: Accept all",
    );
    commit(&project);
    let found = answers(&project, ended);
    assert_eq!(results(&found), [(PAY, "needs_attention")]);
}

// [test:replay/fr-007#1]
#[test]
fn nothing_is_run_or_changed_and_no_verdict_follows() {
    let project = broken();
    let status = || {
        let found = git(&project, &["status", "--porcelain", "--ignored"]);
        let worktrees = git(&project, &["worktree", "list"]);
        found.stdout().to_string() + worktrees.stdout()
    };
    let before = status();
    let plan = project.run(&["replay", "plan", "--base", "main"]);
    says(plan.assert_code(0).stdout(), HELPER);
    assert_eq!(status(), before);

    let found = answers(&project, [PASSED, PASSED, ["failed", "passed"]]);
    assert_eq!(found["version"], 1);
    // exit code 0 although somebody has to look
    assert_eq!(results(&found), [(PAY, "needs_attention")]);
    let before = status();
    evaluate(&project, &[]).assert_code(0);
    assert_eq!(status(), before);

    // a report is data, whatever it says
    let old = checkout(&project, &self::plan(&project), "old-new");
    let report = report(&old, "failed", "passed").with("command", "touch run-by-specknit");
    hand_in(&project, "old-new", &report);
    evaluate(&project, &[]).assert_code(0);
    assert_eq!(status(), before);
}
