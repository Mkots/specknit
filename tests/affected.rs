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

// [test:affected/fr-002#2]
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

// [test:affected/fr-005#2]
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

/// A page that `lone` reads with a computed path, so no import leads to it.
const PAGE: &str = "packages/lone/content/a.md";

/// [`workspace`] with [`PAGE`], and with a table `[impact]`.
fn with_page(impact: &str) -> Sandbox {
    let project = workspace();
    project.write(PAGE, "# Page\n");
    project.write("prompts/ask.md", "# Ask\n");
    project.write("packages/lone/README.md", "# Lone\n");
    project.write("packages/lone/data.json", "{}\n");
    let read = "import { readdirSync } from 'node:fs';\nexport const pages = () => readdirSync(new URL('./content', import.meta.url));\n";
    project.write("packages/lone/pages.ts", read);
    let config = project.read("specknit.toml");
    project.write("specknit.toml", format!("{config}\n[impact]\n{impact}\n"));
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    project
}

#[track_caller]
fn plan(project: &Sandbox) -> Value {
    let plan = project.run(&["tests", "--base", "main", "--json"]);
    plan.assert_code(0).json()
}

// [test:impact-inputs/fr-001#1]
#[test]
fn markdown_in_a_package_is_a_part_of_it() {
    let project = with_page("");
    project.write(PAGE, "# Another page\n");
    let report = affected(&project);
    assert_eq!(evaluated(&report), ids(&["gift", "lone"]));
    let reason = json!([{"kind": "package", "way": ["@x/lone"], "file": PAGE}]);
    assert_eq!(json!(reasons(&report, "lone")), reason);
    let plan = plan(&project);
    assert!(field(&plan["packages"], "name").contains(&"@x/lone"));
    assert_eq!(plan["unlinked_changes"], json!([PAGE]));
    let impact = project.run(&["impact", "--base", "main", "--json"]).json();
    assert_eq!(impact["untraced_files"], json!([PAGE]));

    // also if only the base has it
    remove(&project, PAGE);
    assert_eq!(evaluated(&affected(&project)), ids(&["gift", "lone"]));

    // what is about a package and what is outside of all are documents
    git(&project, &["checkout", "--quiet", "."]);
    for file in [
        "packages/lone/README.md",
        "packages/lone/Changelog.MD",
        "README.md",
        "prompts/ask.md",
    ] {
        project.write(file, "# Corrected\n");
    }
    assert_eq!(affected(&project)["scope"]["no_impact"], true);
    let plan = self::plan(&project);
    assert_eq!(plan["packages"], json!([]));
    assert_eq!(plan["unlinked_changes"], json!([]));
}

// [test:impact-inputs/fr-002#1]
#[test]
fn a_declaration_wins_over_the_name() {
    const FILE: &str = "packages/lone/data.json";
    let selects = |impact: &str, file: &str| {
        let project = with_page(impact);
        project.write(file, "\"changed\"\n");
        let report = affected(&project);
        let scope = &report["scope"];
        match (scope["effective"].as_str(), scope["no_impact"].as_bool()) {
            (Some("full"), _) => "everything",
            (_, Some(true)) => "nothing",
            _ => {
                assert_eq!(evaluated(&report), ids(&["gift", "lone"]), "{impact}");
                "its package"
            }
        }
    };
    let documentation = "documentation = [\"packages/lone/**\"]\n";
    let runtime = "runtime_inputs = [\"packages/*/data.json\", \"packages/lone/README.md\"]\n";
    let global = "global_inputs = [\"packages/lone/data.*\"]\n";
    assert_eq!(selects("", FILE), "its package");
    assert_eq!(selects(documentation, FILE), "nothing");
    assert_eq!(selects(documentation, PAGE), "nothing");
    assert_eq!(selects(runtime, "packages/lone/README.md"), "its package");
    assert_eq!(selects(global, FILE), "everything");
    // the larger answer wins, whatever the order
    assert_eq!(
        selects(&format!("{documentation}{runtime}"), FILE),
        "its package"
    );
    assert_eq!(
        selects(&format!("{runtime}{documentation}"), FILE),
        "its package"
    );
    assert_eq!(
        selects(&format!("{documentation}{global}"), FILE),
        "everything"
    );
    assert_eq!(
        selects(&format!("{documentation}{runtime}{global}"), FILE),
        "everything"
    );
    // outside of all packages, nothing says which one reads it
    let prompts = "runtime_inputs = [\"prompts/**\"]";
    assert_eq!(selects(prompts, "prompts/ask.md"), "everything");

    // the settings cannot declare themselves harmless
    let project = with_page("documentation = [\"**\"]");
    edit(&project, "specknit.toml", "[impact]", "# changed\n[impact]");
    assert_eq!(affected(&project)["scope"]["effective"], "full");
}

// [test:impact-inputs/fr-003#1]
#[test]
fn a_global_input_affects_everything() {
    let project = with_page("global_inputs = [\"packages/testing/**\", \"pnpm-lock.yaml\"]");
    edit(&project, HELPER, "toBe", "toEqual");
    edit(&project, LOCK, "9", "10");
    let (plan, report) = (plan(&project), affected(&project));
    assert_eq!(evaluated(&report), ids(&PACKAGES));
    let because = [
        format!("{HELPER} changed, impact.global_inputs has `packages/testing/**`"),
        format!("{LOCK} changed, impact.global_inputs has `{LOCK}`"),
    ];
    assert_eq!(report["scope"]["fallback"], json!(because));
    // followed by what the plan itself has to say
    let reasons = plan["full_suite"]["reasons"].as_array().unwrap();
    assert_eq!(json!(reasons[..2]), json!(because));
}

// [test:impact-inputs/fr-004#1]
#[test]
fn a_reason_names_the_declaration() {
    let project = with_page("runtime_inputs = [\"packages/*/content/**\", \"prompts/**\"]");
    project.write(PAGE, "# Another page\n");
    let declared = "impact.runtime_inputs has `packages/*/content/**`";
    let report = affected(&project);
    assert_eq!(reasons(&report, "lone")[0]["declared"], declared);
    let text = project.run(&["gate", "--base", "main"]);
    let line = format!("{PAGE} changed in its package @x/lone, {declared}");
    assert!(text.stdout().contains(&line), "{text}");
    let reason = json!({"kind": "changed", "files": [PAGE], "declared": {PAGE: declared}});
    assert_eq!(plan(&project)["packages"][1]["reasons"][0], reason);
    let text = project.run(&["tests", "--base", "main"]);
    let line = format!("changed: {PAGE} ({declared})");
    assert!(text.stdout().contains(&line), "{text}");

    project.write("prompts/ask.md", "# Another question\n");
    let because = json!([
        "prompts/ask.md changed and is in no package, impact.runtime_inputs has `prompts/**`"
    ]);
    assert_eq!(affected(&project)["scope"]["fallback"], because);
    assert_eq!(plan(&project)["full_suite"]["reasons"], because);
}

#[test]
fn a_change_without_impact_passes() {
    let project = workspace();
    PACKAGES.iter().for_each(|package| {
        remove(&project, &format!(".specknit/results/{package}.json"));
    });
    project.write("README.md", "# Another shop\n");
    let report = affected(&project);
    assert_eq!(report["verdict"], "pass", "{report:#}");
    assert_eq!(report["evaluation"], "no_impact");
    assert_eq!(report["scope"]["no_impact"], true);
    assert_eq!(report["scope"]["effective"], "affected");
    assert_eq!(report["summary"]["evaluated"], 0);
    assert_eq!(report["work"]["reports"], 0);
    let text = project.run(&["gate", "--base", "main"]);
    let text = text.assert_code(0).stdout();
    assert!(
        text.starts_with("NO IMPACT  affected  0 of 4 requirements evaluated\n"),
        "{text}"
    );
    assert!(text.contains("no_impact"), "{text}");
    // a package without a requirement
    project.write("packages/free/package.json", "{\"name\": \"@x/free\"}");
    project.write("packages/free/index.ts", "export {};\n");
    assert_eq!(affected(&project)["scope"]["no_impact"], true);
}

// [test:affected/fr-006#2]
#[test]
fn every_report_tells_an_empty_evaluation_from_a_pass() {
    let published = |project: &Sandbox| {
        let args = [
            "gate",
            "--base",
            "main",
            "--github-actions",
            "--html-report",
            ".git/gate.html",
        ];
        let env = [
            ("GITHUB_STEP_SUMMARY", ".git/summary"),
            ("GITHUB_OUTPUT", ".git/outputs"),
        ];
        let result = project.run_with_env(&args, &env);
        result.assert_code(0);
        let read = |file: &str| project.read(format!(".git/{file}"));
        (read("summary"), read("outputs"), read("gate.html"))
    };
    let project = workspace();
    project.write("README.md", "# Another shop\n");
    let (summary, outputs, html) = published(&project);
    assert!(summary.contains("specknit gate: no impact\n"), "{summary}");
    assert_eq!(outputs, "ok=true\noutcome=clean\nevaluation=no_impact\n");
    assert!(
        html.contains("<p class=\"outcome clean\">no impact</p>"),
        "{html}"
    );
    assert!(html.contains("so nothing had to be evaluated"), "{html}");

    let project = workspace();
    edit(&project, "packages/cart/cart.ts", "=> 1", "=> 2 - 1");
    assert_eq!(affected(&project)["evaluation"], "evaluated");
    let (summary, outputs, html) = published(&project);
    assert!(summary.contains("specknit gate: clean\n"), "{summary}");
    assert!(outputs.ends_with("evaluation=evaluated\n"), "{outputs}");
    assert!(!html.contains("no impact"), "{html}");

    let project = Sandbox::initialized();
    let report = gate(&project, &[]);
    assert_eq!(
        (&report["verdict"], &report["evaluation"]),
        (&json!("pass"), &json!("no_requirements"))
    );
    let text = project.run(&["gate"]);
    assert!(
        text.stdout().starts_with("NO REQUIREMENTS  full  0 of 0 "),
        "{text}"
    );
    project.write("specknit.toml", "[");
    assert_eq!(gate(&project, &[])["evaluation"], "not_started");
}

// [test:affected/fr-010#1]
#[test]
fn chosen_files_need_an_evaluation() {
    let project = workspace();
    project.write("packages/free/package.json", "{\"name\": \"@x/free\"}");
    let config = project.read("specknit.toml");
    let rule = "[profiles.ci.gate]\nrequire_evaluation = [\"packages/*/*.ts\"]\n";
    project.write("specknit.toml", format!("{config}\n{rule}"));
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    let ci = |project: &Sandbox| gate(project, &["--profile", "ci", "--base", "main"]);

    // nobody asked for this file
    project.write("packages/free/data.json", "{}\n");
    assert_eq!(ci(&project)["evaluation"], "no_impact");
    project.write("packages/free/index.ts", "export {};\n");
    assert_eq!(affected(&project)["verdict"], "pass");
    let report = ci(&project);
    assert_eq!(
        (&report["verdict"], &report["evaluation"]),
        (&json!("fail"), &json!("no_impact"))
    );
    let finding = &report["findings"][0];
    assert_eq!(finding["code"], "scope.nothing_evaluated");
    assert_eq!(finding["file"], "packages/free/index.ts");
    assert_eq!(
        finding["notes"],
        json!(["packages/free/index.ts (`packages/*/*.ts`)"])
    );
    let text = project.run(&["--profile", "ci", "gate", "--base", "main"]);
    assert!(
        text.stdout().starts_with("FAIL  affected  0 of 4 "),
        "{text}"
    );

    // together with a change that affects something
    edit(&project, "packages/cart/cart.ts", "=> 1", "=> 2 - 1");
    let report = ci(&project);
    assert_eq!(
        (&report["verdict"], &report["evaluation"]),
        (&json!("pass"), &json!("evaluated"))
    );

    project.write("specknit.toml", "[gate]\nrequire_evaluation = [\"/src\"]\n");
    let result = project.run(&["gate"]);
    assert!(
        result
            .assert_code(2)
            .stdout()
            .contains("invalid pattern `/src` in gate.require_evaluation"),
        "{result}"
    );
}

// [test:affected/fr-007#1]
#[test]
fn the_plan_has_every_test_that_the_gate_needs() {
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
