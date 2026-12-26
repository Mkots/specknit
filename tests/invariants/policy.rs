//! A weakened policy is noticed.

use std::sync::LazyLock;

use minisign::{KeyAlgorithm, KeyPair};
use specknit::approval::approve;
use specknit::config::{Config, Profile};
use specknit::project::Project;
use specknit::runners::RUNNERS;

use crate::common::Sandbox;
use crate::common::example::{commit, edit, git};
use crate::common::workspace::{PACKAGES, gate, result, spec, workspace};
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
