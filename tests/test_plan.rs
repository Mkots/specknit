//! `specknit tests`: a focused test run for the current change.

mod common;

use common::Sandbox;
use common::example::{after_the_sources, commit, edit, git, playwright, repository, vitest};
use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};

const SUITE: &str = "pnpm exec turbo run test:contract test:e2e test:unit --continue --force";
const SHARED: &str = "packages/greeting/src/index.ts";

/// The example with another package that nobody uses, and a changed shared one.
fn changed() -> Sandbox {
    let project = repository();
    project.write(
        "packages/unused/package.json",
        "{\"name\": \"@example/unused\", \"scripts\": {\"test:unit\": \"vitest run\"}}",
    );
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    edit(&project, SHARED, "\"world\"", "\"everybody\"");
    project
}

#[track_caller]
fn plan(project: &Sandbox) -> Value {
    let result = project.run_in("e2e", &["tests", "--base", "main", "--json"]);
    result.assert_code(0).json()
}

/// Name and scope of the selected packages.
fn packages(plan: &Value) -> Vec<(&str, &str)> {
    let packages = plan["packages"].as_array().unwrap().iter();
    packages
        .map(|p| (p["name"].as_str().unwrap(), p["scope"].as_str().unwrap()))
        .collect()
}

/// The state of each tagged test.
fn states(plan: &Value) -> Vec<(&str, &str)> {
    let mut states: Vec<_> = plan["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|check| {
            (
                check["id"].as_str().unwrap(),
                check["state"].as_str().unwrap(),
            )
        })
        .collect();
    states.sort_unstable();
    states
}

// [test:test-plan/fr-001#1]
mod the_workspace {
    use super::*;

    #[test]
    fn is_read_from_the_manifests() {
        let project = changed();
        // pnpm ignores a package that the workspace does not list
        project.write("tools/x/package.json", "{\"name\": \"x\"}");
        let plan = plan(&project);
        let dirs: Vec<_> = plan["packages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| &p["dir"])
            .collect();
        assert_eq!(dirs, ["apps/web", "e2e", "packages/greeting"]);
        let reasons = plan["full_suite"]["reasons"].to_string();
        assert!(reasons.contains("tools/x/package.json changed and is in no package"));
    }

    #[test]
    fn may_be_missing_but_not_broken() {
        let project = changed();
        project.write("pnpm-workspace.yaml", "packages: nothing\n");
        let result = project.run(&["tests", "--base", "main"]);
        assert!(
            result
                .assert_code(2)
                .stderr()
                .contains("pnpm-workspace.yaml")
        );
        std::fs::remove_file(project.path().join("pnpm-workspace.yaml")).unwrap();
        let plan = plan(&project);
        assert_eq!(plan["packages"], json!([]));
        assert_eq!(plan["full_suite"]["recommended"], true);
        assert_eq!(plan["full_suite"]["command"], json!(null));
    }
}

// [test:test-plan/fr-007#1]
#[test]
fn packages_are_searched_where_the_patterns_lead() {
    let project = changed();
    // Whoever reads this fails.
    project.write("generated/deep/x/package.json", "{");
    // The plan has it because of what it depends on.
    let made = "{\"name\": \"made\", \"dependencies\": {\"@example/greeting\": \"workspace:*\"}}";
    project.write("packages/made/package.json", made);
    project.write(".gitignore", "generated/\npackages/made/\n");
    let dirs = |patterns: &str| {
        project.write("pnpm-workspace.yaml", format!("packages: [{patterns}]\n"));
        let plan = plan(&project);
        let packages = plan["packages"].as_array().unwrap().iter();
        let dirs = packages.map(|package| package["dir"].as_str().unwrap().to_string());
        dirs.collect::<Vec<_>>().join(" ")
    };
    // pnpm does not ask Git, so a pattern that names a place is followed
    assert_eq!(dirs("'packages/*'"), "packages/greeting packages/made");
    let named = dirs("packages/greeting, packages/made");
    assert_eq!(named, "packages/greeting packages/made");
    // only Git counts, and not what is hidden from search tools
    project.write(".ignore", "packages/greeting/\n");
    assert_eq!(dirs("'**'"), "apps/web e2e packages/greeting");
    std::fs::remove_file(project.path().join(".ignore")).unwrap();
    assert_eq!(
        dirs("'apps/**', '**/greeting', '!e2e'"),
        "apps/web packages/greeting"
    );

    project.write("pnpm-workspace.yaml", "packages: ['generated/**']\n");
    let result = project.run(&["tests", "--base", "main"]);
    let error = result.assert_code(2).stderr();
    assert!(error.contains("generated/deep/x/package.json"), "{error}");
}

// [test:test-plan/fr-002#3]
#[test]
fn packages_are_selected_with_their_reasons() {
    let plan = plan(&changed());
    assert_eq!(
        packages(&plan),
        [
            ("@example/web", "affected"),
            // has the browser test for the requirement that the file implements
            ("@example/e2e", "direct"),
            ("@example/greeting", "direct"),
        ]
    );
    let reasons = |index: usize| &plan["packages"][index]["reasons"];
    assert_eq!(
        reasons(0),
        &json!([{"kind": "depends-on", "packages": ["@example/greeting"]}])
    );
    assert_eq!(
        reasons(1),
        &json!([{
            "kind": "linked",
            "requirements": ["req:greeting/fr-002#1"],
            "tests": ["test:greeting/fr-002-page#1"],
        }, {
            "kind": "depends-on",
            "packages": ["@example/web"],
        }])
    );
    assert_eq!(reasons(2)[0], json!({"kind": "changed", "files": [SHARED]}));
    assert_eq!(plan["full_suite"]["recommended"], false);
    assert_eq!(plan["unlinked_changes"], json!([]));
}

#[test]
fn a_changed_requirement_selects_its_tests() {
    let project = repository();
    let spec = "specs/001-greeting/spec.md";
    edit(&project, spec, "are dropped", "are preserved");
    let plan = plan(&project);
    let selected = [("@example/web", "direct"), ("@example/greeting", "direct")];
    assert_eq!(packages(&plan), selected);
}

#[test]
fn a_removed_requirement_selects_the_tests_it_leaves() {
    let project = repository();
    let spec = "specs/001-greeting/spec.md";
    let text = project.read(spec);
    let (kept, _) = text.split_once("### FR-002").unwrap();
    project.write(spec, kept);
    let first = plan(&project);
    let selected = [("@example/e2e", "direct"), ("@example/greeting", "direct")];
    assert_eq!(packages(&first), selected);

    // without any test, nobody knows what to run
    let project = repository();
    project.write(
        "specs/001-greeting/more.md",
        "`req:greeting/fr-003#1`\n\nMore.\n",
    );
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    std::fs::remove_file(project.path().join("specs/001-greeting/more.md")).unwrap();
    let second = plan(&project);
    let reasons = json!(["req:greeting/fr-003#1 was removed and has no linked test"]);
    assert_eq!(second["full_suite"]["reasons"], reasons);
}

// [test:test-plan/fr-003#2]
#[test]
fn an_uncertain_scope_asks_for_the_full_suite() {
    let project = changed();
    project.write("packages/unused/src/helper.ts", "export {};\n");
    project.write("packages/unused/README.md", "No code.\n");
    let first = plan(&project);
    assert_eq!(
        first["unlinked_changes"],
        json!(["packages/unused/src/helper.ts"])
    );
    // its package has tests, so the scope is clear
    assert_eq!(first["full_suite"]["recommended"], false);

    // one without any tests is complete without a script for them
    project.write(
        "packages/unused/package.json",
        "{\"name\": \"@example/unused\"}",
    );
    assert_eq!(plan(&project)["full_suite"]["recommended"], false);

    project.write("tsconfig.base.json", "{}\n");
    let second = plan(&project);
    assert_eq!(
        second["full_suite"],
        json!({
            "recommended": true,
            "reasons": ["tsconfig.base.json changed and is in no package"],
            "command": SUITE,
            "commands": [SUITE],
        })
    );
}

// [test:test-plan/fr-004#2]
mod the_commands {
    use super::*;

    fn commands(plan: &Value) -> Vec<&str> {
        let commands = plan["commands"].as_array().unwrap().iter();
        commands.map(|c| c["command"].as_str().unwrap()).collect()
    }

    #[test]
    fn use_turborepo_for_every_task_that_it_knows() {
        let project = changed();
        let first = plan(&project);
        let turbo = |task: &str, package: &str| {
            format!("pnpm exec turbo run {task} --continue --force --filter=@example/{package}")
        };
        assert_eq!(
            commands(&first),
            [
                turbo("test:e2e", "e2e"),
                turbo("test:unit", "greeting"),
                turbo("test:contract", "web"),
                turbo("test:unit", "web"),
            ]
        );
        let reports = &first["commands"][0]["reports"];
        assert_eq!(reports, &json!([".specknit/results/e2e.json"]));

        // Turborepo would refuse a task that it does not know.
        edit(&project, "turbo.json", "\"test:e2e\"", "\"other\"");
        let second = plan(&project);
        let direct = "pnpm --filter=@example/e2e --no-bail run test:e2e";
        assert_eq!(commands(&second)[0], direct);
        let suite = "pnpm exec turbo run test:contract test:unit --continue --force";
        assert_eq!(
            second["full_suite"]["commands"],
            json!([suite, "pnpm --recursive --no-bail run test:e2e"])
        );
    }

    #[test]
    fn use_the_scripts_that_exist() {
        let project = changed();
        std::fs::remove_file(project.path().join("turbo.json")).unwrap();
        // without a word about the tasks, the names of the scripts count
        let settings = project.read("specknit.toml");
        let kept = settings.lines().filter(|line| !line.starts_with("task"));
        project.write("specknit.toml", kept.collect::<Vec<_>>().join("\n"));
        let web = "apps/web/package.json";
        edit(&project, web, "\"test:unit\":", "\"check\":");
        edit(&project, web, "\"test:contract\":", "\"check:contract\":");
        let plan = plan(&project);
        assert_eq!(
            commands(&plan),
            [
                "pnpm --filter=@example/e2e --no-bail run test:e2e",
                "pnpm --filter=@example/greeting --no-bail run test:unit",
            ]
        );
        let reasons = plan["full_suite"]["reasons"].to_string();
        assert!(reasons.contains("@example/web has no script for its tests"));
    }
}

// [test:test-plan/fr-005#1]
mod the_results {
    use super::*;

    const PAGE: &str = "test:greeting/fr-002-page#1";

    fn state<'a>(plan: &'a Value, id: &str) -> &'a str {
        states(plan)
            .into_iter()
            .find(|(test, _)| *test == id)
            .unwrap()
            .1
    }

    #[test]
    fn of_a_partial_run_leave_the_browser_open() {
        let project = changed();
        vitest(&project, "packages/greeting", "passed", after_the_sources());
        let plan = plan(&project);
        assert_eq!(
            states(&plan),
            [
                ("test:escaping/fr-001#1", "no-result"),
                ("test:greeting/fr-001#1", "passed"),
                ("test:greeting/fr-001-page#1", "no-result"),
                ("test:greeting/fr-002#1", "passed"),
                (PAGE, "no-result"),
            ]
        );
        assert_eq!(plan["partial"], true);
        project.run(&["verify"]).assert_code(2);
    }

    #[test]
    fn of_an_old_report_do_not_count() {
        let project = changed();
        let before = Timestamp::now() - SignedDuration::from_hours(1);
        vitest(&project, "packages/greeting", "passed", before);
        vitest(&project, "apps/web", "failed", after_the_sources());
        playwright(&project, "not-run");
        let plan = plan(&project);
        assert_eq!(
            states(&plan),
            [
                ("test:escaping/fr-001#1", "passed"),
                ("test:greeting/fr-001#1", "outdated"),
                ("test:greeting/fr-001-page#1", "failed"),
                ("test:greeting/fr-002#1", "outdated"),
                (PAGE, "no-result"),
            ]
        );
        let reports: Vec<_> = plan["reports"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| &r["state"])
            .collect();
        // the second suite of the app is one of them
        assert_eq!(reports, ["current", "current", "outdated", "current"]);

        vitest(&project, "apps/web", "skipped", after_the_sources());
        let plan = self::plan(&project);
        assert_eq!(state(&plan, "test:greeting/fr-001-page#1"), "skipped");
    }

    #[test]
    fn outside_of_the_selection_are_kept_apart() {
        let project = repository();
        edit(
            &project,
            "e2e/tests/greeting.spec.ts",
            "import",
            "// Changed.\nimport",
        );
        for package in ["apps/web", "packages/greeting"] {
            vitest(&project, package, "passed", after_the_sources());
        }
        playwright(&project, "passed");
        let plan = plan(&project);
        assert_eq!(
            plan["summary"],
            // the same requirement has a test in the shared package
            json!({"selected": {"passed": 3}, "outside": {"passed": 2}})
        );
    }
}

// [test:test-plan/fr-006#1]
#[test]
fn the_text_never_claims_more_than_a_part() {
    let project = changed();
    for package in ["apps/web", "packages/greeting"] {
        vitest(&project, package, "passed", after_the_sources());
    }
    playwright(&project, "passed");
    let before = git(&project, &["status", "--porcelain"])
        .stdout()
        .to_string();
    let result = project.run(&["tests", "--base", "main"]);
    let text = result.assert_code(0).stdout();
    for part in [
        "Changed files: 1, compared with",
        "  @example/greeting  packages/greeting\n    • changed: packages/greeting/src/index.ts\n",
        "Packages that might be affected\n  @example/web  apps/web\n    • depends on @example/greeting\n",
        "    writes .specknit/results/e2e.json\n",
        "Selected tests\n  5 passed\n",
        "This is a partial view. `specknit gate --base` checks what the change affects, and `specknit verify` the full suite.\n",
    ] {
        assert!(text.contains(part), "{part} missing\n{result}");
    }
    assert_eq!(git(&project, &["status", "--porcelain"]).stdout(), before);
}

#[test]
fn a_requirement_that_relies_on_a_changed_one_selects_its_tests() {
    let project = repository();
    project.write(
        "specs/002-mail/spec.md",
        "`req:mail/fr-001#1`\n\nMail.\n\nNeeds: test, req:greeting/fr-002#*\n",
    );
    let test = project.read("e2e/tests/greeting.spec.ts");
    let test = test.replace("test:greeting/fr-002-page#1", "test:mail/fr-001#1");
    project.write("e2e/tests/greeting.spec.ts", test);
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    let spec = "specs/001-greeting/spec.md";
    edit(&project, spec, "greet the world", "greet everyone");
    let plan = plan(&project);
    let e2e = plan["packages"].as_array().unwrap().iter();
    let e2e = e2e.filter(|package| package["name"] == "@example/e2e");
    let reasons: Vec<_> = e2e.map(|package| package["reasons"].to_string()).collect();
    assert!(reasons[0].contains("req:mail/fr-001#1"), "{reasons:?}");
}
