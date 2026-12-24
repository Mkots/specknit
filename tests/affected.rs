//! `specknit gate --base` and `specknit tests`: only what a change affects.

mod common;

use std::collections::BTreeSet;
use std::fs;

use common::example::{commit, edit, git};
use common::report::Report;
use common::review::approve;
use common::{Sandbox, field, tag};
use serde_json::{Value, json};

/// Packages with a requirement of the same name. `gift` relies on `lone` at a
/// fixed revision, and `shop` and `cart` on a helper of `testing`.
const PACKAGES: [&str; 4] = ["cart", "gift", "lone", "shop"];
const HELPER: &str = "packages/testing/src/expect.ts";
const LOCK: &str = "pnpm-lock.yaml";

fn id(package: &str) -> String {
    format!("req:{package}/fr-001#1")
}

fn spec(package: &str) -> String {
    format!("specs/001-{package}/{}", "spec.md")
}

fn test_file(package: &str) -> String {
    format!("packages/{package}/{package}.test.ts")
}

/// Everything is linked, passed, decided, reviewed and committed.
fn workspace() -> Sandbox {
    let project = Sandbox::initialized();
    project.write(".gitignore", ".specknit/\n");
    project.write("package.json", "{\"private\": true}\n");
    project.write("pnpm-workspace.yaml", "packages:\n  - packages/*\n");
    project.write(LOCK, "lockfileVersion: 9\n");
    project.write("README.md", "# Shop\n");
    let mut config = "[scenarios]\nrequire_current_review = true\n".to_string();
    project.write(
        "packages/testing/package.json",
        "{\"name\": \"@x/testing\", \"main\": \"./src/index.ts\"}",
    );
    project.write(
        "packages/testing/src/index.ts",
        "export * from './expect';\n",
    );
    project.write(
        HELPER,
        "export const expectOk = (result) => expect(result).toBe(1);\n",
    );
    for package in PACKAGES {
        config += &format!(
            "\n[[verify.reports]]\nrunner = \"specknit\"\nsource = \"{package}\"\nroot = \"packages/{package}\"\n"
        );
        add(&project, package);
    }
    project.write("specknit.toml", config);
    PACKAGES
        .iter()
        .for_each(|package| result(&project, package, "passed"));
    for package in PACKAGES {
        approve(&project, package, &format!("{package} works"));
    }
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    git(&project, &["switch", "--quiet", "--create", "work"]);
    PACKAGES
        .iter()
        .for_each(|package| result(&project, package, "passed"));
    project
}

fn add(project: &Sandbox, package: &str) {
    let uses = ["shop", "cart"].contains(&package);
    let (dependencies, import, check) = match uses {
        true => (
            "{\"@x/testing\": \"workspace:*\"}",
            "import { expectOk } from '@x/testing';\n",
            "expectOk(work())",
        ),
        false => ("{}", "", "expect(work()).toBe(1)"),
    };
    let dir = format!("packages/{package}");
    project.write(
        format!("{dir}/package.json"),
        format!(
            "{{\"name\": \"@x/{package}\", \"scripts\": {{\"test\": \"vitest run\"}}, \"devDependencies\": {dependencies}}}"
        ),
    );
    project.write(
        format!("{dir}/{package}.ts"),
        tag(&format!("impl:{package}/fr-001#1")) + "export const work = () => 1;\n",
    );
    project.write(
        test_file(package),
        format!("import {{ test, expect }} from 'vitest';\nimport {{ work }} from './{package}';\n{import}")
            + &tag(&format!("test:{package}/fr-001#1"))
            + &format!("test('{package}', () => {{ {check}; }});\n"),
    );
    let relies = if package == "gift" {
        ", req:lone/fr-001#1"
    } else {
        ""
    };
    project.write(
        spec(package),
        format!(
            "# Feature Specification: {package}\n\n#### FR-001: Work\n\n`req:{package}/fr-001#1`\n\nIt MUST work.\n\nNeeds: impl, test{relies}\n"
        ),
    );
    project.write(format!("specs/001-{package}/contracts/api.md"), "# API\n");
    project.write(
        format!("specs/001-{package}/scenarios.md"),
        format!(
            "# Scenarios\n\n\
             | Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |\n\
             |---|---|---|---|---|---|---|---|\n\
             | {package} works | success | yes | FR-001 | contracts/api.md | test:{package}/fr-001 | | no |\n"
        ),
    );
    let edges = |checked: &str| {
        project.write(
            format!("specs/001-{package}/edges.md"),
            format!(
                "# Edge cases\n\n\
                 | Case | Requirement | Decision | Expected | Source | Reason | Decided by | Checked against |\n\
                 |---|---|---|---|---|---|---|---|\n\
                 | {package} works | FR-001 | accepted | It works | spec.md | | | {checked} |\n"
            ),
        );
    };
    edges("");
    let report = project
        .run(&["edges", "--feature", package, "--json"])
        .json();
    edges(field(&report["requirements"], "fingerprint")[0]);
}

fn result(project: &Sandbox, package: &str, status: &str) {
    let file = format!("{package}.test.ts");
    Report::new("vitest", package, &format!("packages/{package}"))
        .test(project, &file, package, status)
        .write(project);
}

fn remove(project: &Sandbox, file: &str) {
    fs::remove_file(project.path().join(file)).unwrap();
}

/// The whole project, or the part that the changes since `main` affect.
#[track_caller]
fn gate(project: &Sandbox, options: &[&str]) -> Value {
    let result = project.run(&[&["gate", "--json"], options].concat());
    let report = result.json();
    let code = match report["verdict"].as_str() {
        Some("pass") => 0,
        Some("fail") => 1,
        _ => 2,
    };
    result.assert_code(code);
    report
}

#[track_caller]
fn affected(project: &Sandbox) -> Value {
    gate(project, &["--base", "main"])
}

fn evaluated(report: &Value) -> Vec<&str> {
    let mut ids = field(&report["requirements"], "id");
    ids.sort_unstable();
    ids
}

fn ids(packages: &[&str]) -> Vec<String> {
    packages.iter().map(|package| id(package)).collect()
}

/// The kinds of the reasons for the requirement of a package.
fn reasons<'a>(report: &'a Value, package: &str) -> Vec<&'a Value> {
    let requirements = report["requirements"].as_array().unwrap();
    let found = requirements.iter().find(|r| r["id"] == id(package));
    let found = found.unwrap_or_else(|| panic!("{package} is not selected: {report:#}"));
    found["selected_by"].as_array().unwrap().iter().collect()
}

// [test:affected/fr-001#1]
#[test]
fn a_change_since_the_base_has_a_scope() {
    let project = workspace();
    edit(&project, "packages/lone/lone.ts", "=> 1", "=> 2 - 1");
    commit(&project);
    // neither of them is in a commit
    edit(&project, "packages/shop/shop.ts", "=> 1", "=> 2 - 1");
    project.write("packages/cart/new.ts", "export {};\n");
    let report = affected(&project);
    assert_eq!(report["verdict"], "pass", "{report:#}");
    let scope = &report["scope"];
    assert_eq!(scope["requested"], "affected");
    assert_eq!(scope["effective"], "affected");
    let commit = |revision: &str| {
        let commit = git(&project, &["rev-parse", revision]);
        commit.stdout().trim().to_string()
    };
    assert_eq!(
        scope["base"],
        json!({
            "revision": "main",
            "merge_base": commit("main"),
            "head": commit("work"),
            "uncommitted": true,
            "changed_files": 3,
        })
    );
    assert_eq!(evaluated(&report), ids(&PACKAGES));

    remove(&project, "packages/cart/new.ts");
    let text = project.run(&["gate", "--base", "main"]);
    let text = text.assert_code(0).stdout();
    assert!(
        text.starts_with("PASS  affected  3 of 4 requirements evaluated\nChanges from "),
        "{text}"
    );
    assert!(text.contains("  left out   1"), "{text}");
    let summary = &affected(&project)["summary"];
    assert_eq!(summary["requirements"], 4);
    assert_eq!(summary["not_evaluated"], 1);
    let full = gate(&project, &[]);
    assert_eq!(
        full["scope"],
        json!({"requested": "full", "effective": "full", "no_impact": false})
    );
}

// [test:affected/fr-002#1]
#[test]
fn a_change_selects_the_requirements_behind_it() {
    let all = ["cart", "shop"];
    let edits: [(&str, &str, &str, &[&str], &str); 8] = [
        (
            &spec("cart"),
            "It MUST",
            "The cart MUST",
            &["cart"],
            "definition",
        ),
        ("packages/cart/cart.ts", "=> 1", "=> 2", &["cart"], "file"),
        (HELPER, "toBe", "toEqual", &all, "file"),
        (
            "packages/testing/package.json",
            "\"name\"",
            " \"name\"",
            &all,
            "package",
        ),
        (
            "specs/001-cart/contracts/api.md",
            "API",
            "New API",
            &["cart"],
            "document",
        ),
        (
            "specs/001-cart/scenarios.md",
            "| no |",
            "| yes |",
            &["cart"],
            "document",
        ),
        (
            "specs/001-cart/edges.md",
            "It works",
            "It does",
            &["cart"],
            "document",
        ),
        (
            "specs/001-cart/reviews.json",
            "\"success\"",
            "\"other\"",
            &["cart"],
            "document",
        ),
    ];
    for (file, from, to, packages, kind) in edits {
        let project = workspace();
        edit(&project, file, from, to);
        let report = affected(&project);
        assert_eq!(evaluated(&report), ids(packages), "{file}");
        let reasons = reasons(&report, packages[0]);
        assert_eq!(reasons[0]["kind"], kind, "{file}: {reasons:?}");
    }
    let project = workspace();
    edit(&project, HELPER, "toBe", "toEqual");
    let report = affected(&project);
    let way = [
        "packages/shop/shop.test.ts",
        "packages/testing/src/index.ts",
        HELPER,
    ];
    assert_eq!(reasons(&report, "shop")[0]["way"], json!(way));
    let way = json!(["@x/shop", "@x/testing"]);
    assert_eq!(reasons(&report, "shop")[1]["way"], way);
}

// [test:affected/fr-003#1]
#[test]
fn what_relies_on_a_change_is_selected_too() {
    let project = workspace();
    let file = spec("lone");
    edit(&project, &file, "It MUST", "It really MUST");
    let report = affected(&project);
    assert_eq!(evaluated(&report), ids(&["gift", "lone"]));
    let way = json!([{"kind": "relies", "way": [id("gift"), id("lone")]}]);
    assert_eq!(json!(reasons(&report, "gift")), way);

    // at a revision that is not there any more
    edit(&project, &file, "fr-001#1", "fr-001#2");
    let report = affected(&project);
    assert_eq!(
        evaluated(&report),
        [id("gift"), "req:lone/fr-001#2".to_string()]
    );
    assert_eq!(report["verdict"], "fail");

    // or of a requirement that is gone
    project.write(&file, "# Feature Specification: lone\n");
    let report = affected(&project);
    assert_eq!(evaluated(&report), ids(&["gift"]));
    let codes = field(&report["findings"], "code");
    assert!(
        codes.iter().any(|code| code.starts_with("trace.")),
        "{codes:?}"
    );

    let text = project.run(&["gate", "--base", "main"]);
    let line = format!("  {}  relies on another one: ", id("gift"));
    assert!(text.stdout().contains(&line), "{text}");
}

type Defect = (&'static str, fn(&Sandbox));

/// Each breaks something about `cart`, which the change touches.
const DEFECTS: [Defect; 9] = [
    ("a failed test", |project| result(project, "cart", "failed")),
    ("a skipped test", |project| {
        result(project, "cart", "skipped")
    }),
    ("no report", |project| {
        remove(project, ".specknit/results/cart.json")
    }),
    ("a broken report", |project| {
        project.write(".specknit/results/cart.json", "{");
    }),
    ("a weaker assertion", |project| {
        edit(project, HELPER, "toBe(1)", "toBeTruthy()");
    }),
    ("a removed tag", |project| {
        edit(project, "packages/cart/cart.ts", "impl:cart/fr-001#1", "");
    }),
    ("an older edge case", |project| {
        edit(project, &spec("cart"), "It MUST", "It really MUST");
    }),
    ("a scenario that is gone", |project| {
        edit(
            project,
            "specs/001-cart/scenarios.md",
            "| cart works |",
            "| cart runs |",
        );
    }),
    ("a document that nobody can read", |project| {
        project.write("specs/001-cart/reviews.json", "<<<<<<<");
    }),
];

// [test:affected/fr-004#1]
#[test]
fn both_modes_find_the_same_for_each_selected_requirement() {
    for (name, break_it) in DEFECTS {
        let project = workspace();
        assert_eq!(gate(&project, &[])["verdict"], "pass");
        edit(&project, "packages/cart/cart.ts", "=> 1", "=> 3 - 2");
        break_it(&project);
        let (full, part) = (gate(&project, &[]), affected(&project));
        assert_ne!(full["verdict"], "pass", "{name}");
        assert_eq!(part["verdict"], full["verdict"], "{name}");
        assert_eq!(part["scope"]["effective"], "affected", "{name}");
        let selected: BTreeSet<&str> = evaluated(&part).into_iter().collect();
        assert!(selected.contains(id("cart").as_str()), "{name}");
        assert!(!selected.contains(id("lone").as_str()), "{name}");
        // Those about the project count for both.
        let of = |report: &Value| -> Vec<Value> {
            let findings = report["findings"].as_array().unwrap().iter();
            let findings = findings.filter(|finding| {
                let about = finding["requirement"].as_str();
                about.is_none_or(|about| selected.contains(about))
            });
            findings.cloned().collect()
        };
        assert_eq!(of(&part), of(&full), "{name}");
        for requirement in part["requirements"].as_array().unwrap() {
            let mut all = full["requirements"].as_array().unwrap().iter();
            let same = all.find(|other| other["id"] == requirement["id"]).unwrap();
            assert_eq!(requirement["checks"], same["checks"], "{name}");
        }
    }
}

#[test]
fn links_are_checked_everywhere() {
    let project = workspace();
    edit(&project, "packages/lone/lone.ts", "impl:lone/fr-001#1", "");
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    edit(&project, "packages/cart/cart.ts", "=> 1", "=> 3 - 2");
    let report = affected(&project);
    assert_eq!(evaluated(&report), ids(&["cart"]));
    assert_eq!(field(&report["findings"], "requirement"), [id("lone")]);
    let text = project.run(&["gate", "--base", "main"]);
    let line = format!("{}  only its links were evaluated", id("lone"));
    assert!(text.assert_code(1).stdout().contains(&line), "{text}");
}

// [test:affected/fr-005#1]
mod in_doubt {
    use super::*;

    #[track_caller]
    fn assert_full(project: &Sandbox, base: &str, reason: &str) {
        let report = gate(project, &["--base", base]);
        let scope = &report["scope"];
        assert_eq!(scope["requested"], "affected");
        assert_eq!(scope["effective"], "full");
        assert_eq!(scope["no_impact"], false);
        assert_eq!(report["summary"]["not_evaluated"], 0);
        let reasons = scope["fallback"].as_array().unwrap();
        let reasons: Vec<_> = reasons.iter().map(|r| r.as_str().unwrap()).collect();
        assert!(reasons.iter().any(|r| r.contains(reason)), "{reasons:?}");
        let text = project.run(&["gate", "--base", base]);
        assert!(
            text.stdout().contains("Everything was evaluated, because"),
            "{text}"
        );
    }

    #[test]
    fn everything_is_evaluated() {
        let project = workspace();
        assert_full(
            &project,
            "origin/none",
            "origin/none is not in this repository",
        );
        edit(&project, LOCK, "9", "10");
        assert_full(
            &project,
            "main",
            "pnpm-lock.yaml changed and is in no package",
        );
        remove(&project, "pnpm-workspace.yaml");
        assert_full(&project, "main", "the project is no pnpm workspace");
        // a project can also have a base that specknit cannot read
        let project = workspace();
        project.write("packages/lone/package.json", "{");
        assert_full(&project, "main", "package.json");
    }

    #[test]
    fn an_import_that_cannot_be_resolved_selects_its_requirement() {
        let project = workspace();
        let import = "import { test, expect } from 'vitest';\nimport '@x/unknown';";
        edit(
            &project,
            &test_file("lone"),
            "import { test, expect } from 'vitest';",
            import,
        );
        edit(&project, "specs/001-lone/scenarios.md", "| yes |", "| no |");
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        project.write("README.md", "# Another shop\n");
        assert_eq!(affected(&project)["scope"]["no_impact"], true);
        project.write("packages/cart/new.ts", "export {};\n");
        let report = affected(&project);
        assert_eq!(evaluated(&report), ids(&["cart", "gift", "lone"]));
        let reason = json!([{"kind": "unresolved", "way": [test_file("lone")]}]);
        assert_eq!(json!(reasons(&report, "lone")), reason);
    }

    #[test]
    fn a_test_outside_of_all_packages_is_selected() {
        let project = workspace();
        project.write(
            "e2e/shop.test.ts",
            "import { test } from 'vitest';\n".to_string()
                + &tag("test:lone/fr-001-page#1")
                + "test('page', () => {});\n",
        );
        edit(
            &project,
            &spec("lone"),
            "impl, test",
            "impl, test, test:lone/fr-001-page",
        );
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        edit(&project, "packages/cart/cart.ts", "=> 1", "=> 3 - 2");
        let report = affected(&project);
        assert_eq!(evaluated(&report), ids(&["cart", "gift", "lone"]));
        assert_eq!(reasons(&report, "lone")[0]["kind"], "no_package");
    }
}

// [test:affected/fr-006#1]
#[test]
fn a_change_without_impact_passes() {
    let project = workspace();
    PACKAGES.iter().for_each(|package| {
        remove(&project, &format!(".specknit/results/{package}.json"));
    });
    project.write("README.md", "# Another shop\n");
    let report = affected(&project);
    assert_eq!(report["verdict"], "pass", "{report:#}");
    assert_eq!(report["scope"]["no_impact"], true);
    assert_eq!(report["scope"]["effective"], "affected");
    assert_eq!(report["summary"]["evaluated"], 0);
    assert_eq!(report["work"]["reports"], 0);
    let text = project.run(&["gate", "--base", "main"]);
    let text = text.assert_code(0).stdout();
    assert!(
        text.starts_with("PASS  affected  0 of 4 requirements evaluated\n"),
        "{text}"
    );
    assert!(text.contains("no_impact"), "{text}");
    // a package without a requirement
    project.write("packages/free/package.json", "{\"name\": \"@x/free\"}");
    project.write("packages/free/index.ts", "export {};\n");
    assert_eq!(affected(&project)["scope"]["no_impact"], true);
}

// [test:affected/fr-007#1]
#[test]
fn the_plan_has_every_test_that_the_gate_needs() {
    let plan = |project: &Sandbox| {
        let plan = project.run(&["tests", "--base", "main", "--json"]);
        plan.assert_code(0).json()
    };
    let project = workspace();
    // a scenario of one feature relies on a test of another
    edit(
        &project,
        "specs/001-lone/scenarios.md",
        "test:lone/fr-001 ",
        "test:lone/fr-001, test:cart/fr-001 ",
    );
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    edit(&project, &spec("lone"), "It MUST", "It really MUST");
    let names = ["@x/cart", "@x/gift", "@x/lone"];
    assert_eq!(field(&plan(&project)["packages"], "name"), names);
    // with their reports the gate has all that it needs
    remove(&project, ".specknit/results/shop.json");
    let codes = affected(&project);
    let codes = field(&codes["findings"], "code");
    assert!(
        !codes.iter().any(|code| code.starts_with("reports.")),
        "{codes:?}"
    );

    edit(&project, LOCK, "9", "10");
    let (plan, report) = (plan(&project), affected(&project));
    assert_eq!(plan["full_suite"]["recommended"], true);
    assert_eq!(plan["full_suite"]["reasons"], report["scope"]["fallback"]);
}

// [test:affected/fr-008#1]
#[test]
fn reports_of_other_packages_do_not_count() {
    let project = workspace();
    edit(&project, HELPER, "toBe(1)", "toBe(2 - 1)");
    // that of a third package is missing, and that of a fourth is from another run
    remove(&project, ".specknit/results/lone.json");
    edit(
        &project,
        ".specknit/results/gift.json",
        "\"local\"",
        "\"other\"",
    );
    let report = affected(&project);
    assert_eq!(evaluated(&report), ids(&["cart", "shop"]));
    // both reviews are stale, and nothing else is wrong
    let codes = field(&report["findings"], "code");
    assert_eq!(codes, ["review.stale", "review.stale"], "{report:#}");
    assert_eq!(report["work"]["reports"], 2);
    let files = report["work"]["files"].as_u64().unwrap();
    assert!((1..=14).contains(&files), "{files}");
    assert_eq!(gate(&project, &[])["verdict"], "error");

    // without settings, the reports that are there say what they are about
    project.write(
        "specknit.toml",
        "[scenarios]\nrequire_current_review = true\n",
    );
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    edit(&project, "packages/cart/cart.ts", "=> 1", "=> 3 - 2");
    let report = affected(&project);
    assert_eq!(report["work"]["reports"], 1, "{report:#}");
    remove(&project, ".specknit/results/cart.json");
    let report = affected(&project);
    let codes = field(&report["findings"], "code");
    assert!(codes.contains(&"reports.missing"), "{codes:?}");
}

// [test:affected/fr-009#1]
#[test]
fn a_file_that_only_the_base_has_still_counts() {
    let project = workspace();
    // no manifest says that the test uses it
    let file = "packages/testing/src/data.json";
    let data = "../testing/src/data.json";
    project.write(file, "{}\n");
    edit(
        &project,
        &test_file("lone"),
        "expect(work())",
        &format!("load('{data}'); expect(work())"),
    );
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    remove(&project, file);
    let report = affected(&project);
    assert_eq!(evaluated(&report), ids(&PACKAGES));
    let way = json!([{"kind": "file", "way": [test_file("lone"), file]}]);
    assert_eq!(json!(reasons(&report, "lone")), way);

    // and so does a renamed one, under its old name
    project.write("packages/testing/src/other.json", "{}\n");
    edit(&project, &test_file("lone"), "data.json", "other.json");
    let report = affected(&project);
    let reasons = json!(reasons(&report, "lone"));
    assert_eq!(reasons[0]["way"], json!([test_file("lone")]));
}
