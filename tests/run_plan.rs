//! The part of `specknit tests --json` for a workflow with a job for each unit,
//! and what the gate makes of the reports of these jobs.

mod common;

use std::collections::BTreeSet;
use std::fs;

use common::example::{commit, edit, git, repository};
use common::workspace::{
    HELPER, LOCK, affected, code_file, id, result, spec, test_file, workspace,
};
use common::{Sandbox, field};
use serde_json::{Value, json};

const ESCAPING: &str = "specs/002-escaping/spec.md";

#[track_caller]
fn plan(project: &Sandbox) -> Value {
    let result = project.run(&["tests", "--base", "main", "--json"]);
    result.assert_code(0).json()["execution"].take()
}

fn units(plan: &Value) -> Vec<&str> {
    field(&plan["units"], "id")
}

/// The command of a unit, as one would type it.
#[track_caller]
fn command(plan: &Value, unit: &str) -> String {
    let mut all = plan["units"].as_array().unwrap().iter();
    let found = all.find(|found| found["id"] == unit);
    let found = found.unwrap_or_else(|| panic!("no unit {unit}: {plan:#}"));
    let words = found["command"].as_array().unwrap().iter();
    let words: Vec<&str> = words.map(|word| word.as_str().unwrap()).collect();
    words.join(" ")
}

/// Nobody can take a plan without units for one that needs none.
#[track_caller]
fn assert_unresolved(project: &Sandbox, problem: &str) {
    let plan = plan(project);
    assert_eq!(plan["state"], "unresolved", "{plan:#}");
    assert_eq!(plan["units"], json!([]));
    assert_eq!(plan["suites"]["selected"], 0);
    let problems = plan["problems"].to_string().replace("\\\"", "\"");
    assert!(problems.contains(problem), "{problem}: {plan:#}");
}

/// The example with one changed requirement, whose tests are in one package.
fn changed() -> Sandbox {
    let project = repository();
    edit(&project, ESCAPING, "as text", "as plain text");
    project
}

// [test:run-plan/fr-001#1]
#[test]
fn the_plan_says_what_runs_and_why() {
    let project = changed();
    let status = || {
        git(&project, &["status", "--porcelain"])
            .stdout()
            .to_string()
    };
    let before = status();
    let commit = git(&project, &["rev-parse", "main"]);
    let commit = commit.stdout().trim();
    let unit = |suite: &str, source: &str| {
        json!({
            "id": format!("example-web-test-{suite}"),
            "package": "@example/web",
            "dir": "apps/web",
            "task": format!("test:{suite}"),
            "tool": "turbo",
            "command": [
                "pnpm", "exec", "turbo", "run", format!("test:{suite}"), "--filter=@example/web",
            ],
            "shard": null,
            "reports": [{
                "runner": "specknit",
                "source": source,
                "root": "apps/web",
                "results": ".specknit/results",
                "projects": [],
            }],
        })
    };
    assert_eq!(
        plan(&project),
        json!({
            "version": 1,
            "state": "ready",
            "scope": "affected",
            "base": commit,
            "head": commit,
            "uncommitted": true,
            "requirements": [{
                "id": "req:escaping/fr-001#1",
                "reasons": [{"kind": "definition", "change": "edited"}],
            }],
            "fallback": [],
            "units": [unit("contract", "web-contract"), unit("unit", "web")],
            "suites": {"selected": 2, "total": 4},
            "problems": [],
        })
    );
    assert_eq!(status(), before);

    // the browser needs its projects
    edit(&project, "e2e/tests/greeting.spec.ts", "world", "World");
    let plan = plan(&project);
    let units = plan["units"].as_array().unwrap().iter();
    let mut units = units.filter(|unit| unit["package"] == "@example/e2e");
    let report = &units.next().unwrap()["reports"][0];
    assert_eq!(report["projects"], json!(["desktop", "phone"]));
}

// [test:run-plan/fr-002#1]
mod the_task_of_a_report {
    use super::*;

    const WEB: &str = "root = \"apps/web\"\ntask = \"test:unit\"";

    #[test]
    fn is_the_only_script_if_nobody_names_it() {
        let project = changed();
        let e2e = "root = \"e2e\"\ntask = \"test:e2e\"";
        edit(&project, "specknit.toml", e2e, "root = \"e2e\"");
        // a changed setting needs everything
        let plan = plan(&project);
        assert_eq!(plan["scope"], "full");
        assert!(units(&plan).contains(&"example-e2e-test-e2e"), "{plan:#}");
    }

    #[test]
    fn has_to_be_named_if_there_are_several() {
        let project = changed();
        edit(&project, "specknit.toml", WEB, "root = \"apps/web\"");
        let problem = "@example/web has several scripts for its tests; name the one that writes \
                       the source `web` as `task` in verify.reports";
        assert_unresolved(&project, problem);
        let text = project.run(&["tests", "--base", "main"]);
        assert!(text.assert_code(0).stdout().contains(problem), "{text}");
    }

    #[test]
    fn has_to_exist() {
        let project = changed();
        edit(
            &project,
            "specknit.toml",
            WEB,
            "root = \"apps/web\"\ntask = \"unit\"",
        );
        assert_unresolved(
            &project,
            "@example/web has no script `unit`, which is the task of the source `web`",
        );
        // what is not a name could be an option
        edit(&project, "specknit.toml", "\"unit\"", "\"--version\"");
        let result = project.run(&["tests", "--base", "main"]);
        let error = result.assert_code(2).stderr();
        assert!(error.contains("the task `--version`"), "{error}");
    }

    #[test]
    fn needs_the_package_that_the_report_is_about() {
        let project = changed();
        edit(&project, "specknit.toml", WEB, "");
        assert_unresolved(&project, "the source `web` is about no single package");
    }

    #[test]
    fn can_write_several_reports() {
        let project = changed();
        edit(&project, "specknit.toml", "test:contract", "test:unit");
        let plan = plan(&project);
        let mut found = plan["units"].as_array().unwrap().iter();
        let unit = found.find(|unit| unit["package"] == "@example/web");
        let reports = &unit.unwrap()["reports"];
        assert_eq!(field(reports, "source"), ["web", "web-contract"]);
        assert_eq!(units(&plan).len(), 3);
    }

    #[test]
    fn is_shown_when_it_changes() {
        let project = changed();
        edit(&project, "specknit.toml", "test:contract", "test:unit");
        let result = project.run(&["policy", "diff", "--base", "main", "--json"]);
        let report = result.json();
        assert_eq!(report["weakened"], json!([]), "{report:#}");
        let codes = field(&report["changed"], "code");
        assert!(codes.contains(&"verify.reports.task"), "{report:#}");
    }
}

// [test:run-plan/fr-003#1]
mod the_command_of_a_unit {
    use super::*;

    const GREETING: &str = "example-greeting-test-unit";

    #[test]
    fn leaves_the_prerequisites_to_turborepo() {
        let project = changed();
        let turbo = "pnpm exec turbo run test:unit";
        let filter = "--filter=@example/greeting";
        project.write("turbo.jsonc", "");
        // a result from the cache is as old as its run
        edit(&project, "turbo.json", "\"cache\": false,", "// none\n");
        let forced = format!("{turbo} --force {filter}");
        assert_eq!(command(&plan(&project), GREETING), forced);
        // the package says more than the root
        let own = "{\"extends\": [\"//\"], \"tasks\": {\"test:unit\": {\"cache\": false}}}";
        project.write("packages/greeting/turbo.json", own);
        assert_eq!(
            command(&plan(&project), GREETING),
            format!("{turbo} {filter}")
        );

        project.write("turbo.json", "{");
        let result = project.run(&["tests", "--base", "main"]);
        assert!(result.assert_code(2).stderr().contains("turbo.json"));
    }

    #[test]
    fn is_the_script_if_turborepo_does_not_know_it() {
        let project = changed();
        edit(&project, "turbo.json", "\"test:unit\"", "\"other\"");
        let script = "pnpm --filter=@example/greeting --fail-if-no-match run test:unit";
        assert_eq!(command(&plan(&project), GREETING), script);
    }

    #[test]
    fn can_be_one_of_the_root() {
        let project = changed();
        let tooling = "\n[[verify.reports]]\nrunner = \"specknit\"\nsource = \"tooling\"\ntask = \"test:tooling\"\n";
        project.write("specknit.toml", project.read("specknit.toml") + tooling);
        assert_unresolved(
            &project,
            "the package in the root has no script `test:tooling`",
        );
        let scripts = "\"scripts\": {";
        let more = "\"scripts\": {\"test:tooling\": \"vitest run\",";
        edit(&project, "package.json", scripts, more);
        let unit = "root-test-tooling";
        assert_eq!(command(&plan(&project), unit), "pnpm run test:tooling");
        let tasks = "\"tasks\": {";
        let more = "\"tasks\": {\"//#test:tooling\": {\"cache\": false},";
        edit(&project, "turbo.json", tasks, more);
        let turbo = "pnpm exec turbo run test:tooling --filter=//";
        assert_eq!(command(&plan(&project), unit), turbo);

        // the gate asks for this report whatever is affected
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        edit(&project, ESCAPING, "plain text", "text");
        let plan = plan(&project);
        assert_eq!(plan["scope"], "affected");
        assert!(units(&plan).contains(&unit), "{plan:#}");
    }

    #[test]
    fn runs_one_shard() {
        let project = changed();
        let e2e = "task = \"test:e2e\"";
        edit(
            &project,
            "specknit.toml",
            e2e,
            "task = \"test:e2e\"\nshards = 2",
        );
        let first = plan(&project);
        let turbo = "pnpm exec turbo run test:e2e --filter=@example/e2e -- --shard=2/2";
        assert_eq!(command(&first, "example-e2e-test-e2e-2-of-2"), turbo);
        let found = first["units"].as_array().unwrap().iter();
        let shards = found.map(|unit| &unit["shard"]);
        let shards: Vec<&Value> = shards.filter(|shard| !shard.is_null()).collect();
        assert_eq!(
            shards,
            [
                &json!({"index": 1, "total": 2}),
                &json!({"index": 2, "total": 2})
            ]
        );
        assert_eq!(first["suites"]["total"], 5);
        edit(&project, "turbo.json", "\"test:e2e\"", "\"other\"");
        assert_eq!(
            command(&plan(&project), "example-e2e-test-e2e-1-of-2"),
            "pnpm --filter=@example/e2e --fail-if-no-match run test:e2e --shard=1/2"
        );
        // one command cannot be divided in two ways
        edit(&project, "specknit.toml", "test:contract", "test:unit");
        edit(
            &project,
            "specknit.toml",
            "source = \"web-contract\"",
            "source = \"web-contract\"\nshards = 3",
        );
        assert_unresolved(&project, "writes reports with different `shards`");
    }

    #[test]
    fn has_no_name_that_means_something_else() {
        for name in ["@example/web...", "!@example/web", "a b", "$(id)", "--help"] {
            let project = changed();
            let quoted = format!("\"name\": \"{name}\"");
            edit(
                &project,
                "apps/web/package.json",
                "\"name\": \"@example/web\"",
                &quoted,
            );
            assert_unresolved(&project, "can mean something else");
        }
    }
}

/// Keep the reports that the units write.
fn only_planned(project: &Sandbox, plan: &Value) {
    let units = plan["units"].as_array().unwrap().iter();
    let reports = units.flat_map(|unit| field(&unit["reports"], "source"));
    let planned: BTreeSet<&str> = reports.collect();
    for package in common::workspace::PACKAGES {
        if planned.contains(package) {
            result(project, package, "passed");
        } else {
            remove(project, &format!(".specknit/results/{package}.json"));
        }
    }
}

fn remove(project: &Sandbox, file: &str) {
    fs::remove_file(project.path().join(file)).unwrap();
}

// [test:run-plan/fr-004#1]
mod the_reports_of_the_units {
    use super::*;

    #[track_caller]
    fn assert_enough(change: impl Fn(&Sandbox), expected: &[&str]) {
        let project = workspace();
        change(&project);
        let plan = plan(&project);
        let names: Vec<String> = expected
            .iter()
            .map(|name| format!("x-{name}-test"))
            .collect();
        assert_eq!(units(&plan), names);
        only_planned(&project, &plan);
        let report = affected(&project);
        let reports = |report: &Value| {
            let codes = field(&report["findings"], "code").into_iter();
            codes.filter(|code| code.starts_with("reports.")).count()
        };
        assert_eq!(reports(&report), 0, "{report:#}");
        // both have the same selection
        let ids = field(&plan["requirements"], "id");
        let mut evaluated = field(&report["requirements"], "id");
        evaluated.sort_unstable();
        assert_eq!(ids, evaluated);
        // without the job of one of them there is no verdict
        for name in expected
            .iter()
            .filter(|name| evaluated.contains(&id(name).as_str()))
        {
            let file = format!(".specknit/results/{name}.json");
            let text = project.read(&file);
            remove(&project, &file);
            let report = affected(&project);
            assert_eq!(report["verdict"], "error", "{name}: {report:#}");
            project.write(&file, text);
        }
    }

    #[test]
    fn are_those_that_the_gate_needs() {
        // one package
        assert_enough(
            |p| edit(p, &code_file("lone"), "=> 1", "=> 2 - 1"),
            &["gift", "lone"],
        );
        // both that use a helper
        assert_enough(
            |p| edit(p, HELPER, "toBe(1)", "toBe(2 - 1)"),
            &["cart", "shop"],
        );
        // both sides of a renamed file
        assert_enough(
            |p| {
                p.write("packages/testing/src/check.ts", p.read(HELPER));
                remove(p, HELPER);
                edit(p, "packages/testing/src/index.ts", "./expect", "./check");
            },
            &["cart", "shop"],
        );
        // a deleted file with nothing in its place
        assert_enough(|p| remove(p, HELPER), &["cart", "shop"]);
        // a requirement that another one relies on
        assert_enough(
            |p| edit(p, &spec("lone"), "MUST", "really MUST"),
            &["gift", "lone"],
        );
        assert_enough(
            |p| {
                edit(
                    p,
                    &test_file("shop"),
                    "import { test",
                    "// More\nimport { test",
                )
            },
            &["shop"],
        );
    }

    #[test]
    fn are_complete_with_all_shards() {
        let project = changed();
        edit(
            &project,
            "specknit.toml",
            "source = \"web\"",
            "source = \"web\"\nshards = 2",
        );
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        edit(&project, ESCAPING, "plain text", "text");
        assert_eq!(plan(&project)["scope"], "affected");
        common::example::vitest(
            &project,
            "apps/web",
            "passed",
            common::example::after_the_sources(),
        );
        let file = ".specknit/results/web.json";
        let mut report: Value = serde_json::from_str(&project.read(file)).unwrap();
        report["shard"] = json!({"index": 1, "total": 2});
        project.write(file, report.to_string());
        let result = affected(&project);
        assert_eq!(result["verdict"], "error");
        let missing = "no report of shard 2";
        assert!(
            result["findings"].to_string().contains(missing),
            "{result:#}"
        );
    }
}

// [test:run-plan/fr-005#1]
mod without_bounds {
    use super::*;

    #[test]
    fn every_suite_runs() {
        let project = repository();
        let lock = project.read(LOCK) + "\n";
        project.write(LOCK, lock);
        // one whose tests nobody expects
        let script = "{\"name\": \"@example/free\", \"scripts\": {\"test\": \"node --test\"}}";
        project.write("packages/free/package.json", script);
        let plan = plan(&project);
        assert_eq!(
            (&plan["state"], &plan["scope"]),
            (&json!("ready"), &json!("full"))
        );
        assert_eq!(
            plan["fallback"],
            json!(["pnpm-lock.yaml changed and is in no package"])
        );
        assert_eq!(
            units(&plan),
            [
                "example-web-test-contract",
                "example-web-test-unit",
                "example-e2e-test-e2e",
                "example-free-test",
                "example-greeting-test-unit",
            ]
        );
        assert_eq!(plan["suites"], json!({"selected": 5, "total": 5}));
    }

    #[test]
    fn a_plan_that_cannot_be_made_is_not_an_empty_one() {
        let project = changed();
        let result = project.run(&["tests", "--base", "gone", "--json"]);
        assert_eq!(result.assert_code(2).stdout(), "");
        // the gate goes on without the base, and evaluates everything
        let report = common::workspace::gate(&project, &["--base", "gone"]);
        assert_eq!(report["scope"]["effective"], "full");

        remove(&project, "pnpm-workspace.yaml");
        assert_unresolved(&project, "the project is no pnpm workspace");
    }

    #[test]
    fn a_tested_package_needs_a_script() {
        let project = changed();
        let settings = project.read("specknit.toml");
        let (_, others) = settings.split_once("[[verify.reports]]").unwrap();
        let entries = others.split("[[verify.reports]]");
        let others: Vec<&str> = entries
            .filter(|entry| !entry.contains("apps/web"))
            .collect();
        project.write(
            "specknit.toml",
            format!("[[verify.reports]]{}", others.join("[[verify.reports]]")),
        );
        edit(&project, "apps/web/package.json", "test:", "check:");
        let problem = "@example/web has tests for requirements and no script `test`; add an entry \
                       with `root = \"apps/web\"` and `task` to verify.reports";
        assert_unresolved(&project, problem);
    }

    #[test]
    fn nothing_runs_only_if_nothing_is_affected() {
        let project = workspace();
        project.write("README.md", "# Another shop\n");
        let first = plan(&project);
        assert_eq!(
            (&first["state"], &first["scope"]),
            (&json!("nothing"), &json!("no_impact"))
        );
        assert_eq!(first["suites"], json!({"selected": 0, "total": 4}));

        // a package without a requirement and without tests
        let manifest = "packages/free/package.json";
        project.write(manifest, "{\"name\": \"@x/free\"}");
        let untested = plan(&project);
        assert_eq!(
            (&untested["state"], &untested["scope"]),
            (&json!("nothing"), &json!("no_impact")),
            "{untested:#}"
        );
        assert_eq!(untested["problems"], json!([]));

        // the same one with tests of its own
        let script = "{\"name\": \"@x/free\", \"scripts\": {\"test\": \"node --test\"}}";
        project.write(manifest, script);
        let second = plan(&project);
        assert_eq!(
            (&second["state"], &second["scope"]),
            (&json!("ready"), &json!("no_impact"))
        );
        assert_eq!(units(&second), ["x-free-test"]);

        // the gate calls it the same
        let project = workspace();
        fs::remove_dir_all(project.path().join("specs/001-shop")).unwrap();
        for file in [code_file("shop"), test_file("shop")] {
            let text = project.read(&file);
            let kept = text.lines().filter(|line| !line.contains("shop/fr-001"));
            let kept: Vec<&str> = kept.collect();
            project.write(&file, kept.join("\n"));
        }
        let third = plan(&project);
        assert_eq!(affected(&project)["evaluation"], "only_removed");
        assert_eq!(third["scope"], "only_removed", "{third:#}");
        assert_eq!(units(&third), ["x-shop-test"]);
    }
}

// [test:run-plan/fr-006#1]
#[test]
fn a_summary_says_how_much_was_evaluated() {
    let published = |project: &Sandbox, options: &[&str], code| {
        let args = [&["gate", "--github-actions"], options].concat();
        let env = [
            ("GITHUB_STEP_SUMMARY", ".git/summary"),
            ("GITHUB_OUTPUT", ".git/outputs"),
        ];
        project.run_with_env(&args, &env).assert_code(code);
        let texts = ["summary", "outputs"].map(|file| project.read(format!(".git/{file}")));
        remove(project, ".git/summary");
        remove(project, ".git/outputs");
        texts
    };
    let project = workspace();
    edit(&project, &code_file("lone"), "=> 1", "=> 2 - 1");
    let [summary, outputs] = published(&project, &["--base", "main"], 0);
    assert!(
        summary.contains("gate: clean in the affected part\n"),
        "{summary}"
    );
    let others = "nothing is known about the other 2 requirements";
    assert!(summary.contains(others), "{summary}");
    assert!(outputs.ends_with("scope=affected\n"), "{outputs}");

    let [summary, outputs] = published(&project, &[], 0);
    assert!(summary.contains("specknit gate: clean\n"), "{summary}");
    assert!(outputs.ends_with("scope=full\n"), "{outputs}");

    edit(&project, LOCK, "9", "10");
    let [summary, outputs] = published(&project, &["--base", "main"], 0);
    let why = "everything was evaluated, because pnpm-lock.yaml changed and is in no package";
    assert!(summary.contains(why), "{summary}");
    assert!(outputs.ends_with("scope=full\n"), "{outputs}");

    // the failure of another package is not evaluated, and nobody says it passed
    let project = workspace();
    edit(&project, &code_file("lone"), "=> 1", "=> 2 - 1");
    result(&project, "shop", "failed");
    let [summary, _] = published(&project, &["--base", "main"], 0);
    assert!(summary.contains(others), "{summary}");
    published(&project, &[], 1);
}
