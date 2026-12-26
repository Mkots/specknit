//! A weakened policy is noticed.

use std::sync::LazyLock;

use minisign::{KeyAlgorithm, KeyPair};
use specknit::runners::RUNNERS;
use specknit::testing::Project;
use specknit::testing::approval::approve;
use specknit::testing::config::{Config, Profile};

use crate::common::Sandbox;
use crate::common::example::{commit, edit, git};
use crate::common::report::Report;
use crate::common::workspace::{PACKAGES, gate, result, spec, test_file, workspace};
use crate::support::codes;

const PASSWORD: &str = "correct horse";
const CONFIG: &str = "specknit.toml";
const TRUSTED: [&str; 2] = ["--trusted-base", "main"];

/// The key as it is stored.
static ADA: LazyLock<KeyPair> = LazyLock::new(key);

fn key() -> KeyPair {
    let password = Some(PASSWORD.to_string());
    KeyPair::generate_encrypted_keypair(KeyAlgorithm::Ed25519, password).unwrap()
}

/// Sign a file by the policy that the project has now.
fn sign(project: &Sandbox, pair: &KeyPair, file: &str) {
    let dir = tempfile::tempdir().unwrap();
    let secret = dir.path().join("minisign.key");
    std::fs::write(&secret, pair.sk.to_box(None).unwrap().into_string()).unwrap();
    let files = [project.path().join(file)];
    let project = Project::at(project.path());
    let config = Config::load(&project, Profile::Local, RUNNERS).unwrap();
    let policy = config.approvals.as_ref();
    approve(&project, policy, &files, &secret, |_| {
        Ok(PASSWORD.to_string())
    })
    .unwrap();
}

/// `main` demands the approval of Ada for a requirement, and has it.
fn protected() -> Sandbox {
    let project = workspace();
    let policy = format!(
        "\n[approvals]\nenabled = true\nproject = \"example\"\n\n\
         [approvals.keys]\nada = \"{}\"\n\n\
         [[approvals.rules]]\npaths = [\"{}\"]\nsigners = [\"ada\"]\n",
        ADA.pk.to_base64(),
        spec("lone")
    );
    project.write(CONFIG, project.read(CONFIG) + &policy);
    sign(&project, &ADA, &spec("lone"));
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    project
}

#[test]
fn a_branch_cannot_allow_itself_what_the_base_forbids() {
    type Attack = (&'static str, fn(&Sandbox));
    let attacks: [Attack; 5] = [
        ("no policy", |project| {
            let config = project.read(CONFIG);
            let (rest, _) = config.split_once("\n[approvals]").unwrap();
            project.write(CONFIG, rest);
        }),
        ("a policy that is off", |project| {
            edit(project, CONFIG, "enabled = true", "enabled = false");
        }),
        ("a rule for something else", |project| {
            edit(project, CONFIG, &spec("lone"), &spec("cart"));
            sign(project, &ADA, &spec("cart"));
        }),
        ("another key with the same name", |project| {
            let mallory = key();
            let (old, new) = (ADA.pk.to_base64(), mallory.pk.to_base64());
            edit(project, CONFIG, &old, &new);
            sign(project, &mallory, &spec("lone"));
        }),
        ("another project", |project| {
            edit(project, CONFIG, "\"example\"", "\"other\"");
            sign(project, &ADA, &spec("lone"));
        }),
    ];
    let project = protected();
    assert_eq!(gate(&project, &TRUSTED)["verdict"], "pass");
    for (name, attack) in attacks {
        git(&project, &["reset", "--quiet", "--hard", "main"]);
        // An addition below the requirement, which changes nothing else.
        let text = project.read(spec("lone")) + "\n## Notes\n\nNobody approved this.\n";
        project.write(spec("lone"), text);
        assert_eq!(codes(&gate(&project, &[])), ["approval.missing"]);
        attack(&project);
        // They are newer than the files again.
        PACKAGES
            .iter()
            .for_each(|package| result(&project, package, "passed"));
        for change in ["uncommitted", "committed"] {
            if change == "committed" {
                commit(&project);
            }
            // The policy of the branch has nothing against it.
            assert_eq!(gate(&project, &[])["verdict"], "pass", "{name}");
            let report = gate(&project, &TRUSTED);
            assert_eq!(report["verdict"], "fail", "{name}, {change}");
            let found = codes(&report);
            assert!(found.contains(&"approval.missing"), "{name}: {found:?}");
            let check = [&["check"][..], &TRUSTED].concat();
            project.run(&check).assert_code(1);
        }
    }
}

#[test]
fn a_base_that_is_not_there_is_no_permission() {
    let project = protected();
    let report = gate(&project, &["--trusted-base", "gone"]);
    assert_eq!(report["verdict"], "error");
    assert_eq!(codes(&report), ["approval.unusable"]);
}

/// `main` demands an approval for weaker checks, and has reports of a nightly
/// run.
fn demanding() -> Sandbox {
    let project = workspace();
    let policy = format!("\n[policy]\nrequire_approved_policy = true\n{NIGHTLY}");
    project.write(CONFIG, project.read(CONFIG) + &policy);
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    results(&project);
    project
}

const REVIEWS: &str = "specs/001-lone/reviews.json";
const NIGHTLY: &str = "\n[[verify.reports]]\nrunner = \"specknit\"\nsource = \"nightly\"\n\
                       root = \"packages/lone\"\n";

fn remove(project: &Sandbox, file: &str) {
    std::fs::remove_file(project.path().join(file)).unwrap();
}

/// Results that are newer than the files.
fn results(project: &Sandbox) {
    PACKAGES
        .iter()
        .for_each(|package| result(project, package, "passed"));
    Report::new("vitest", "nightly", "packages/lone")
        .test(project, "lone.test.ts", "lone", "passed")
        .write(project);
}

#[test]
fn a_defect_cannot_be_hidden_by_weaker_checks() {
    type Step = fn(&Sandbox);
    let stale: Step = |project| {
        edit(project, &test_file("lone"), "toBe(1)", "toBeTruthy()");
        results(project);
    };
    let no_nightly_run: Step = |project| remove(project, ".specknit/results/nightly.json");
    // A stale review counts under any setting, so it has to go as well.
    let no_review_needed: Step = |project| {
        edit(project, CONFIG, "require_current_review = true\n", "");
        remove(project, REVIEWS);
    };
    let attacks: [(&str, Step, &str, Step); 4] = [
        ("a weaker setting", stale, "review.stale", no_review_needed),
        (
            "a weaker setting without the rule against it",
            stale,
            "review.stale",
            |project| {
                edit(project, CONFIG, "require_current_review = true\n", "");
                remove(project, REVIEWS);
                edit(project, CONFIG, "require_approved_policy = true\n", "");
            },
        ),
        (
            "a removed scenario with its review",
            stale,
            "review.stale",
            |project| {
                remove(project, "specs/001-lone/scenarios.md");
                // An accepted edge case without a scenario is a defect of its own.
                remove(project, "specs/001-lone/edges.md");
                remove(project, REVIEWS);
            },
        ),
        (
            "a removed source of results",
            no_nightly_run,
            "reports.unusable",
            |project| edit(project, CONFIG, NIGHTLY, ""),
        ),
    ];
    let project = demanding();
    assert_eq!(gate(&project, &TRUSTED)["verdict"], "pass");
    for (name, defect, code, hide) in attacks {
        git(&project, &["reset", "--quiet", "--hard", "main"]);
        results(&project);
        defect(&project);
        assert_eq!(codes(&gate(&project, &[])), [code], "{name}");
        hide(&project);
        for change in ["uncommitted", "committed"] {
            if change == "committed" {
                commit(&project);
            }
            // The settings of the branch have nothing against it.
            let own = gate(&project, &[]);
            assert_eq!(own["verdict"], "pass", "{name}: {:?}", codes(&own));
            let report = gate(&project, &TRUSTED);
            assert_eq!(report["verdict"], "fail", "{name}, {change}");
            let found = codes(&report);
            assert!(found.contains(&"policy.weakened"), "{name}: {found:?}");
        }
    }
}

#[test]
fn a_failed_test_cannot_be_hidden_by_another_report() {
    const FORGED: &str = "results = \"PLACE\"\n";
    let project = demanding();
    for (place, is_tracked) in [
        ("config/forged.json", true),
        (".specknit/forged.json", false),
    ] {
        git(&project, &["reset", "--quiet", "--hard", "main"]);
        results(&project);
        project.write(place, project.read(".specknit/results/lone.json"));
        result(&project, "lone", "failed");
        assert_eq!(gate(&project, &TRUSTED)["verdict"], "fail");

        let source = "source = \"lone\"\n";
        let moved = source.to_string() + &FORGED.replace("PLACE", place);
        edit(&project, CONFIG, source, &moved);
        commit(&project);
        let own = gate(&project, &[]);
        let expected = if is_tracked { "error" } else { "pass" };
        assert_eq!(own["verdict"], expected, "{place}: {:?}", codes(&own));
        for options in [&TRUSTED[..], &[&["--base", "main"], &TRUSTED[..]].concat()] {
            let report = gate(&project, options);
            assert_ne!(report["verdict"], "pass", "{place}");
            let found = codes(&report);
            assert!(found.contains(&"policy.weakened"), "{place}: {found:?}");
            assert_eq!(found.contains(&"reports.unusable"), is_tracked, "{place}");
        }
    }
}

#[test]
fn a_new_signer_cannot_approve_the_rule_that_names_them() {
    let project = protected();
    let policy = "\n[policy]\nrequire_approved_policy = true\n";
    edit(
        &project,
        CONFIG,
        "\n[approvals]\n",
        &format!("{policy}\n[approvals]\n"),
    );
    let own = "paths = [\"";
    edit(&project, CONFIG, own, &format!("{own}{CONFIG}\", \""));
    sign(&project, &ADA, CONFIG);
    commit(&project);
    git(&project, &["branch", "--force", "main"]);
    PACKAGES
        .iter()
        .for_each(|package| result(&project, package, "passed"));
    assert_eq!(gate(&project, &TRUSTED)["verdict"], "pass");

    // A rule for more, with another signer, who signs it.
    let mallory = key();
    let named = format!(
        "[approvals.keys]\nmallory = \"{}\"\n",
        mallory.pk.to_base64()
    );
    edit(&project, CONFIG, "[approvals.keys]\n", &named);
    let rule =
        "\n[[approvals.rules]]\npaths = [\"*.toml\", \"specs/**\"]\nsigners = [\"mallory\"]\n";
    project.write(CONFIG, project.read(CONFIG) + rule);
    sign(&project, &mallory, CONFIG);
    let report = gate(&project, &TRUSTED);
    assert_eq!(report["verdict"], "fail");
    let found = codes(&report);
    for code in ["approval.missing", "policy.weakened"] {
        assert!(found.contains(&code), "{found:?}");
    }
}
