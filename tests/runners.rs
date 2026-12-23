//! `specknit verify` with several runners, on reports of real runs. See
//! `tests/fixtures/runners/README.md`.

mod common;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::adapter::Example;
use common::{CliResult, Sandbox};
use serde_json::Value;
use specknit::error::{Error, Outcome, Result};
use specknit::runners::{
    ExpectedTest, Names, Nextest, Playwright, Registry, Runner, Selection, Status, Suite, TestCase,
    TestRun, TestSources, Unresolved, Vitest, real,
};

const CART: &str = "packages/cart/test/total.test.ts";
const ORDERS: &str = "packages/orders/test/total.test.ts";
const CHECKOUT: &str = "packages/e2e/tests/checkout.spec.ts";

/// 2026-12-01, before the fixtures were generated.
fn before_the_runs() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_796_083_200)
}

fn change(project: &Sandbox, file: &str, time: SystemTime) {
    let file = std::fs::File::options()
        .write(true)
        .open(project.path().join(file))
        .unwrap();
    file.set_modified(time).unwrap();
}

/// A copy of a project whose reports were written in it.
fn fixture(name: &str) -> Sandbox {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/runners")
        .join(name);
    let project = Sandbox::new();
    let root = real(project.path()).display().to_string();
    let mut directories = vec![source.clone()];
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                directories.push(path);
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let file = path.strip_prefix(&source).unwrap().to_str().unwrap();
            project.write(file, text.replace("/fixture", &root));
            change(&project, file, before_the_runs());
        }
    }
    project
}

/// Replace text in a file, which still counts as unchanged.
#[track_caller]
fn edit(project: &Sandbox, file: &str, from: &str, to: &str) {
    let text = project.read(file);
    assert!(text.contains(from), "{from} is not in {file}");
    project.write(file, text.replacen(from, to, 1));
    change(project, file, before_the_runs());
}

fn verify(project: &Sandbox) -> CliResult {
    project.run(&["verify", "--json"])
}

/// The report about the tag with this ID, without its revision.
#[track_caller]
fn tag<'a>(report: &'a Value, id: &str) -> &'a Value {
    let tags = report["tags"].as_array().unwrap();
    let is_it = |tag: &&Value| {
        let found = tag["id"].as_str().unwrap();
        found.split('#').next() == Some(id)
    };
    match tags.iter().find(is_it) {
        Some(tag) => tag,
        None => panic!("no {id} in {report:#}"),
    }
}

/// `(name, context, status)` of each test behind a tag.
fn tests<'a>(report: &'a Value, id: &str) -> Vec<(&'a str, &'a str, &'a str)> {
    let tests = tag(report, id)["tests"].as_array().unwrap();
    let text = |value: &'a Value| value.as_str().unwrap_or("");
    tests
        .iter()
        .map(|test| {
            (
                text(&test["name"]),
                text(&test["context"]),
                text(&test["status"]),
            )
        })
        .collect()
}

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

// [test:runners/fr-001#1]
mod options {
    use super::*;

    #[test]
    fn name_one_report() {
        let project = fixture("monorepo");
        let args = ["verify", "--json", "--runner", "vitest", "--results"];
        let args = [&args[..], &["../../reports/cart.json", "--root", "."]].concat();
        let report = project.run_in("packages/cart", &args).assert_code(1).json();
        assert_eq!(report["sources"].as_array().unwrap().len(), 1);
        assert_eq!(report["sources"][0]["runner"], "vitest");
        let started = report["sources"][0]["started"].as_str().unwrap();
        let started: jiff::Timestamp = started.parse().unwrap();
        let recorded: Value = serde_json::from_str(&project.read("reports/cart.json")).unwrap();
        assert_eq!(started.as_millisecond(), recorded["startTime"]);
        let results = report["results"].as_str().unwrap();
        assert!(results.ends_with("reports/cart.json"), "{results}");
        // the configured reports do not count
        assert_eq!(tag(&report, "test:shop/fr-001")["verified"], true);
        let orders = tag(&report, "test:shop/fr-002");
        let reason = orders["reason"].as_str().unwrap();
        assert!(reason.contains("not in the workspace"), "{reason}");
    }

    #[test]
    fn need_a_known_runner_and_a_report() {
        let project = fixture("monorepo");
        assert_refused(
            &project.run(&["verify", "--runner", "jest"]),
            &["`jest`", "`nextest`, `vitest`, `playwright`"],
        );
        for (runner, hint) in [("vitest", "--reporter"), ("playwright", "PLAYWRIGHT_JSON")] {
            assert_refused(
                &project.run(&["verify", "--runner", runner]),
                &["no default report", hint],
            );
            let args = ["verify", "--runner", runner, "--results", "missing.json"];
            assert_refused(&project.run(&args), &["missing.json", hint]);
        }
        // nextest stays the default and needs a Cargo project
        assert_refused(
            &project.run(&["verify", "--results", "reports/cart.json"]),
            &["Cargo project"],
        );
    }
}

// [test:runners/fr-002#1]
mod the_configuration {
    use super::*;

    #[test]
    fn has_a_list_that_a_profile_replaces() {
        let project = fixture("monorepo");
        let config = project.read("specknit.toml");
        let only_cart = "[[profiles.ci.verify.reports]]\nrunner = \"vitest\"\n\
                         results = \"reports/cart.json\"\nroot = \"packages/cart\"\n";
        project.write("specknit.toml", format!("{config}\n{only_cart}"));
        change(&project, "specknit.toml", before_the_runs());
        // paths start at the project, not at the working directory
        project.run_in("packages/e2e", &["verify"]).assert_code(0);
        let report = project.run(&["--profile", "ci", "verify", "--json"]);
        let report = report.assert_code(1).json();
        assert_eq!(report["sources"].as_array().unwrap().len(), 1);

        let report = project.run(&["check", "--json"]).json();
        let reports = report["config"]["verify"]["reports"].as_array().unwrap();
        assert_eq!(reports[2]["runner"], "playwright");
        assert_eq!(reports[2]["root"], "packages/e2e");
        let text = project.run(&["check"]);
        let shown = "verify.reports from vitest, vitest, playwright";
        assert!(text.stdout().contains(shown), "{text}");
    }

    #[test]
    fn is_checked() {
        let project = Sandbox::new();
        for (settings, place, cause) in [
            ("runner = \"jest\"", ":2:10: ", "unknown runner `jest`"),
            ("results = \"a.json\"", ":1:1: ", "`runner`"),
            (
                "runner = \"vitest\"\nresults = \"../a.json\"",
                ":3:11: ",
                "inside the project",
            ),
            ("runner = \"vitest\"\npath = \"a\"", ":3:1: ", "`path`"),
        ] {
            for table in ["verify", "profiles.ci.verify"] {
                project.write(
                    "specknit.toml",
                    format!("[[{table}.reports]]\n{settings}\n"),
                );
                for command in ["verify", "lint"] {
                    let place = format!("specknit.toml{place}");
                    assert_refused(&project.run(&[command]), &[&place, cause]);
                }
            }
        }
    }
}

// [test:runners/fr-003#1]
#[test]
fn vitest_outcomes_stay_distinct() {
    let project = fixture("outcomes");
    let report = verify(&project).assert_code(1).json();
    for (id, name, status) in [
        ("passed", "passed", "passed"),
        ("failed", "failed", "failed"),
        ("skipped", "skipped", "skipped"),
        ("todo", "todo", "skipped"),
        ("flaky", "flaky", "flaky"),
        ("retried", "failed every time", "failed"),
        ("expected", "expected to fail", "passed"),
        ("absent", "absent", "not-run"),
    ] {
        let id = format!("test:unit/{id}");
        assert_eq!(tests(&report, &id), [(name, "", status)], "{id}");
        let verified = ["passed", "flaky"].contains(&status);
        assert_eq!(tag(&report, &id)["verified"], verified, "{id}");
    }
}

// [test:runners/fr-004#1]
#[test]
fn playwright_outcomes_stay_distinct_for_each_project() {
    let project = fixture("outcomes");
    let report = verify(&project).assert_code(1).json();
    for (id, name, desktop, mobile) in [
        ("passed", "passed", "passed", "passed"),
        ("failed", "failed", "failed", "failed"),
        ("mobile", "fails on mobile", "passed", "failed"),
        ("skipped", "skipped", "skipped", "skipped"),
        ("partly", "skipped on mobile", "passed", "skipped"),
        ("flaky", "flaky", "flaky", "flaky"),
        ("expected", "expected to fail", "passed", "passed"),
        (
            "nested",
            "suite > in a suite without a title",
            "passed",
            "passed",
        ),
        ("stopped", "serial > second", "not-run", "not-run"),
    ] {
        let id = format!("test:e2e/{id}");
        let expected = [(name, "desktop", desktop), (name, "mobile", mobile)];
        assert_eq!(tests(&report, &id), expected, "{id}");
        let ok = |status| ["passed", "flaky"].contains(&status);
        let verified = ok(desktop) && ok(mobile);
        assert_eq!(tag(&report, &id)["verified"], verified, "{id}");
    }

    let args = ["verify", "--html-report", "report.html", "--github-actions"];
    let env = [("GITHUB_STEP_SUMMARY", "summary.txt")];
    let result = project.run_with_env(&args, &env);
    let title = "packages/e2e/tests/outcomes.spec.ts fails on mobile [mobile]";
    let text = result.assert_code(1).stdout();
    assert!(text.contains(&format!("{title}: failed\n")), "{result}");
    let html = project.read("report.html");
    assert!(html.contains("outcomes.spec.ts fails on mobile [mobile]"));
    assert!(
        project
            .read("summary.txt")
            .contains("spec.ts failed [mobile]")
    );
}

// [test:runners/fr-005#1]
#[test]
fn a_tag_belongs_to_its_test_or_suite() {
    let project = fixture("outcomes");
    let report = verify(&project).json();
    let nested = "suite > with \"quotes\" > and  'more' 🦀";
    assert_eq!(tests(&report, "test:unit/nested"), [(nested, "", "passed")]);
    let suite = [(nested, "", "passed"), ("suite > fails", "", "failed")];
    assert_eq!(tests(&report, "test:unit/suite"), suite);

    // a test of the suite that is missing in the report
    let file = "packages/unit/outcomes.test.ts";
    edit(
        &project,
        file,
        "it('fails'",
        "it('new', () => {})\n  it('fails'",
    );
    let report = verify(&project).json();
    let missing = ("suite > new", "", "not-run");
    assert!(tests(&report, "test:unit/suite").contains(&missing));
}

// [test:runners/fr-006#1]
#[test]
fn a_test_that_only_a_run_can_name_is_unresolved() {
    let project = fixture("outcomes");
    let reason = |id: &str| {
        let report = verify(&project).assert_code(1).json();
        assert_eq!(tests(&report, id), []);
        tag(&report, id)["reason"].as_str().unwrap().to_string()
    };
    let generated = reason("test:unit/generated");
    assert!(generated.contains("only a run can name"), "{generated}");

    let file = "packages/unit/outcomes.test.ts";
    for (test, cause) in [
        ("it.each([1])('row %i', () => {})", "tests that only a run"),
        ("it(`row ${attempts}`, () => {})", "tests that only a run"),
        (
            "for (const _ of [1]) { it('row', () => {}) }",
            "tests that only a run",
        ),
        ("it('fails', () => {})", "\"suite > fails\" is not unique"),
    ] {
        let original = project.read(file);
        edit(
            &project,
            file,
            "it('fails'",
            &format!("{test}\n  it('fails'"),
        );
        let found = reason("test:unit/suite");
        assert!(found.contains(cause), "{test}: {found}");
        project.write(file, original);
        change(&project, file, before_the_runs());
    }
}

// [test:runners/fr-007#1]
mod several_reports {
    use super::*;

    #[test]
    fn cover_a_monorepo() {
        let project = fixture("monorepo");
        let report = verify(&project).assert_code(0).json();
        assert_eq!(report["summary"]["verified"], 3);
        assert_eq!(report["sources"].as_array().unwrap().len(), 3);
        assert!(report.get("results").is_none(), "{report}");
        let checkout = "checkout > places an order";
        assert_eq!(
            tests(&report, "test:shop/fr-003"),
            [
                (checkout, "desktop", "passed"),
                (checkout, "mobile", "passed")
            ]
        );
    }

    #[test]
    fn do_not_mix_up_packages() {
        for (failing, id, other) in [
            ("reports/cart.json", "test:shop/fr-001", "test:shop/fr-002"),
            (
                "reports/orders.json",
                "test:shop/fr-002",
                "test:shop/fr-001",
            ),
        ] {
            let project = fixture("monorepo");
            let status = |status| format!("\"status\":\"{status}\",\"title\":\"adds the prices\"");
            edit(&project, failing, &status("passed"), &status("failed"));
            let report = verify(&project).assert_code(1).json();
            assert_eq!(tag(&report, id)["verified"], false);
            assert_eq!(tag(&report, other)["verified"], true);
        }
    }

    #[test]
    fn count_only_for_the_files_they_are_about() {
        // both runners work in the same directory
        let project = fixture("monorepo");
        let mut config = String::new();
        for (runner, name) in [
            ("vitest", "cart"),
            ("vitest", "orders"),
            ("playwright", "e2e"),
        ] {
            config += &format!(
                "[[verify.reports]]\nrunner = \"{runner}\"\nresults = \"reports/{name}.json\"\n"
            );
        }
        project.write("specknit.toml", config);
        change(&project, "specknit.toml", before_the_runs());
        verify(&project).assert_code(0);

        // a file that nobody ran is reported once
        edit(&project, "reports/orders.json", "total.test.ts", "else.ts");
        let report = verify(&project).assert_code(1).json();
        let missing = ["total > adds the prices", "total > is zero without items"];
        let missing = missing.map(|name| (name, "", "not-run"));
        assert_eq!(tests(&report, "test:shop/fr-002"), missing);
    }

    #[test]
    fn can_hold_the_same_test_twice() {
        let project = fixture("monorepo");
        let config = project
            .read("specknit.toml")
            .replace("\"packages/cart\"", "\".\"");
        let again = "[[verify.reports]]\nrunner = \"vitest\"\nresults = \"reports/again.json\"\n";
        project.write("specknit.toml", format!("{config}\n{again}"));
        change(&project, "specknit.toml", before_the_runs());
        let failed = project
            .read("reports/cart.json")
            .replacen("passed", "failed", 1);
        project.write("reports/again.json", failed);
        let report = verify(&project).assert_code(1).json();
        let statuses: Vec<_> = tests(&report, "test:shop/fr-001")
            .into_iter()
            .map(|(_, _, status)| status)
            .collect();
        assert_eq!(statuses, ["passed", "passed", "failed", "passed"]);
    }
}

// [test:runners/fr-008#1]
mod the_age {
    use super::*;

    #[test]
    fn of_every_report_is_checked() {
        let project = fixture("monorepo");
        let later = before_the_runs() + Duration::from_secs(60 * 24 * 60 * 60);
        // package.json is not traced
        for file in [CART, ORDERS, CHECKOUT, "packages/e2e/package.json"] {
            change(&project, file, later);
            assert_refused(&verify(&project), &["older than", file]);
            change(&project, file, before_the_runs());
        }
        verify(&project).assert_code(0);
    }

    #[test]
    #[cfg(unix)]
    fn of_a_manifest_has_to_be_available() {
        let project = fixture("monorepo");
        let path = project.path().join("package-lock.json");
        let _ = std::fs::remove_file(&path);
        // a link to itself cannot be looked at, not even by a privileged user
        std::os::unix::fs::symlink(&path, &path).unwrap();
        assert_refused(&verify(&project), &["age of", "package-lock.json"]);
    }

    #[test]
    fn has_to_be_known() {
        for (report, field) in [("cart", "\"startTime\""), ("e2e", "\"startTime\"")] {
            let project = fixture("monorepo");
            let file = format!("reports/{report}.json");
            let text = project.read(&file).replace(field, "\"start\"");
            project.write(&file, text);
            let cause = "does not say when the run started";
            assert_refused(&verify(&project), &[&file, cause, "Run `"]);
        }
    }
}

// [test:runners/fr-009#1]
#[test]
fn a_report_about_another_place_is_refused() {
    for report in ["cart", "e2e"] {
        let project = fixture("monorepo");
        let root = real(project.path()).display().to_string();
        let file = format!("reports/{report}.json");
        project.write(&file, project.read(&file).replace(&root, "/elsewhere"));
        let inside = format!("{root}/packages/{report}");
        assert_refused(&verify(&project), &[&file, "/elsewhere/packages", &inside]);
    }
}

// [test:runners/fr-010#1]
mod an_adapter {
    use super::*;

    #[test]
    fn for_nextest_keeps_the_contract() {
        let project = Sandbox::new();
        project.write(
            "Cargo.toml",
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        );
        project.write("src/lib.rs", "#[test]\nfn works() {}\nuse std::fs;\n");
        let start = "timestamp=\"2026-12-23T00:00:00Z\"";
        let report = |content| {
            format!(
                "<testsuites {start}><testsuite name=\"app\"><testcase name=\"works\">\
                 {content}</testcase></testsuite></testsuites>"
            )
        };
        Example {
            runner: &Nextest,
            project: &project,
            file: "src/lib.rs",
            line: 1,
            line_of_nothing: 3,
            reports: vec![
                (Status::Passed, report("")),
                (Status::Flaky, report("<flakyFailure/>")),
                (Status::Failed, report("<failure/>")),
                (Status::Skipped, report("<skipped/>")),
            ],
            empty: format!("<testsuites {start}/>"),
            without_start: "<testsuites/>".into(),
            with_bad_start: "<testsuites timestamp=\"today\"/>".into(),
        }
        .check();
    }

    #[test]
    fn for_vitest_keeps_the_contract() {
        let project = Sandbox::new();
        project.write("a.test.ts", "test('works', () => {})\nconst a = 1\n");
        let report = |status, failures| {
            format!(
                "{{\"startTime\": 1797986641118, \"testResults\": [{{\"name\": \"a.test.ts\", \
                 \"assertionResults\": [{{\"ancestorTitles\": [], \"title\": \"works\", \
                 \"status\": \"{status}\", \"failureMessages\": [{failures}]}}]}}]}}"
            )
        };
        Example {
            runner: &Vitest,
            project: &project,
            file: "a.test.ts",
            line: 1,
            line_of_nothing: 2,
            reports: vec![
                (Status::Passed, report("passed", "")),
                (Status::Flaky, report("passed", "\"no\"")),
                (Status::Failed, report("failed", "\"no\"")),
                (Status::Skipped, report("skipped", "")),
                (Status::NotRun, report("pending", "")),
            ],
            empty: "{\"startTime\": 1797986641118, \"testResults\": []}".into(),
            without_start: "{\"testResults\": []}".into(),
            with_bad_start: "{\"startTime\": -1, \"testResults\": []}".into(),
        }
        .check();
    }

    #[test]
    fn for_playwright_keeps_the_contract() {
        let project = Sandbox::new();
        project.write("a.spec.ts", "test('works', () => {})\nconst a = 1\n");
        let report = |suites: &str, stats: &str| {
            format!(
                "{{\"config\": {{\"rootDir\": \".\"}}, \"suites\": [{suites}], \"stats\": {{{stats}}}}}"
            )
        };
        let start = "\"startTime\": \"2026-12-23T00:00:00.000Z\"";
        let result = |status, expected| {
            let suite = format!(
                "{{\"title\": \"a.spec.ts\", \"specs\": [{{\"title\": \"works\", \
                 \"file\": \"a.spec.ts\", \"tests\": [{{\"projectName\": \"\", \
                 \"status\": \"{status}\", \"expectedStatus\": \"{expected}\"}}]}}]}}"
            );
            report(&suite, start)
        };
        Example {
            runner: &Playwright,
            project: &project,
            file: "a.spec.ts",
            line: 1,
            line_of_nothing: 2,
            reports: vec![
                (Status::Passed, result("expected", "passed")),
                (Status::Flaky, result("flaky", "passed")),
                (Status::Failed, result("unexpected", "passed")),
                (Status::Skipped, result("skipped", "skipped")),
                (Status::NotRun, result("skipped", "passed")),
            ],
            empty: report("", start),
            without_start: report("", ""),
            with_bad_start: report("", "\"startTime\": \"today\""),
        }
        .check();
    }

    /// A runner that exists only here. Its tests are Python functions, and its
    /// report has the start in the first line and a test in each other line.
    struct Demo;

    struct DemoTests;

    impl Runner for Demo {
        fn name(&self) -> &'static str {
            "demo"
        }

        fn hint(&self) -> &'static str {
            "Run `demo`"
        }

        fn separator(&self) -> &'static str {
            ":"
        }

        fn sources(&self, _project: &Path, root: &Path) -> Result<Box<dyn TestSources>> {
            if !root.is_dir() {
                return Err(Error::usage("no such workspace"));
            }
            Ok(Box::new(DemoTests))
        }

        fn read(&self, report: &str, root: &Path) -> std::result::Result<TestRun, String> {
            let (start, results) = report.split_once('\n').ok_or("no start")?;
            let started = start.parse().map_err(|error| format!("start: {error}"))?;
            let cases = results.lines().map(|line| {
                let fields: Vec<_> = line.split(' ').collect();
                let [file, name, context, status] = fields[..] else {
                    return Err(format!("bad line {line}"));
                };
                Ok(TestCase {
                    suite: Suite::File(real(&root.join(file))),
                    path: vec!["demo".into(), name.into()],
                    context: Some(context.into()),
                    status: match status {
                        "ok" => Status::Passed,
                        _ => Status::Failed,
                    },
                    passing_attempt: None,
                })
            });
            Ok(TestRun {
                id: None,
                started,
                cases: cases.collect::<std::result::Result<_, _>>()?,
            })
        }
    }

    impl TestSources for DemoTests {
        fn select(
            &self,
            file: &Path,
            line: usize,
        ) -> std::result::Result<Vec<Selection>, Unresolved> {
            if file.extension().is_none_or(|extension| extension != "py") {
                return Err(Unresolved::Elsewhere("not Python".into()));
            }
            let text = std::fs::read_to_string(file).unwrap();
            let mut lines = text.lines().skip(line - 1);
            let name = lines.find_map(|line| line.strip_prefix("def ")?.strip_suffix("(): pass"));
            let name = name.ok_or(Unresolved::Here("no function".into()))?;
            let path = vec!["demo".to_string(), name.to_string()];
            let names = Names::Only(path.clone());
            Ok(vec![Selection {
                suite: Suite::File(real(file)),
                names: names.clone(),
                tests: vec![ExpectedTest {
                    path,
                    names,
                    cases: 1,
                }],
            }])
        }

        fn inputs(&self) -> &[PathBuf] {
            &[]
        }
    }

    const START: &str = "2999-01-01T00:00:00Z\n";

    #[test]
    fn can_be_checked_before_it_is_registered() {
        let project = Sandbox::new();
        project.write("a.py", "def works(): pass\n# nothing\n");
        Example {
            runner: &Demo,
            project: &project,
            file: "a.py",
            line: 1,
            line_of_nothing: 2,
            reports: vec![
                (Status::Passed, format!("{START}a.py works x ok")),
                (Status::Failed, format!("{START}a.py works x no")),
            ],
            empty: START.into(),
            without_start: String::new(),
            with_bad_start: "today\n".into(),
        }
        .check();
    }

    #[test]
    fn needs_only_an_entry_in_the_registry() {
        let registry: &Registry = &[&Demo];
        let project = Sandbox::new();
        project.write(
            "specs/001-app/spec.md",
            "`req:app/fr-001#1`\n\nNeeds: test\n",
        );
        // written out whole, the tag would be an item of this repository
        let tag = format!("# [{}:app/fr-001#1]\n", "test");
        project.write("a.py", tag + "def works(): pass\n");
        project.write(
            "specknit.toml",
            "[[verify.reports]]\nrunner = \"demo\"\nresults = \"demo.txt\"\n",
        );
        let verify = |options: &[&str]| {
            let args = ["specknit", "verify", "--html-report", "report.html"];
            let args = args.iter().chain(options).map(OsString::from);
            specknit::cli::run_with(args, project.path(), registry)
        };
        for (status, outcome) in [("ok", Outcome::Clean), ("no", Outcome::Defects)] {
            project.write("demo.txt", format!("{START}a.py works fast {status}\n"));
            for options in [
                &[][..],
                &["--runner", "demo", "--results", "demo.txt"],
                &["--results", "demo.txt"],
            ] {
                assert_eq!(verify(options).unwrap(), outcome);
                let html = project.read("report.html");
                assert!(html.contains("a.py demo:works [fast]"), "{html}");
                assert!(html.contains("Test results of demo"), "{html}");
            }
        }
        // for the binary, the runner does not exist
        assert_refused(&project.run(&["verify"]), &["unknown runner `demo`"]);
    }
}
