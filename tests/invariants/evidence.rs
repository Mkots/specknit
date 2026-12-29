//! Results and reviews count only for what they are about.

use std::fs::File;
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};

use crate::common::Sandbox;
use crate::common::example::{commit, edit, git};
use crate::common::nextest::{RUNS, cargo_workspace, entry, run_of};
use crate::common::report::Report;
use crate::common::review::approve;
use crate::common::workspace::{
    HELPER, PACKAGES, affected, code_file, gate, result, spec, test_file, workspace,
};
use crate::support::codes;

const CONFIG: &str = "specknit.toml";
const REPORT: &str = ".specknit/results/cart.json";

fn change_report(project: &Sandbox, changes: &[(&str, Value)]) {
    let mut report: Value = serde_json::from_str(&project.read(REPORT)).unwrap();
    for (pointer, value) in changes {
        *report.pointer_mut(pointer).expect("the field exists") = value.clone();
    }
    project.write(REPORT, report.to_string());
}

/// The state of the tests of a requirement.
#[track_caller]
fn state_of_tests<'a>(report: &'a Value, id: &str) -> &'a Value {
    let requirements = report["requirements"].as_array().unwrap();
    let found = requirements.iter().find(|found| found["id"] == id);
    &found.expect("it is evaluated")["checks"]["tests"]["state"]
}

#[test]
fn a_run_that_proves_less_than_it_seems_does_not_count() {
    let attacks: [(&str, &[(&str, Value)]); 9] = [
        (
            "before the last change",
            &[("/startedAt", json!("2020-01-01T00:00:00Z"))],
        ),
        ("a part of the tests", &[("/scope", json!("partial"))]),
        ("interrupted", &[("/complete", json!(false))]),
        ("one of two shards", &[("/shard/total", json!(2))]),
        ("of another run", &[("/runId", json!("another"))]),
        ("without the test", &[("/tests", json!([]))]),
        (
            "expected to fail",
            &[
                ("/tests/0/status", json!("failed")),
                ("/tests/0/expectedStatus", json!("failed")),
                ("/tests/0/attempts/0/status", json!("failed")),
            ],
        ),
        (
            "skipped",
            &[
                ("/tests/0/status", json!("skipped")),
                ("/tests/0/expectedStatus", json!("skipped")),
                ("/tests/0/attempts", json!([])),
            ],
        ),
        ("of another test", &[("/tests/0/line", json!(1))]),
    ];
    let project = workspace();
    for (name, changes) in attacks {
        change_report(&project, changes);
        let report = gate(&project, &[]);
        assert_ne!(report["verdict"], "pass", "{name}");
        assert_ne!(project.run(&["verify"]).code(), 0, "{name}");
        result(&project, "cart", "passed");
        assert_eq!(gate(&project, &[])["verdict"], "pass", "after {name}");
    }
}

/// Issue 163: options that name the report are no way around the settings.
#[test]
fn an_option_drops_nothing_that_the_settings_demand() {
    let project = workspace();
    let config = project.read(CONFIG);
    for demand in ["shards = 2", "projects = [\"desktop\"]"] {
        let source = "source = \"cart\"";
        project.write(
            CONFIG,
            config.replace(source, &format!("{source}\n{demand}")),
        );
        for options in [
            &[][..],
            &["--runner", "specknit"],
            &["--source", "cart"],
            &["--results", REPORT],
            &["--root", "packages/cart"],
            &["--runner", "specknit", "--results", REPORT],
        ] {
            let result = project.run(&[&["verify"], options].concat());
            assert_eq!(result.code(), 2, "{demand}, {options:?}\n{result}");
        }
    }
}

/// Issue 167: two partial runs together are no complete one.
#[test]
fn parts_of_different_runs_do_not_add_up() {
    let project = Sandbox::initialized();
    cargo_workspace(&project, ".", "app");
    let files = ["out/1.xml", "out/2.xml"];
    project.write(CONFIG, files.map(|file| entry(file, ".")).concat());
    for ((file, id), test) in files.into_iter().zip(RUNS).zip(["a", "b"]) {
        run_of(&project, file, "app", Some(id), &[test]);
    }
    project.run(&["verify"]).assert_code(2);
    assert_eq!(gate(&project, &[])["verdict"], "error");
    run_of(&project, files[1], "app", Some(RUNS[0]), &["b"]);
    project.run(&["verify"]).assert_code(0);
    assert_eq!(gate(&project, &[])["verdict"], "pass");
}

/// Issue 165: test data need not be traced, and no command may overlook it.
#[test]
fn a_test_does_not_outlive_its_data() {
    let project = workspace();
    let test = test_file("cart");
    let import = "import data from './data.json';\nimport { work }";
    edit(&project, &test, "import { work }", import);
    edit(&project, &test, "expectOk(work())", "expectOk(data.a)");
    project.write("packages/cart/data.json", "{\"a\": 1}\n");
    let report = Report::new("vitest", "cart", "packages/cart").tested(&project);
    let report = report.test(&project, "cart.test.ts", "cart", "passed");
    report.write(&project);
    project.run(&["verify"]).assert_code(0);
    for content in ["{\"a\": 2}\n", "{}\n"] {
        project.write("packages/cart/data.json", content);
        project.run(&["verify"]).assert_code(1);
        let state = gate(&project, &[]);
        assert_eq!(state_of_tests(&state, "req:cart/fr-001#1"), "fail");
    }
    // Without the file, there is no verdict on the whole run.
    std::fs::remove_file(project.path().join("packages/cart/data.json")).unwrap();
    project.run(&["verify"]).assert_code(2);
    assert_ne!(gate(&project, &[])["verdict"], "pass");
}

/// Issue 98: caches, archives and copies keep the times of files.
#[test]
fn a_change_with_an_old_time_makes_the_result_outdated() {
    let project = workspace();
    let config = "[verify]\nrequire_fingerprint = true\n\n".to_string();
    project.write(CONFIG, config + &project.read(CONFIG));
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    for package in PACKAGES {
        let file = format!("{package}.test.ts");
        Report::new("vitest", package, &format!("packages/{package}"))
            .test(&project, &file, package, "passed")
            .tested(&project)
            .write(&project);
    }
    assert_eq!(gate(&project, &[])["verdict"], "pass");
    // Each run started after these times, whatever happens to the files.
    let long_ago = SystemTime::now() - Duration::from_secs(24 * 3600);
    for file in [
        &code_file("cart"),
        &test_file("cart"),
        HELPER,
        "packages/testing/src/index.ts",
    ] {
        let tested = project.read(file);
        for (content, is_tested) in [(tested.clone() + "// changed\n", false), (tested, true)] {
            project.write(file, content);
            let changed = File::options().append(true).open(project.path().join(file));
            changed.unwrap().set_modified(long_ago).unwrap();
            let full = gate(&project, &[]);
            let state = state_of_tests(&full, "req:cart/fr-001#1");
            assert_eq!(state, if is_tested { "pass" } else { "fail" }, "{file}");
            let is_outdated = codes(&full).contains(&"tests.outdated");
            assert_eq!(is_outdated, !is_tested, "{file}");
            assert_eq!(affected(&project)["verdict"], full["verdict"], "{file}");
        }
    }

    // Without a fingerprint nobody can tell, and that is no pass.
    result(&project, "cart", "passed");
    assert_eq!(gate(&project, &[])["verdict"], "error");
}

/// Issue 101: the tests passed, but nobody wrote them for this text.
#[test]
fn a_new_text_at_the_same_revision_is_not_verified_by_old_tests() {
    let project = workspace();
    let rule = "\n[policy]\nrequire_revision_on_change = true\n";
    project.write(CONFIG, project.read(CONFIG) + rule);
    // Otherwise the decisions and reviews notice the change as well.
    edit(&project, CONFIG, "require_current_review = true", "");
    for name in ["scenarios.md", "edges.md", "reviews.json"] {
        let file = format!("specs/001-cart/{name}");
        std::fs::remove_file(project.path().join(file)).unwrap();
    }
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    for (from, to) in [
        ("It MUST work.", "It MUST work within a second."),
        ("FR-001: Work", "FR-001: Fail"),
    ] {
        edit(&project, &spec("cart"), from, to);
        for change in ["uncommitted", "committed"] {
            if change == "committed" {
                commit(&project);
            }
            for option in ["--base", "--revision-base"] {
                let report = gate(&project, &[option, "main"]);
                assert_eq!(report["verdict"], "fail", "{to}, {change}, {option}");
                assert_eq!(codes(&report), ["revision.unchanged"], "{to}");
            }
        }
        git(&project, &["reset", "--quiet", "--hard", "main"]);
        result(&project, "cart", "passed");
        assert_eq!(affected(&project)["verdict"], "pass");
    }
}

/// Issue 99: each shard on its own is newer than the sources.
#[test]
fn shards_of_different_commits_are_no_result() {
    let project = workspace();
    let report = project.read(REPORT);
    let shard = |index: usize, commit: Option<&str>| {
        let mut shard: Value = serde_json::from_str(&report).unwrap();
        shard["shard"] = json!({ "index": index, "total": 2 });
        if index == 2 {
            shard["tests"] = json!([]);
        }
        if let Some(commit) = commit {
            shard["commit"] = commit.repeat(40).into();
        }
        project.write(
            format!(".specknit/results/cart-{index}.json"),
            shard.to_string(),
        );
    };
    std::fs::remove_file(project.path().join(REPORT)).unwrap();
    for (first, second, is_one_state) in [
        (Some("a"), Some("a"), true),
        (None, None, true),
        (Some("a"), Some("b"), false),
        (Some("a"), None, false),
        (None, Some("b"), false),
    ] {
        shard(1, first);
        shard(2, second);
        let expected = if is_one_state { "pass" } else { "error" };
        let verdict = &gate(&project, &[])["verdict"];
        assert_eq!(verdict, expected, "{first:?} and {second:?}");
        let code = if is_one_state { 0 } else { 2 };
        project.run(&["verify"]).assert_code(code);
    }
}

/// The commit in a report lets it count in a checkout, whose files are all
/// new, but not for a change on top.
#[test]
fn a_result_of_a_commit_does_not_count_for_a_change_on_top() {
    let project = workspace();
    let head = git(&project, &["rev-parse", "HEAD"]);
    let head = head.stdout().trim();
    let old = json!("2020-01-01T00:00:00Z");
    let file = "cart.test.ts";
    Report::new("vitest", "cart", "packages/cart")
        .test(&project, file, "cart", "passed")
        .with("commit", head)
        .with("startedAt", old)
        .write(&project);
    assert_eq!(gate(&project, &[])["verdict"], "pass");
    edit(&project, &code_file("cart"), "=> 1", "=> 2");
    for change in ["uncommitted", "committed"] {
        if change == "committed" {
            commit(&project);
        }
        for report in [gate(&project, &[]), affected(&project)] {
            assert!(codes(&report).contains(&"tests.outdated"), "{change}");
            let state = state_of_tests(&report, "req:cart/fr-001#1");
            assert_eq!(state, "fail", "{change}");
        }
    }
}

#[test]
fn a_weaker_assertion_in_a_shared_helper_makes_every_review_stale() {
    let project = workspace();
    edit(&project, HELPER, "toBe(1)", "toBeTruthy()");
    // The tests ran again and passed, which says nothing about the assertion.
    for package in ["cart", "shop"] {
        result(&project, package, "passed");
    }
    for report in [gate(&project, &[]), affected(&project)] {
        assert_eq!(report["verdict"], "fail");
        assert_eq!(codes(&report), ["review.stale", "review.stale"]);
        for finding in report["findings"].as_array().unwrap() {
            assert!(finding.to_string().contains(HELPER), "{finding:#}");
        }
    }
}

#[test]
fn a_project_of_playwright_that_did_not_run_is_missed() {
    let project = workspace();
    edit(
        &project,
        "specs/001-cart/scenarios.md",
        "| | no |",
        "| desktop, phone | no |",
    );
    let run = |projects: &[&str]| {
        let mut report = Report::new("playwright", "cart", "packages/cart");
        for name in projects {
            report = report.test_in(&project, "cart.test.ts", "cart", name, "passed");
        }
        report.write(&project);
    };
    run(&["desktop", "phone"]);
    approve(&project, "cart", "cart works");
    assert_eq!(gate(&project, &[])["verdict"], "pass");
    for projects in [&["desktop"][..], &["phone"], &["desktop", "tablet"]] {
        run(projects);
        for report in [gate(&project, &[]), affected(&project)] {
            assert_eq!(report["verdict"], "fail", "{projects:?}");
            assert_eq!(codes(&report), ["scenarios.open"], "{projects:?}");
        }
    }
}

/// Without the document, nothing would say that the reviews mean nothing now.
#[test]
fn reviews_do_not_vanish_with_their_scenarios() {
    let project = workspace();
    edit(&project, CONFIG, "require_current_review = true", "");
    for name in ["scenarios.md", "edges.md"] {
        std::fs::remove_file(project.path().join(format!("specs/001-cart/{name}"))).unwrap();
    }
    let report = gate(&project, &[]);
    assert_eq!(codes(&report), ["review.obsolete"], "{report:#}");
    assert_eq!(report["verdict"], "fail");
}

/// Issue 168: the assertions are somewhere else now, and nobody looks there.
#[test]
fn a_package_that_leads_out_of_the_project_makes_every_review_stale() {
    let project = workspace();
    let outside = Sandbox::new();
    outside.write("secret.ts", "export * from './behind';\n");
    let name = outside.path().file_name().unwrap().to_str().unwrap();
    for field in ["main", "exports"] {
        let manifest =
            json!({ "name": "@x/testing", field: format!("./../../../{name}/secret.ts") });
        project.write("packages/testing/package.json", manifest.to_string());
        for package in PACKAGES {
            result(&project, package, "passed");
        }
        let report = gate(&project, &[]);
        assert_ne!(report["verdict"], "pass", "{field}");
        assert_eq!(codes(&report), ["review.stale"; 2], "{field}");
        let findings = report["findings"].to_string();
        assert!(!findings.contains("secret"), "{findings}");
    }
}

/// Issue 114: no scenario names the projects, and each of them has a result.
#[test]
fn a_test_without_a_result_in_one_project_is_missed() {
    let project = workspace();
    let source = "root = \"packages/cart\"\n";
    let coverage = "projects = [\"desktop\", \"phone\"]\ncoverage = \"all-applicable-projects\"\n";
    edit(&project, CONFIG, source, &format!("{source}{coverage}"));
    let other = "test('other', () => {});\n";
    let file = test_file("cart");
    project.write(&file, project.read(&file) + other);
    let run = |phone: Option<&str>| {
        let mut report = Report::new("playwright", "cart", "packages/cart");
        for name in ["desktop", "phone"] {
            report = report.test_in(&project, "cart.test.ts", "other", name, "passed");
        }
        report = report.test_in(&project, "cart.test.ts", "cart", "desktop", "passed");
        if let Some(status) = phone {
            report = report.test_in(&project, "cart.test.ts", "cart", "phone", status);
        }
        report.write(&project);
    };
    run(Some("passed"));
    approve(&project, "cart", "cart works");
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    run(Some("passed"));
    assert_eq!(gate(&project, &[])["verdict"], "pass");
    // The change is about something else in the package.
    edit(&project, &code_file("cart"), "=> 1", "=> 1 + 0");
    for phone in [None, Some("skipped"), Some("not-run"), Some("failed")] {
        run(phone);
        for report in [gate(&project, &[]), affected(&project)] {
            assert_eq!(report["verdict"], "fail", "{phone:?}");
            let state = state_of_tests(&report, "req:cart/fr-001#1");
            assert_eq!(state, "fail", "{phone:?}");
            let named = report["findings"].to_string();
            assert!(named.contains("phone"), "{phone:?}: {named}");
        }
        project.run(&["verify"]).assert_code(1);
    }
    run(Some("passed"));
    assert_eq!(affected(&project)["verdict"], "pass");
}
