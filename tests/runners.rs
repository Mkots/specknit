//! `specknit verify` with several runners, on reports of real runs. See
//! `tests/fixtures/runners/README.md`.

mod common;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::adapter::Example;
use common::nextest::{RUNS, cargo_workspace, entry, run_of};
use common::report::Report;
use common::workspace::workspace;
use common::{CliResult, Sandbox, field};
use serde_json::Value;
use specknit::error::{Error, Outcome, Result};
use specknit::runners::{
    ExpectedTest, Names, Nextest, Registry, Runner, Selection, Specknit, Status, Suite, TestCase,
    TestRun, TestSources, Unresolved, real,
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
    let project = Sandbox::copy_of(Path::new("tests/fixtures/runners").join(name));
    let mut directories = vec![project.path().to_path_buf()];
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                directories.push(path);
                continue;
            }
            let file = path.strip_prefix(project.path()).unwrap();
            change(&project, file.to_str().unwrap(), before_the_runs());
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

/// Change the first test of a report to a failed one.
fn fail_first_test(project: &Sandbox, file: &str) {
    let mut report: Value = serde_json::from_str(&project.read(file)).unwrap();
    report["status"] = "failed".into();
    report["tests"][0]["status"] = "failed".into();
    report["tests"][0]["attempts"][0]["status"] = "failed".into();
    project.write(file, report.to_string());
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

// [test:runners/fr-001#2]
mod options {
    use super::*;

    /// Two sources of the reporters and what is demanded of the first.
    fn demanding(demands: &str) -> Sandbox {
        let project = workspace();
        let entry = |name: &str| format!("source = \"{name}\"\nroot = \"packages/{name}\"\n");
        let config = ["lone", "shop"].map(|name| {
            let demands = if name == "lone" { demands } else { "" };
            format!(
                "[[verify.reports]]\nrunner = \"specknit\"\n{}{demands}\n",
                entry(name)
            )
        });
        project.write("specknit.toml", config.concat());
        lone(&project).write(&project);
        project
    }

    /// Only one of two projects ran.
    fn lone(project: &Sandbox) -> Report {
        Report::new("vitest", "lone", "packages/lone").test_in(
            project,
            "lone.test.ts",
            "lone",
            "desktop",
            "passed",
        )
    }

    const RESULTS: &str = ".specknit/results/lone.json";

    #[test]
    fn keep_what_the_settings_demand() {
        let matrix = "projects = [\"desktop\", \"phone\"]\n\n[[verify.matrix]]\n\
                      features = [\"lone\"]\nprojects = [\"desktop\", \"phone\"]\n";
        for (demands, reason) in [
            ("projects = [\"desktop\", \"phone\"]\n", "`phone`"),
            ("shards = 2\n", "`shards` is 2"),
            (matrix, "`phone`"),
        ] {
            let project = demanding(demands);
            assert_refused(&project.run(&["verify"]), &[reason]);
            for options in [
                &["--source", "lone"][..],
                &["--results", RESULTS],
                &["--root", "packages/lone"],
                &["--runner", "specknit", "--results", RESULTS],
            ] {
                assert_refused(&project.run(&[&["verify"], options].concat()), &[reason]);
            }
            // from another directory
            let moved = ["verify", "--root", ".", "--results", "copy.json"];
            project.write("packages/lone/copy.json", lone(&project).text());
            assert_refused(&project.run_in("packages/lone", &moved), &[reason]);
        }
    }

    #[test]
    fn keep_the_projects_of_each_test() {
        let both = "projects = [\"desktop\", \"phone\"]\n";
        let all = format!("{both}coverage = \"all-applicable-projects\"\n");
        let listed = format!(
            "{both}\n[[verify.matrix]]\nfeatures = [\"lone\"]\nprojects = [\"desktop\", \"phone\"]\n"
        );
        for demands in [all, listed] {
            let project = demanding(&demands);
            // another test ran on the phone, so the project is not missing as a whole
            let other = "import { test } from 'vitest';\ntest('other', () => {});\n";
            project.write("packages/lone/other.test.ts", other);
            lone(&project)
                .test_in(&project, "other.test.ts", "other", "phone", "passed")
                .write(&project);
            for options in [
                &["--source", "lone"][..],
                &["--results", RESULTS],
                &["--root", "packages/lone"],
            ] {
                let args = [&["verify", "--json"], options].concat();
                let report = project.run(&args).assert_code(1).json();
                let missing = tests(&report, "test:lone/fr-001");
                assert!(
                    missing.contains(&("lone", "phone", "not-run")),
                    "{missing:?}"
                );
            }
        }
    }

    #[test]
    fn keep_the_source() {
        let project = demanding("");
        // the report of another source, at the place that the option names
        let other = Report::new("vitest", "other", "packages/lone");
        let other = other.test(&project, "lone.test.ts", "lone", "passed");
        project.write("other.json", other.text());
        let args = ["verify", "--source", "lone", "--results", "other.json"];
        assert_refused(&project.run(&args), &["no report of the source `lone`"]);
    }

    #[test]
    fn need_exactly_one_configured_report() {
        let project = demanding("");
        for options in [
            &["--runner", "specknit"][..],
            &["--results", "elsewhere.json"],
            // both write there
            &["--results", ".specknit/results"],
        ] {
            let result = project.run(&[&["verify"], options].concat());
            assert_refused(
                &result,
                &["several", "`lone`", "`packages/shop`", "--source"],
            );
        }
        for options in [
            &["--runner", "nextest"][..],
            &["--source", "cart"],
            &["--root", "packages/cart"],
            &["--root", "."],
            &["--source", "lone", "--root", "packages/shop"],
        ] {
            let result = project.run(&[&["verify"], options].concat());
            assert_refused(&result, &["no report", "`lone`", "`shop`", "settings"]);
        }
    }

    #[test]
    fn know_the_default_place_of_nextest() {
        let project = demanding("");
        cargo_workspace(&project, "app", "app");
        let configured = "\n[[verify.reports]]\nrunner = \"nextest\"\nroot = \"app\"\n";
        let config = project.read("specknit.toml") + configured;
        project.write("specknit.toml", config);
        let place = "app/target/nextest/default/junit.xml";
        run_of(&project, place, "app", None, &["a", "b"]);
        let args = ["verify", "--json", "--results", place];
        let report = project.run(&args).json();
        assert_eq!(field(&report["sources"], "runner"), ["nextest"], "{report}");
    }

    #[test]
    fn describe_a_report_without_settings() {
        let project = demanding("");
        project.write("specknit.toml", "");
        lone(&project).write(&project);
        let args = ["verify", "--json", "--runner", "specknit", "--source"];
        let report = project.run(&[&args[..], &["lone"]].concat()).json();
        assert_eq!(report["sources"].as_array().unwrap().len(), 1);
        let unknown = project.run(&[&args[..], &["other"]].concat());
        assert_refused(&unknown, &["no report of the source `other`"]);
        let nextest = project.run(&["verify", "--source", "lone"]);
        assert_refused(&nextest, &["`nextest`", "--source"]);
    }

    #[test]
    fn name_one_report() {
        let project = fixture("monorepo");
        let args = ["verify", "--json", "--runner", "specknit", "--results"];
        let args = [&args[..], &["../../reports/cart.json", "--root", "."]].concat();
        let report = project.run_in("packages/cart", &args).assert_code(1).json();
        assert_eq!(report["sources"].as_array().unwrap().len(), 1);
        assert_eq!(report["sources"][0]["runner"], "vitest");
        let started = report["sources"][0]["started"].as_str().unwrap();
        let started: jiff::Timestamp = started.parse().unwrap();
        let recorded: Value = serde_json::from_str(&project.read("reports/cart.json")).unwrap();
        let recorded = recorded["startedAt"].as_str().unwrap();
        assert_eq!(started, recorded.parse().unwrap());
        let results = report["results"].as_str().unwrap();
        assert!(results.ends_with("reports/cart.json"), "{results}");
        // the configured reports do not count
        assert_eq!(tag(&report, "test:shop/fr-001")["verified"], true);
        let orders = tag(&report, "test:shop/fr-002");
        let reason = orders["reason"].as_str().unwrap();
        assert!(reason.contains("not in the workspace"), "{reason}");
        // in the order of the paths that are shown
        let files = field(&report["tags"], "file");
        assert!(files.is_sorted(), "{files:?}");
    }

    #[test]
    fn need_a_known_runner_and_a_report() {
        let project = fixture("monorepo");
        assert_refused(
            &project.run(&["verify", "--runner", "jest"]),
            &["`jest`", "`nextest`, `specknit`"],
        );
        project.write("specknit.toml", "");
        let named = ["verify", "--runner", "specknit"];
        assert_refused(&project.run(&named), &[".specknit/results", "reporter"]);
        let missing = [&named[..], &["--results", "missing.json"]].concat();
        assert_refused(&project.run(&missing), &["missing.json", "reporter"]);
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
        let only_cart = "[[profiles.ci.verify.reports]]\nrunner = \"specknit\"\n\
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
        assert_eq!(reports[2]["runner"], "specknit");
        assert_eq!(reports[2]["root"], "packages/e2e");
        let text = project.run(&["check"]);
        let shown = "verify.reports from specknit, specknit, specknit";
        assert!(text.stdout().contains(shown), "{text}");
    }

    #[test]
    fn is_checked() {
        let project = Sandbox::new();
        for (settings, place, cause) in [
            ("runner = \"jest\"", ":2:10: ", "unknown runner `jest`"),
            ("results = \"a.json\"", ":1:1: ", "`runner`"),
            (
                "runner = \"specknit\"\nresults = \"../a.json\"",
                ":3:11: ",
                "inside the project",
            ),
            ("runner = \"specknit\"\npath = \"a\"", ":3:1: ", "`path`"),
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

// [test:runners/fr-005#2]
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

#[test]
fn a_tag_in_front_of_a_loop_stands_for_the_test_in_it() {
    let project = fixture("outcomes");
    let found = verify(&project).json();
    let cases = [("in a loop a", "", "passed"), ("in a loop b", "", "passed")];
    assert_eq!(tests(&found, "test:unit/loop"), cases);
    let computed = [("computed title", "", "passed")];
    assert_eq!(tests(&found, "test:unit/computed"), computed);
}

// [test:runners/fr-006#2]
#[test]
fn a_test_with_unknown_callers_is_unresolved() {
    let project = fixture("outcomes");
    let reason = |id: &str| {
        let report = verify(&project).assert_code(1).json();
        assert_eq!(tests(&report, id), []);
        tag(&report, id)["reason"].as_str().unwrap().to_string()
    };
    let function = reason("test:unit/function");
    assert!(
        function.contains("only a run knows who calls"),
        "{function}"
    );

    let file = "packages/unit/outcomes.test.ts";
    let shared = "function shared() { it('row', () => {}) }\n  it('fails'";
    edit(&project, file, "it('fails'", shared);
    let suite = reason("test:unit/suite");
    assert!(suite.contains("a function declares tests"), "{suite}");

    let file = "packages/unit/cases.test.ts";
    let two = "test('b', () => {})\n  test(`in a loop";
    edit(&project, file, "test(`in a loop", two);
    let two = reason("test:unit/loop");
    assert!(two.contains("declares several tests"), "{two}");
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
            fail_first_test(&project, failing);
            let report = verify(&project).assert_code(1).json();
            assert_eq!(tag(&report, id)["verified"], false);
            assert_eq!(tag(&report, other)["verified"], true);
        }
    }

    #[test]
    fn count_only_for_the_files_they_are_about() {
        // each report is offered every file of the project
        let project = fixture("monorepo");
        let mut config = String::new();
        for name in ["cart", "orders", "e2e"] {
            config += &format!(
                "[[verify.reports]]\nrunner = \"specknit\"\nresults = \"reports/{name}.json\"\n"
            );
        }
        project.write("specknit.toml", config);
        change(&project, "specknit.toml", before_the_runs());
        verify(&project).assert_code(0);

        // a file that nobody ran is reported once
        let orders = project.read("reports/orders.json");
        let renamed = orders.replace("test/total.test.ts", "package.json");
        project.write("reports/orders.json", renamed);
        let report = verify(&project).assert_code(1).json();
        let missing = ["total > adds the prices", "total > is zero without items"];
        let missing = missing.map(|name| (name, "", "not-run"));
        assert_eq!(tests(&report, "test:shop/fr-002"), missing);
    }

    #[test]
    fn can_hold_the_same_test_twice() {
        let project = fixture("monorepo");
        let config = project.read("specknit.toml");
        let again = "[[verify.reports]]\nrunner = \"specknit\"\nresults = \"reports/again.json\"\n";
        project.write("specknit.toml", format!("{config}\n{again}"));
        change(&project, "specknit.toml", before_the_runs());
        let same = project.read("reports/cart.json");
        project.write("reports/again.json", same.replace("\"cart\"", "\"again\""));
        fail_first_test(&project, "reports/again.json");
        let report = verify(&project).assert_code(1).json();
        let statuses: Vec<_> = tests(&report, "test:shop/fr-001")
            .into_iter()
            .map(|(_, _, status)| status)
            .collect();
        assert_eq!(statuses, ["passed", "passed", "failed", "passed"]);
    }
}

// [test:runners/fr-008#2]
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
        for (report, field) in [("cart", "\"startedAt\""), ("e2e", "\"startedAt\"")] {
            let project = fixture("monorepo");
            let file = format!("reports/{report}.json");
            let text = project.read(&file).replace(field, "\"start\"");
            project.write(&file, text);
            assert_refused(&verify(&project), &[&file, "startedAt", "Add the reporter"]);
        }
    }
}

// [test:runners/fr-011#1]
mod reports_about_one_cargo_workspace {
    use super::*;

    /// Two reports about the package `app`, each with one of its two tests.
    fn halves(ids: [Option<&str>; 2]) -> Sandbox {
        let project = Sandbox::initialized();
        cargo_workspace(&project, ".", "app");
        run_of(&project, "out/1.xml", "app", ids[0], &["a"]);
        run_of(&project, "out/2.xml", "app", ids[1], &["b"]);
        let config = ["out/1.xml", "out/2.xml"].map(|file| entry(file, "."));
        project.write("specknit.toml", config.concat());
        project
    }

    #[test]
    fn are_of_one_run() {
        let [one, two] = RUNS.map(Some);
        for (ids, parts) in [
            ([one, two], RUNS),
            ([one, None], [RUNS[0], "without an ID"]),
            ([None, two], [RUNS[1], "without an ID"]),
            ([None, None], ["without an ID", "nextest"]),
        ] {
            let project = halves(ids);
            let refused = project.run(&["verify"]);
            assert_refused(&refused, &["out/1.xml", "out/2.xml", parts[0], parts[1]]);
            let report = project.run(&["gate", "--json"]).assert_code(2).json();
            assert_eq!(report["verdict"], "error");
            let codes = field(&report["findings"], "code");
            assert!(codes.contains(&"reports.mixed_runs"), "{codes:?}");
            // one of them proves nothing more than before
            let half = project.run(&["verify", "--results", "out/1.xml"]);
            half.assert_code(1);
        }
        halves([one, one]).run(&["verify"]).assert_code(0);
    }

    #[test]
    fn are_recognized_from_each_package() {
        let project = Sandbox::initialized();
        cargo_workspace(&project, ".", "app");
        let manifest = project.read("Cargo.toml") + "members = [\"part\"]\n";
        project.write("Cargo.toml", manifest);
        let part = "[package]\nname = \"part\"\nedition = \"2024\"\n";
        project.write("part/Cargo.toml", part);
        project.write("part/src/lib.rs", "");
        run_of(&project, "out/1.xml", "app", Some(RUNS[0]), &["a", "b"]);
        run_of(&project, "out/2.xml", "app", Some(RUNS[1]), &["a", "b"]);
        let config = entry("out/1.xml", ".") + &entry("out/2.xml", "part");
        project.write("specknit.toml", config);
        assert_refused(&project.run(&["verify"]), &RUNS);
    }

    #[test]
    fn have_nothing_to_do_with_other_reports() {
        let project = workspace();
        let mut config = project.read("specknit.toml") + "\n";
        for (name, id) in ["app", "tool"].into_iter().zip(RUNS) {
            let (dir, file) = (format!("crates/{name}"), format!("out/{name}.xml"));
            cargo_workspace(&project, &dir, name);
            run_of(&project, &file, name, Some(id), &["a", "b"]);
            config += &entry(&file, &dir);
        }
        project.write("specknit.toml", config);
        let report = project.run(&["verify", "--json"]).assert_code(0).json();
        assert_eq!(report["sources"].as_array().unwrap().len(), 6);
        project.run(&["gate"]).assert_code(0);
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
    fn for_the_reporters_keeps_the_contract() {
        let project = Sandbox::new();
        project.write("a.test.ts", "test('works', () => {})\nconst a = 1\n");
        let empty = || Report::new("vitest", "unit", ".");
        let report = |status| empty().test(&project, "a.test.ts", "works", status).text();
        let mut without_start = empty();
        let fields = without_start.value.as_object_mut().unwrap();
        fields.remove("startedAt");
        Example {
            runner: &Specknit,
            project: &project,
            file: "a.test.ts",
            line: 1,
            line_of_nothing: 2,
            reports: vec![
                (Status::Passed, report("passed")),
                (Status::Flaky, report("flaky")),
                (Status::Failed, report("failed")),
                (Status::ExpectedFailure, report("expected-failure")),
                (Status::Skipped, report("skipped")),
                (Status::NotRun, report("not-run")),
            ],
            empty: empty().text(),
            without_start: without_start.text(),
            with_bad_start: empty().with("startedAt", "today").text(),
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

        fn sources(
            &self,
            _files: &std::rc::Rc<specknit::runners::Sources>,
            _project: &Path,
            root: &Path,
        ) -> Result<Box<dyn TestSources>> {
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
                    place: None,
                    suites: Vec::new(),
                    status: match status {
                        "ok" => Status::Passed,
                        _ => Status::Failed,
                    },
                    passing_attempt: None,
                    tells_attempts: false,
                })
            });
            let cases = cases.collect::<std::result::Result<_, _>>()?;
            Ok(TestRun::new(None, started, cases))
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
                open: false,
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
