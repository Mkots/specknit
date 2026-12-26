//! Reports in specknit's own format: what they prove, and what they do not.
//! `tests/runners.rs` has the ones of real runs.

mod common;

use std::path::Path;
use std::time::{Duration, SystemTime};

use common::example::{commit, git};
use common::report::Report;
use common::{CliResult, Sandbox, tag};
use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};
use specknit::runners::{Runner, Specknit, Status, TestRun};

const FILE: &str = "cart.test.ts";
const RESULTS: &str = ".specknit/results";

/// A project with one requirement and `source`, in which `TAG` is its tag.
fn project(source: &str) -> Sandbox {
    let project = Sandbox::initialized();
    project.write(
        "specs/001-shop/spec.md",
        "# Feature Specification: Shop\n\n`req:shop/cart#1`\n\nA cart.\n\nNeeds: test\n",
    );
    project.write(FILE, source.replace("TAG\n", &tag("test:shop/cart#1")));
    project
}

const ADDS: &str = "TAG\ntest('adds', () => {})\n";

/// The report of a run in which `adds` ended so.
fn adds(project: &Sandbox, status: &str) -> Report {
    Report::new("vitest", "unit", ".").test(project, FILE, "adds", status)
}

fn verify(project: &Sandbox) -> CliResult {
    project.run(&["verify", "--json"])
}

/// The only tag of the project.
#[track_caller]
fn the_tag(result: &CliResult) -> Value {
    let report = result.json();
    let tags = report["tags"].as_array().unwrap();
    assert_eq!(tags.len(), 1, "{result}");
    tags[0].clone()
}

/// `name [project]: status` of each test at the tag.
fn cases(tag: &Value) -> Vec<String> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let tests = tag["tests"].as_array().unwrap().iter();
    tests
        .map(|test| {
            let context = text(&test["context"]);
            let context = match context.as_str() {
                "" => String::new(),
                name => format!(" [{name}]"),
            };
            format!(
                "{}{context}: {}",
                text(&test["name"]),
                text(&test["status"])
            )
        })
        .collect()
}

#[track_caller]
fn assert_verified(project: &Sandbox) {
    let result = verify(project);
    assert_eq!(the_tag(result.assert_code(0))["verified"], true);
}

/// The reason why nothing is known about the tag.
#[track_caller]
fn unresolved(project: &Sandbox) -> String {
    let result = verify(project);
    let tag = the_tag(result.assert_code(1));
    assert_eq!(tag["verified"], false);
    match tag["reason"].as_str() {
        Some(reason) => reason.to_string(),
        None => panic!("no reason\n{result}"),
    }
}

/// There is no verdict, and the message has these parts.
#[track_caller]
fn assert_refused(result: &CliResult, parts: &[&str]) {
    assert_eq!(result.assert_code(2).stdout(), "");
    for part in parts {
        assert!(
            result.stderr().contains(part),
            "{part} is missing\n{result}"
        );
    }
}

/// The same for `verify` or `gate`, which has its reasons in the output.
#[track_caller]
fn assert_no_verdict(result: &CliResult, parts: &[&str]) {
    let all = format!("{}{}", result.assert_code(2).stdout(), result.stderr());
    for part in parts {
        assert!(all.contains(part), "{part} is missing\n{result}");
    }
}

/// The published examples of one kind, by name.
fn examples(kind: &str) -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let files = std::fs::read_dir(root.join("schemas/examples").join(kind)).unwrap();
    let mut examples: Vec<_> = files
        .map(|file| {
            let path = file.unwrap().path();
            let name = path.file_stem().unwrap().to_str().unwrap().to_string();
            (name, std::fs::read_to_string(path).unwrap())
        })
        .collect();
    examples.sort();
    assert!(!examples.is_empty(), "no {kind} examples");
    examples
}

/// Read a report where the files of the examples exist.
fn read(text: &str) -> Result<TestRun, String> {
    let project = Sandbox::new();
    for file in ["a.test.ts", "packages/cart/src/cart.test.ts"] {
        project.write(file, "");
    }
    Specknit.read(text, project.path())
}

// [test:reporters/fr-002#1]
mod an_unusable_report {
    use super::*;

    #[test]
    fn is_told_from_a_usable_one_like_the_contract_says() {
        for (name, text) in examples("valid") {
            let run = read(&text);
            assert!(run.is_ok(), "{name}: {run:?}");
        }
        for kind in ["malformed", "contradictory"] {
            for (name, text) in examples(kind) {
                let run = read(&text);
                assert!(run.is_err(), "{name} is accepted: {run:?}");
            }
        }
    }

    #[test]
    fn has_a_reason() {
        let examples: Vec<_> = ["malformed", "contradictory"]
            .into_iter()
            .flat_map(examples)
            .collect();
        for (name, reason) in [
            ("other-version", "version 2 of the format"),
            ("no-version", "no `schemaVersion`"),
            ("unknown-scope", "unknown variant"),
            ("line-without-column", "a line and a column"),
            ("same-id-twice", "the `id` of another one"),
            ("shard-beyond-total", "no such shard"),
            ("passed-although-incomplete", "not complete"),
            ("passed-with-a-failed-test", "failed, but the run passed"),
            ("retries-out-of-order", "out of order"),
        ] {
            let example = examples.iter().find(|(other, _)| other == name);
            let error = read(&example.unwrap().1).unwrap_err();
            assert!(error.contains(reason), "{name}: {error}");
        }
    }

    #[test]
    fn gives_no_verdict() {
        let project = project(ADDS);
        let report = adds(&project, "passed").with("status", "interrupted");
        report.write(&project);
        assert_refused(
            &verify(&project),
            &["unit.json", "interrupted, but is complete"],
        );
        project.write(format!("{RESULTS}/unit.json"), "{");
        assert_refused(&verify(&project), &["unit.json", "EOF"]);
    }
}

// [test:reporters/fr-003#1]
mod paths {
    use super::*;

    #[test]
    fn are_the_same_in_another_directory() {
        let source = project(ADDS);
        adds(&source, "passed").write(&source);
        let report = source.read(format!("{RESULTS}/unit.json"));
        assert!(!report.contains(source.path().to_str().unwrap()));

        let other = project(ADDS);
        other.write(format!("{RESULTS}/unit.json"), report);
        assert_verified(&other);
    }

    #[test]
    fn cannot_leave_the_workspace() {
        for (file, refused) in [
            ("../a.test.ts", true),
            ("/a.test.ts", true),
            ("C:/a.test.ts", true),
            ("src\\a.test.ts", true),
            ("a..b/a.test.ts", false),
        ] {
            let project = project(ADDS);
            project.write("a..b/a.test.ts", "");
            let mut report = adds(&project, "passed");
            report.value["tests"][0]["file"] = file.into();
            let read = Specknit.read(&report.text(), project.path());
            assert_eq!(read.is_err(), refused, "{file}: {read:?}");
            let report = report.with("root", "../elsewhere");
            assert!(Specknit.read(&report.text(), project.path()).is_err());
        }
    }

    #[test]
    fn have_to_name_a_file_that_exists() {
        let project = project(ADDS);
        let mut report = adds(&project, "passed");
        report.value["root"] = "gone".into();
        report.write(&project);
        assert_refused(&verify(&project), &["gone/cart.test.ts", "none of which"]);
    }
}

// [test:reporters/fr-004#1]
mod a_tag_at_a_test {
    use super::*;

    const ROWS: &str = "TAG\ntest.each([1, 2, 3])('row %i', () => {})\n";

    /// Three rows, which are declared at the same place.
    fn rows(project: &Sandbox, last: &str) -> Report {
        let mut report = Report::new("vitest", "unit", ".");
        for (index, status) in ["passed", "passed", last].into_iter().enumerate() {
            report = report.test(project, FILE, "row %i", status);
            report.value["tests"][index]["title"] = format!("row {}", index + 1).into();
        }
        report
    }

    #[test]
    fn needs_every_row_of_its_table() {
        let project = project(ROWS);
        rows(&project, "passed").write(&project);
        assert_verified(&project);
        for status in ["failed", "skipped", "not-run"] {
            rows(&project, status).write(&project);
            let result = verify(&project);
            let tag = the_tag(result.assert_code(1));
            assert_eq!(tag["verified"], false);
            let last = format!("row 3: {status}");
            let expected = ["row 1: passed", "row 2: passed", &last];
            assert_eq!(cases(&tag), expected);
        }
        let text = project.run(&["verify"]);
        assert!(text.stdout().contains("cart.test.ts row 3: did not run"));
    }

    #[test]
    fn needs_every_project_that_has_it() {
        let project = project(ADDS);
        for (last, code) in [("passed", 0), ("failed", 1)] {
            Report::new("playwright", "e2e", ".")
                .test_in(&project, FILE, "adds", "desktop", "passed")
                .test_in(&project, FILE, "adds", "phone", last)
                .write(&project);
            let result = verify(&project);
            let tag = the_tag(result.assert_code(code));
            let phone = format!("adds [phone]: {last}");
            assert_eq!(cases(&tag), ["adds [desktop]: passed", &phone]);
        }
    }

    #[test]
    fn is_not_found_by_a_title_or_the_nearest_line() {
        // the test with the same title passed, and the one at the tag did not run
        let source = "TAG\ntest('adds', () => {})\ntest('adds', () => {})\n";
        let project = project(source);
        let mut report = adds(&project, "passed");
        report.value["tests"][0]["line"] = 3.into();
        report.write(&project);
        let result = verify(&project);
        let tag = the_tag(result.assert_code(1));
        assert_eq!(cases(&tag), ["adds: not-run"]);
        // a column decides, too
        report.value["tests"][0]["line"] = 2.into();
        report.value["tests"][0]["column"] = 2.into();
        report.write(&project);
        verify(&project).assert_code(1);
    }

    #[test]
    fn does_not_get_the_case_of_another_test_at_its_place() {
        let project = project(ADDS);
        let mut report = adds(&project, "passed");
        report.value["tests"][0]["title"] = "removes".into();
        report.write(&project);
        let result = verify(&project);
        assert_eq!(cases(&the_tag(result.assert_code(1))), ["adds: not-run"]);
    }

    #[test]
    fn with_a_computed_title_is_found() {
        let project = project("TAG\ntest(name(), () => {})\n");
        let mut report = Report::new("vitest", "unit", ".");
        report.value["tests"] = json!([{
            "id": "1", "file": FILE, "line": 2, "column": 1,
            "suite": [], "title": "whatever", "status": "passed",
        }]);
        report.write(&project);
        assert_verified(&project);
    }
}

// [test:reporters/fr-005#1]
mod a_tag_at_a_suite {
    use super::*;

    const SUITES: &str = "\
TAG
describe('cart', () => {
  test('adds', () => {})
  helper()
})
describe('cart', () => {
  test('empties', () => {})
})
";

    /// Two suites with one title, of which each has a case.
    fn report(project: &Sandbox, titles: [&str; 2], statuses: [&str; 2]) -> Report {
        let mut report = Report::new("vitest", "unit", ".")
            .test(project, FILE, titles[0], statuses[0])
            .test(project, FILE, titles[1], statuses[1]);
        for (test, line) in [(0, 2), (1, 6)] {
            let test = &mut report.value["tests"][test];
            test["suite"] = json!(["cart"]);
            test["suiteLocations"] = json!([{ "line": line, "column": 1 }]);
        }
        report
    }

    #[test]
    fn stands_for_the_suite_at_its_place() {
        let project = project(SUITES);
        report(&project, ["adds", "empties"], ["passed", "failed"]).write(&project);
        assert_verified_with_failures(&project, &["cart > adds: passed"]);
        report(&project, ["adds", "empties"], ["failed", "passed"]).write(&project);
        let result = verify(&project);
        let tag = the_tag(result.assert_code(1));
        assert_eq!(cases(&tag), ["cart > adds: failed"]);
    }

    #[test]
    fn includes_tests_that_only_the_run_knows() {
        let project = project(SUITES);
        let mut report = report(&project, ["adds", "empties"], ["passed", "failed"]);
        let mut helper = report.value["tests"][0].clone();
        helper["id"] = "helper".into();
        helper["title"] = "from a helper".into();
        helper["file"] = FILE.into();
        helper["line"] = 40.into();
        helper["status"] = "failed".into();
        helper["attempts"] = json!([{ "retry": 0, "status": "failed" }]);
        report.value["tests"].as_array_mut().unwrap().push(helper);
        report.write(&project);
        let result = verify(&project);
        assert_eq!(
            cases(&the_tag(result.assert_code(1))),
            ["cart > adds: passed", "cart > from a helper: failed"]
        );
    }

    #[test]
    fn needs_a_case_for_every_test_in_the_source() {
        let project = project(SUITES);
        let mut report = report(&project, ["adds", "empties"], ["passed", "passed"]);
        report.value["tests"].as_array_mut().unwrap().remove(0);
        report.write(&project);
        let result = verify(&project);
        let tag = the_tag(result.assert_code(1));
        assert_eq!(cases(&tag), ["cart > adds: not-run"]);
    }

    #[track_caller]
    fn assert_verified_with_failures(project: &Sandbox, expected: &[&str]) {
        let result = verify(project);
        let tag = the_tag(&result);
        assert_eq!(tag["verified"], true, "{result}");
        assert_eq!(cases(&tag), expected);
    }
}

// [test:reporters/fr-006#1]
mod nothing_is_proven {
    use super::*;

    #[test]
    fn without_positions() {
        let project = project(ADDS);
        let mut report = adds(&project, "passed");
        let test = report.value["tests"][0].as_object_mut().unwrap();
        test.remove("line");
        test.remove("column");
        report.write(&project);
        let reason = unresolved(&project);
        assert!(reason.contains("vitest has no positions"), "{reason}");
    }

    #[test]
    fn by_a_table_without_rows() {
        let project = project("TAG\ntest.each([])('none %i', () => {})\ntest('other', f)\n");
        Report::new("vitest", "unit", ".")
            .test(&project, FILE, "other", "passed")
            .write(&project);
        assert!(unresolved(&project).contains("has no rows"));
    }

    #[test]
    fn by_a_filtered_run_of_a_table() {
        let project = project("TAG\ntest.each([1, 2])('row', () => {})\n");
        Report::new("vitest", "unit", ".")
            .test(&project, FILE, "row", "passed")
            .with("scope", "filtered")
            .with("scopeReason", "--testNamePattern")
            .write(&project);
        let reason = unresolved(&project);
        assert!(
            reason.contains("how many cases") && reason.contains("--testNamePattern"),
            "{reason}"
        );
    }
}

// [test:reporters/fr-007#1]
mod a_partial_run {
    use super::*;

    #[test]
    fn is_never_clean() {
        let project = project(ADDS);
        for (change, reason) in [
            (json!({ "scope": "filtered" }), "only a part of the tests"),
            (json!({ "scope": "unknown" }), "it is unknown whether"),
            (
                json!({ "complete": false, "status": "interrupted" }),
                "did not come to its end",
            ),
            (json!({ "status": "failed" }), "no test says why"),
        ] {
            let mut report = adds(&project, "passed");
            for (field, value) in change.as_object().unwrap() {
                report.value[field] = value.clone();
            }
            report.write(&project);
            let result = verify(&project);
            // the result of the test is still there
            assert_eq!(the_tag(result.assert_code(1))["verified"], true);
            let found = &result.json()["sources"][0]["problems"][0];
            assert!(found.as_str().unwrap().contains(reason), "{result}");
        }
    }

    #[test]
    fn is_named_in_every_output() {
        let project = project(ADDS);
        adds(&project, "passed")
            .with("scope", "filtered")
            .with("scopeReason", "--grep")
            .write(&project);
        let args = ["verify", "--github-actions", "--html-report", "report.html"];
        let result = project.run_with_env(&args, &[("GITHUB_STEP_SUMMARY", "summary.md")]);
        let text = result.assert_code(1).stdout();
        let reason = "unit: only a part of the tests was selected (--grep)";
        assert!(text.contains(&format!("✘ run  {reason}")), "{result}");
        for file in ["report.html", "summary.md"] {
            let report = project.read(file);
            assert!(report.contains("--grep"), "{file}: {report}");
        }
    }
}

// [test:reporters/fr-008#1]
mod an_error_outside_of_tests {
    use super::*;

    const HOOK: &str = "\
describe('cart', () => {
  TAG
  test('adds', () => {})
})
describe('list', () => {
  test('sorts', () => {})
})
";

    /// `adds` passed in two projects, and there is an error.
    fn report(project: &Sandbox, error: Value) -> Report {
        let mut report = Report::new("vitest", "unit", ".")
            .test_in(project, FILE, "adds", "a", "passed")
            .test_in(project, FILE, "adds", "b", "passed");
        for test in 0..2 {
            let test = &mut report.value["tests"][test];
            test["suite"] = json!(["cart"]);
            test["suiteLocations"] = json!([{ "line": 1, "column": 1 }]);
        }
        report.value["errors"] = json!([error]);
        report.with("status", "failed")
    }

    #[test]
    fn counts_for_the_tests_in_its_scope() {
        let suite = |name: &str, line: usize| {
            json!({
                "message": "no", "file": FILE,
                "suite": [name], "suiteLocations": [{ "line": line, "column": 1 }],
            })
        };
        let mut in_project = suite("cart", 1);
        in_project["project"] = "b".into();
        let mut in_another_project = suite("cart", 1);
        in_another_project["project"] = "c".into();
        for (error, concerned) in [
            (json!({ "message": "no" }), true),
            (json!({ "message": "no", "file": FILE }), true),
            (json!({ "message": "no", "file": "other.test.ts" }), false),
            (suite("cart", 1), true),
            (suite("list", 5), false),
            (in_project, true),
            (in_another_project, false),
        ] {
            let project = project(HOOK);
            report(&project, error.clone()).write(&project);
            let result = verify(&project);
            let tag = the_tag(&result);
            assert_eq!(tag["verified"], !concerned, "{error}\n{result}");
            if concerned {
                let shown = cases(&tag).pop().unwrap();
                assert!(shown.contains("error outside of a test: no"), "{shown}");
            }
        }
    }

    #[test]
    fn of_the_whole_run_is_never_clean() {
        let project = project("test('other', () => {})\n");
        project.write("specs/001-shop/spec.md", "Nothing.\n");
        Report::new("vitest", "unit", ".")
            .test(&project, FILE, "other", "passed")
            .with("errors", json!([{ "message": "no memory" }]))
            .with("status", "failed")
            .write(&project);
        let result = project.run(&["verify"]);
        assert!(result.assert_code(1).stdout().contains("no memory"));
    }
}

// [test:reporters/fr-009#1]
#[test]
fn an_expected_failure_verifies_nothing() {
    let project = project("TAG\ntest.fails('adds', () => {})\n");
    adds(&project, "expected-failure").write(&project);
    let result = verify(&project);
    let tag = the_tag(result.assert_code(1));
    assert_eq!(cases(&tag), ["adds: expected-failure"]);
    let text = project.run(&["verify"]);
    assert!(text.stdout().contains("failed as expected"), "{text}");

    // it passed, which the test does not expect
    let mut report = adds(&project, "passed").with("status", "failed");
    report.value["tests"][0]["expectedStatus"] = "failed".into();
    let run = Specknit.read(&report.text(), project.path()).unwrap();
    assert_eq!(run.cases[0].status, Status::Failed);
}

/// Write one shard of the source `unit`.
fn shard(project: &Sandbox, report: Report, index: usize, total: usize) {
    let shard = json!({ "index": index, "total": total });
    let report = report.with("shard", shard).text();
    project.write(
        format!("{RESULTS}/job-{index}/unit.{index}-of-{total}.json"),
        report,
    );
}

const TWO: &str =
    "TAG\ndescribe('cart', () => {\n  test('adds', () => {})\n  test('empties', () => {})\n})\n";

/// Each shard has one of two tests.
fn sharded() -> Sandbox {
    sharded_at([None, None])
}

/// The same with the commits that the shards name.
fn sharded_at(commits: [Option<&str>; 2]) -> Sandbox {
    let project = project(TWO);
    for (index, title) in [(1, "adds"), (2, "empties")] {
        let mut report = Report::new("vitest", "unit", ".").test(&project, FILE, title, "passed");
        let test = &mut report.value["tests"][0];
        test["suite"] = json!(["cart"]);
        test["suiteLocations"] = json!([{ "line": 2, "column": 1 }]);
        if let Some(commit) = commits[index - 1] {
            report = report.with("commit", commit);
        }
        shard(&project, report, index, 2);
    }
    project
}

// [test:reporters/fr-010#2]
mod a_set_of_reports {
    use super::*;

    #[test]
    fn counts_together() {
        let project = sharded();
        let result = verify(&project);
        let tag = the_tag(result.assert_code(0));
        assert_eq!(
            cases(&tag),
            ["cart > adds: passed", "cart > empties: passed"]
        );
        assert_eq!(result.json()["sources"].as_array().unwrap().len(), 1);
        // downloaded twice
        let copy = project.read(format!("{RESULTS}/job-1/unit.1-of-2.json"));
        project.write(format!("{RESULTS}/again/unit.json"), copy);
        assert_verified(&project);
    }

    #[test]
    fn has_to_be_complete() {
        let project = sharded();
        std::fs::remove_dir_all(project.path().join(RESULTS).join("job-2")).unwrap();
        assert_refused(
            &verify(&project),
            &["`unit` has 2 shards", "no report of shard 2"],
        );
    }

    #[test]
    fn has_no_contradiction() {
        // another result for the same part
        let project = sharded();
        let copy = project.read(format!("{RESULTS}/job-1/unit.1-of-2.json"));
        let other = copy.replace("\"local\"", "\"local\" ");
        project.write(format!("{RESULTS}/again/unit.json"), other);
        assert_refused(&verify(&project), &["both about shard 1 of 2", "sourceId"]);

        // a report of all of them
        let project = sharded();
        adds(&project, "passed").write(&project);
        assert_refused(&verify(&project), &["divide the source `unit` differently"]);

        // one that another run left
        let project = sharded();
        let mut old = adds(&project, "passed").with("sourceId", "old");
        old.value["runId"] = "github-1".into();
        old.write(&project);
        assert_refused(
            &verify(&project),
            &["`github-1`", "`local`", "SPECKNIT_RUN_ID"],
        );
    }

    #[test]
    fn spans_all_entries_of_the_settings() {
        let project = project(ADDS);
        adds(&project, "passed").write(&project);
        let other = adds(&project, "passed").with("runId", "github-1");
        project.write("other.json", other.text());
        project.write(
            "specknit.toml",
            "[[verify.reports]]\nrunner = \"specknit\"\n\n\
             [[verify.reports]]\nrunner = \"specknit\"\nresults = \"other.json\"\n",
        );
        assert_refused(&verify(&project), &["`github-1`", "`local`"]);
    }

    #[test]
    fn has_shards_of_one_commit() {
        let (a, b) = ("a".repeat(40), "b".repeat(40));
        assert_verified(&sharded_at([Some(&a), Some(&a)]));

        let files = ["unit.1-of-2.json", "unit.2-of-2.json"];
        let project = sharded_at([Some(&a), Some(&b)]);
        for result in [verify(&project), project.run(&["gate"])] {
            assert_no_verdict(&result, &[files[0], files[1], &a, &b]);
        }
        // Changes are another state of the code, whichever shard had them.
        for commits in [[Some(a.as_str()), None], [None, Some(a.as_str())]] {
            let project = sharded_at(commits);
            for result in [verify(&project), project.run(&["gate"])] {
                assert_no_verdict(&result, &[files[0], files[1], &a, "with changes"]);
            }
        }
    }
}

// [test:reporters/fr-019#1]
mod the_sources_of_a_run {
    use super::*;

    fn sources(run: &str, commits: [Option<&str>; 3]) -> Sandbox {
        let project = project(ADDS);
        for (source, commit) in ["one", "two", "three"].into_iter().zip(commits) {
            let mut report = adds(&project, "passed").with("runId", run);
            report = report.with("sourceId", source);
            if let Some(commit) = commit {
                report = report.with("commit", commit);
            }
            project.write(format!("{RESULTS}/{source}.json"), report.text());
        }
        project
    }

    #[test]
    fn name_one_commit() {
        let (a, b) = ("a".repeat(40), "b".repeat(40));
        // The one without a commit does not hide the difference.
        let project = sources("github-1", [Some(&a), None, Some(&b)]);
        for result in [verify(&project), project.run(&["gate"])] {
            assert_no_verdict(
                &result,
                &["one.json", "three.json", &a, &b, "SPECKNIT_RUN_ID"],
            );
        }
        assert_verified(&sources("github-1", [Some(&a), None, Some(&a)]));
    }

    #[test]
    fn are_the_last_runs_outside_of_ci() {
        let (a, b) = ("a".repeat(40), "b".repeat(40));
        assert_verified(&sources("local", [Some(&a), None, Some(&b)]));
    }
}

// [test:reporters/fr-011#1]
mod an_expected_report {
    use super::*;

    fn expect(project: &Sandbox, settings: &str) {
        let entry = format!("[[verify.reports]]\nrunner = \"specknit\"\n{settings}\n");
        project.write("specknit.toml", entry);
    }

    #[test]
    fn has_to_be_there() {
        let project = project(ADDS);
        Report::new("playwright", "e2e", ".")
            .test_in(&project, FILE, "adds", "desktop", "passed")
            .write(&project);
        for (settings, missing) in [
            (
                "source = \"e2e\"\nprojects = [\"desktop\"]\nshards = 1",
                None,
            ),
            ("source = \"unit\"", Some("no report of the source `unit`")),
            (
                "source = \"e2e\"\nprojects = [\"desktop\", \"phone\"]",
                Some("expected projects `phone`"),
            ),
            ("source = \"e2e\"\nshards = 3", Some("`shards` is 3")),
        ] {
            expect(&project, settings);
            match missing {
                None => assert_verified(&project),
                Some(part) => assert_refused(&verify(&project), &[part]),
            }
        }
    }

    #[test]
    fn is_only_named_for_a_runner_that_tells() {
        let project = project(ADDS);
        project.write(
            "specknit.toml",
            "[[verify.reports]]\nrunner = \"nextest\"\nsource = \"unit\"\n",
        );
        assert_refused(
            &verify(&project),
            &["specknit.toml:3:", "do not name a source"],
        );
        expect(&project, "shards = 0");
        assert_refused(&verify(&project), &["specknit.toml:3:"]);
    }
}

// [test:reporters/fr-012#1]
mod without_settings {
    use super::*;

    const JUNIT: &str = "target/nextest/default/junit.xml";

    #[test]
    fn the_reports_are_found() {
        let project = project(ADDS);
        assert_refused(&verify(&project), &[RESULTS, "Add the reporter"]);
        adds(&project, "passed").write(&project);
        assert_verified(&project);
        // from any directory
        project.write("deep/file.txt", "");
        project.run_in("deep", &["verify"]).assert_code(0);
    }

    #[test]
    fn a_cargo_project_has_the_report_of_nextest() {
        let project = project(ADDS);
        project.write(
            "Cargo.toml",
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        );
        project.write("src/lib.rs", "");
        assert_refused(&verify(&project), &["junit.xml"]);
        adds(&project, "passed").write(&project);
        assert_refused(
            &verify(&project),
            &[RESULTS, "nextest", "[[verify.reports]]"],
        );
    }

    #[test]
    fn options_come_before_a_profile_and_a_profile_before_the_rest() {
        let project = project(ADDS);
        for (name, status) in [("found", "passed"), ("shared", "failed")] {
            let report = adds(&project, status).text();
            let place = match name {
                "found" => format!("{RESULTS}/unit.json"),
                _ => format!("{name}.json"),
            };
            project.write(place, report);
        }
        project.write("profile.json", adds(&project, "skipped").text());
        project.write("option.json", adds(&project, "flaky").text());
        let status = |args: &[&str]| {
            let result = project.run(&[args, &["--json"]].concat());
            cases(&the_tag(&result)).join(", ")
        };
        assert_eq!(status(&["verify"]), "adds: passed");
        project.write(
            "specknit.toml",
            "[[verify.reports]]\nrunner = \"specknit\"\nresults = \"shared.json\"\n\n\
             [[profiles.ci.verify.reports]]\nrunner = \"specknit\"\nresults = \"profile.json\"\n",
        );
        assert_eq!(status(&["verify"]), "adds: failed");
        assert_eq!(status(&["--profile", "ci", "verify"]), "adds: skipped");
        let named = ["--runner", "specknit", "--results", "option.json"];
        let args = [&["--profile", "ci", "verify"][..], &named].concat();
        assert_eq!(status(&args), "adds: flaky");
    }

    #[test]
    fn nextest_is_not_affected() {
        // the option names a file of nextest, whatever else is there
        let project = project(ADDS);
        adds(&project, "passed").write(&project);
        project.write(JUNIT, "<testsuites timestamp=\"2999-01-01T00:00:00Z\"/>");
        assert_refused(
            &project.run(&["verify", "--results", JUNIT]),
            &["Cargo project"],
        );
    }
}

// [test:reporters/fr-013#2]
mod after_a_move {
    use super::*;

    /// A repository with a report that is older than every file, as in a new
    /// checkout.
    fn checkout(with_commit: bool) -> Sandbox {
        let project = project(ADDS);
        project.write(".gitignore", ".specknit/\n");
        git(&project, &["init", "--quiet", "--initial-branch=main"]);
        commit(&project);
        let head = git(&project, &["rev-parse", "HEAD"]);
        let before = Timestamp::now() - SignedDuration::from_hours(1);
        let mut report = adds(&project, "passed").started(before);
        if with_commit {
            report = report.with("commit", head.stdout().trim());
        }
        report.write(&project);
        project
    }

    #[test]
    fn the_same_commit_counts() {
        assert_verified(&checkout(true));
        assert_refused(&verify(&checkout(false)), &["older than", FILE]);
    }

    #[test]
    fn a_change_makes_the_report_outdated() {
        let changed = checkout(true);
        changed.write(FILE, changed.read(FILE) + "// new\n");
        assert_refused(&verify(&changed), &["another content", FILE]);
        commit(&changed);
        assert_refused(&verify(&changed), &["another content", FILE]);

        // another commit with the same code
        let next = checkout(true);
        next.write("specs/002-more/spec.md", "More.\n");
        commit(&next);
        assert_verified(&next);

        let untracked = checkout(true);
        untracked.write("other.ts", tag("impl:shop/cart#1"));
        assert_refused(&verify(&untracked), &["another content", "other.ts"]);
    }

    #[test]
    fn a_copy_is_as_old_as_the_run() {
        let project = checkout(false);
        let report = project.path().join(RESULTS).join("unit.json");
        let file = std::fs::File::options().write(true).open(report).unwrap();
        let later = SystemTime::now() + Duration::from_secs(3600);
        file.set_modified(later).unwrap();
        assert_refused(&verify(&project), &["older than", FILE]);
    }
}

// [test:reporters/fr-014#1]
mod the_migration {
    use super::*;

    const GUIDE: &str = "docs/migrations/0.2.md";

    #[test]
    fn is_explained_for_old_options_and_settings() {
        for runner in ["vitest", "playwright"] {
            let package = format!("@mkots/specknit-{runner}");
            let parts = [package.as_str(), GUIDE, "was removed"];
            let project = project(ADDS);
            let args = ["verify", "--runner", runner, "--results", "report.json"];
            assert_refused(&project.run(&args), &parts);
            let settings =
                format!("[[verify.reports]]\nrunner = \"{runner}\"\nresults = \"report.json\"\n");
            project.write("specknit.toml", settings);
            for command in ["verify", "lint", "trace"] {
                let result = project.run(&[command]);
                assert_refused(&result, &parts);
                assert_refused(&result, &["specknit.toml:2:"]);
            }
        }
        let guide = Path::new(env!("CARGO_MANIFEST_DIR")).join(GUIDE);
        assert!(guide.is_file());
    }

    #[test]
    fn is_explained_for_a_report_of_the_runner_itself() {
        for (runner, report) in [
            ("vitest", json!({ "startTime": 1, "testResults": [] })),
            (
                "playwright",
                json!({ "config": {}, "suites": [], "stats": {} }),
            ),
        ] {
            let project = project(ADDS);
            project.write(format!("{RESULTS}/old.json"), report.to_string());
            let package = format!("@mkots/specknit-{runner}");
            assert_refused(&verify(&project), &["old.json", &package, GUIDE]);
        }
    }
}
