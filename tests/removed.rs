//! `require_removal_record`: a requirement that is gone needs a record of what
//! became of it.

mod common;

use std::fs;

use common::example::{commit, edit, git};
use common::shop::{codes, finding};
use common::workspace::{
    PACKAGES, affected, code_file, gate, id, result, spec, test_file, workspace,
};
use common::{Sandbox, field, tag};
use serde_json::{Value, json};

const CHANGES: &str = "specs/001-cart/changes.toml";
const BASES: [&str; 2] = ["--base", "--revision-base"];

/// Take the tags with a requirement of a package out of its code and its test.
fn untag(project: &Sandbox, package: &str) {
    for file in [code_file(package), test_file(package)] {
        let text = project.read(&file);
        let lines = text.lines().filter(|line| !line.contains("fr-001"));
        let text: String = lines.map(|line| format!("{line}\n")).collect();
        project.write(&file, text);
    }
    result(project, package, "passed");
}

/// Delete the feature of a package with everything that says so.
fn delete(project: &Sandbox, package: &str) {
    fs::remove_dir_all(project.path().join(format!("specs/001-{package}"))).unwrap();
    untag(project, package);
}

fn without_shop() -> Sandbox {
    let project = workspace();
    delete(&project, "shop");
    project
}

fn record(project: &Sandbox, kind: &str, from: &str, to: &[&str]) {
    let why = "reason = \"Nobody sells any more\"\ndecided_by = \"Ada\"";
    let text = format!("[[changes]]\ntype = \"{kind}\"\nfrom = [\"{from}\"]\nto = {to:?}\n{why}\n");
    project.write(CHANGES, text);
}

#[track_caller]
fn ci(project: &Sandbox, base: &str) -> Value {
    gate(project, &["--profile", "ci", base, "main"])
}

/// The codes of the warnings that are not about the age of a report.
fn warnings(report: &Value) -> Vec<&str> {
    let mut codes = field(&report["warnings"], "code");
    codes.retain(|code| *code != "reports.not_fingerprinted");
    codes
}

/// Verdict and codes in CI with each kind of base, which have to agree.
#[track_caller]
fn assert_ci(project: &Sandbox, verdict: &str, expected: &[&str]) {
    for base in BASES {
        let report = ci(project, base);
        assert_eq!(codes(&report), expected, "{base}");
        assert_eq!(report["verdict"], verdict, "{base}");
    }
}

// [test:lifecycle/fr-009#1]
mod a_removed_requirement {
    use super::*;

    #[test]
    fn fails_in_ci_and_warns_elsewhere() {
        let project = without_shop();
        assert_ci(&project, "fail", &["removed.unrecorded"]);
        let report = ci(&project, "--revision-base");
        let found = finding(&report, "removed.unrecorded");
        assert_eq!(found["requirement"], id("shop"));
        assert_eq!(found["file"], spec("shop"));
        for base in BASES {
            let report = gate(&project, &[base, "main"]);
            assert_eq!(report["verdict"], "pass");
            assert_eq!(warnings(&report), ["removed.unrecorded"]);
            project.run(&["gate", base, "main"]).assert_code(0);
        }
        // committed, it is the same
        commit(&project);
        result(&project, "shop", "passed");
        assert_ci(&project, "fail", &["removed.unrecorded"]);
    }

    #[test]
    fn passes_with_a_record() {
        let project = without_shop();
        let shop = id("shop");
        record(&project, "withdrawn", &shop, &[]);
        assert_ci(&project, "pass", &[]);
        // It is still in force.
        record(&project, "deprecated", &shop, &[]);
        assert_ci(&project, "fail", &["removed.unrecorded"]);
        record(&project, "withdrawn", &id("lone"), &[]);
        assert_ci(&project, "fail", &["removed.unrecorded"]);
    }

    #[test]
    fn needs_a_record_about_this_revision() {
        let project = workspace();
        for file in [spec("shop"), code_file("shop"), test_file("shop")] {
            edit(&project, &file, "shop/fr-001#1", "shop/fr-001#2");
        }
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        delete(&project, "shop");
        record(&project, "withdrawn", "req:shop/fr-001#1", &[]);
        let report = ci(&project, "--base");
        assert_eq!(codes(&report), ["removed.unrecorded"]);
        let note = &finding(&report, "removed.unrecorded")["notes"][0];
        assert_eq!(*note, format!("{CHANGES}:2 is about req:shop/fr-001#1"));
        // the branch raised it before
        record(&project, "withdrawn", "req:shop/fr-001#3", &[]);
        assert_ci(&project, "pass", &[]);
    }

    #[test]
    fn is_also_one_with_another_id() {
        let project = workspace();
        for file in [spec("shop"), code_file("shop"), test_file("shop")] {
            edit(&project, &file, "shop/fr-001", "shop/fr-002");
        }
        for file in ["scenarios.md", "edges.md", "reviews.json"] {
            fs::remove_file(project.path().join(format!("specs/001-shop/{file}"))).unwrap();
        }
        result(&project, "shop", "passed");
        assert_ci(&project, "fail", &["removed.unrecorded"]);
        let (old, new) = (id("shop"), "req:shop/fr-002#1");
        record(&project, "moved", &old, &["req:shop/fr-003#1"]);
        assert_ci(&project, "fail", &["removed.no_successor"]);
        let report = ci(&project, "--base");
        let found = finding(&report, "removed.no_successor");
        assert_eq!(
            (&found["file"], &found["line"]),
            (&json!(CHANGES), &json!(2))
        );
        record(&project, "moved", &old, &[new]);
        assert_ci(&project, "pass", &[]);

        // A new revision or another file is no removal.
        let project = workspace();
        let text = project.read(spec("shop"));
        fs::remove_file(project.path().join(spec("shop"))).unwrap();
        project.write("docs/shop.md", text.replace("fr-001#1", "fr-001#2"));
        let report = gate(&project, &["--revision-base", "main"]);
        assert_eq!(report["removed"], json!([]));
    }

    #[test]
    fn can_be_split() {
        let project = workspace();
        let both = "`req:shop/fr-002#1`\n\nIt MUST sell.\n\nNeeds: impl, test\n\n\
                    #### FR-003: Give\n\n`req:shop/fr-003#1`\n\nIt MUST give.\n\nNeeds: impl, test\n";
        delete(&project, "shop");
        project.write(
            spec("shop"),
            format!("# Feature Specification: shop\n\n#### FR-002: Sell\n\n{both}"),
        );
        for number in ["002", "003"] {
            let code = tag(&format!("impl:shop/fr-{number}#1")) + "export {};\n";
            project.write(format!("packages/shop/{number}.ts"), code);
        }
        let test = test_file("shop");
        let tags = ["002", "003"].map(|number| tag(&format!("test:shop/fr-{number}#1")));
        edit(
            &project,
            &test,
            "test('shop'",
            &(tags.concat() + "test('shop'"),
        );
        result(&project, "shop", "passed");
        assert_ci(&project, "fail", &["removed.unrecorded"]);
        let parts = ["req:shop/fr-002#1", "req:shop/fr-003#1"];
        record(&project, "split", &id("shop"), &parts);
        assert_ci(&project, "pass", &[]);
    }

    #[test]
    fn can_be_the_last_one() {
        let project = workspace();
        PACKAGES
            .iter()
            .for_each(|package| delete(&project, package));
        for base in BASES {
            let report = ci(&project, base);
            assert_eq!(report["evaluation"], "no_requirements");
            assert_eq!(report["verdict"], "fail");
            assert_eq!(codes(&report), ["removed.unrecorded"; 4]);
        }
    }

    #[test]
    fn has_to_be_in_the_base() {
        let project = workspace();
        let text = "# More\n\n`req:more#1`\n\nText.\n\nNeeds: impl\n";
        project.write("docs/more.md", text);
        project.write("packages/lone/more.ts", tag("impl:more#1"));
        commit(&project);
        fs::remove_file(project.path().join("docs/more.md")).unwrap();
        fs::remove_file(project.path().join("packages/lone/more.ts")).unwrap();
        commit(&project);
        result(&project, "lone", "passed");
        for base in BASES {
            let report = ci(&project, base);
            assert_eq!(report["verdict"], "pass");
            assert_eq!(report["removed"], json!([]));
        }
        // a change of a document
        project.write("README.md", "# Another shop\n");
        let report = ci(&project, "--base");
        assert_eq!(report["evaluation"], "no_impact");
        assert_eq!(report["verdict"], "pass");
    }
}

// [test:lifecycle/fr-010#1]
mod the_rule {
    use super::*;

    fn configured(policy: &str) -> Sandbox {
        let project = without_shop();
        let config = project.read("specknit.toml");
        project.write("specknit.toml", format!("{policy}\n{config}"));
        // `specknit.toml` is newer than the reports otherwise.
        PACKAGES
            .iter()
            .for_each(|package| result(&project, package, "passed"));
        project
    }

    #[test]
    fn can_be_weaker() {
        let project = configured("policy.require_removal_record = false");
        let report = ci(&project, "--revision-base");
        assert_eq!(report["verdict"], "pass");
        assert_eq!(warnings(&report), Vec::<&str>::new());
        assert!(report["removed"].is_null());
        let diff = project.run(&["policy", "diff", "--base", "main"]);
        let line = "policy.require_removal_record";
        let (weakened, _) = diff
            .stdout()
            .split_once("CHANGED")
            .unwrap_or((diff.stdout(), ""));
        assert!(
            weakened.contains("POLICY WEAKENED") && weakened.contains(line),
            "{diff}"
        );

        let project = configured("policy.require_removal_record = \"warning\"");
        let report = ci(&project, "--revision-base");
        assert_eq!(report["verdict"], "pass");
        assert_eq!(warnings(&report), ["removed.unrecorded"]);
    }

    #[test]
    fn needs_a_base_if_the_project_chose_it() {
        let line =
            "\nRemoved requirements were not looked for, because there is no --revision-base\n";
        let run = |policy: &str, profile: &str, code: i32| {
            let project = configured(policy);
            let text = project.run(&["--profile", profile, "gate"]);
            assert!(text.assert_code(code).stdout().contains(line), "{text}");
            gate(&project, &["--profile", profile])
        };
        let report = run("", "ci", 0);
        assert_eq!(warnings(&report), Vec::<&str>::new());
        assert!(report["removed"].is_null());
        let chosen = "policy.require_removal_record = true";
        assert_eq!(codes(&run(chosen, "ci", 2)), ["removed.no_base"]);
        assert_eq!(codes(&run(chosen, "local", 0)), Vec::<&str>::new());

        // the same for a base that is not there
        let unusable = |policy: &str| {
            let project = configured(policy);
            gate(&project, &["--profile", "ci", "--revision-base", "gone"])
        };
        let report = unusable("");
        assert_eq!(report["verdict"], "pass");
        assert_eq!(warnings(&report), ["revision.unusable"]);
        let report = unusable(chosen);
        assert_eq!(report["verdict"], "error");
        assert_eq!(codes(&report), ["removed.unusable"]);
    }

    #[test]
    fn needs_records_that_can_be_read() {
        let project = without_shop();
        project.write(CHANGES, "[[changes]]\ntype = \"gone\"\n");
        for profile in ["local", "ci"] {
            let report = gate(&project, &["--profile", profile, "--base", "main"]);
            assert_eq!(report["verdict"], "error");
            assert_eq!(codes(&report), ["removed.unusable"]);
            assert!(report["removed"].is_null());
            let found = finding(&report, "removed.unusable");
            let message = found["message"].as_str().unwrap();
            assert!(message.contains(&format!("{CHANGES}:2: ")), "{message}");
        }
    }
}

// [test:lifecycle/fr-011#1]
#[test]
fn every_report_shows_what_was_removed() {
    let project = without_shop();
    let published = |code: i32| {
        let args = [
            "--profile",
            "ci",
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
        let _ = fs::remove_file(project.path().join(".git/summary"));
        let _ = fs::remove_file(project.path().join(".git/outputs"));
        let result = project.run_with_env(&args, &env);
        let text = result.assert_code(code).stdout().to_string();
        let [summary, outputs, html] =
            ["summary", "outputs", "gate.html"].map(|file| project.read(format!(".git/{file}")));
        (text, summary, outputs, html)
    };
    let (text, summary, _, html) = published(1);
    let shop = id("shop");
    assert!(
        text.starts_with("FAIL  policy basic not satisfied\n"),
        "{text}"
    );
    assert!(
        text.contains(&format!(
            "\nRemoved requirements\n  {shop}  has no record\n"
        )),
        "{text}"
    );
    assert!(text.contains(&format!("\n{shop}  removed\n")), "{text}");
    assert!(summary.contains("has no record"), "{summary}");
    assert!(html.contains("<h2>Removed requirements</h2>"), "{html}");

    record(&project, "withdrawn", &shop, &[]);
    let (text, summary, outputs, html) = published(0);
    assert!(
        text.starts_with(
            "ONLY REMOVED  nothing was held against the policy basic\naffected  0 of 3 "
        ),
        "{text}"
    );
    let shown = format!(
        "\nRemoved requirements\n  {shop}  {shop} was withdrawn  {CHANGES}:2\n      \
         because: Nobody sells any more (Ada)\n"
    );
    assert!(text.contains(&shown), "{text}");
    assert!(!text.contains("no_impact"), "{text}");
    assert!(
        summary.contains("specknit gate: only removed\n"),
        "{summary}"
    );
    assert!(summary.contains("Nobody sells any more"), "{summary}");
    assert!(
        outputs.ends_with("evaluation=only_removed\nscope=affected\n"),
        "{outputs}"
    );
    assert!(html.contains("Nobody sells any more"), "{html}");

    let report = affected(&project);
    assert_eq!(report["scope"]["no_impact"], false);
    let removed = &report["removed"][0];
    assert_eq!(
        (&removed["id"], &removed["file"]),
        (&json!(shop), &json!(spec("shop")))
    );
    assert_eq!(removed["record"]["type"], "withdrawn");
    assert_eq!(removed["record"]["file"], CHANGES);
}
