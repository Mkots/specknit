//! Approval of protected files with Minisign, and attempts to get around it.

mod common;

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::LazyLock;

use common::example::{commit, edit, git};
use common::{CliResult, Sandbox};
use minisign::{KeyAlgorithm, KeyPair};
use serde_json::Value;
use specknit::approval::{Approvals, approve};
use specknit::config::{Config, Profile};
use specknit::error::Result;
use specknit::project::Project;
use specknit::runners::RUNNERS;
use tempfile::TempDir;

const CONFIG: &str = "specknit.toml";
const SPEC: &str = "specs/001-auth/spec.md";
const OTHER: &str = "specs/002-pay/spec.md";
const TEXT: &str = "# Auth\n\nThe password MUST have 12 characters.\n";
const PASSWORD: &str = "correct horse";
const CHECK: [&str; 1] = ["check"];
const AGAINST_MAIN: [&str; 3] = ["check", "--trusted-base", "main"];

/// A key pair whose secret half is in a directory of its own.
struct Signer {
    dir: TempDir,
    public: String,
}

impl Signer {
    fn new(algorithm: KeyAlgorithm) -> Self {
        let pair = KeyPair::generate_encrypted_keypair(algorithm, Some(PASSWORD.to_string()));
        Self::of(&pair.unwrap())
    }

    fn of(pair: &KeyPair) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let key = pair.sk.to_box(None).unwrap().into_string();
        std::fs::write(dir.path().join("minisign.key"), key).unwrap();
        Self {
            dir,
            public: pair.pk.to_base64(),
        }
    }

    fn key(&self) -> PathBuf {
        self.dir.path().join("minisign.key")
    }

    fn approve(&self, project: &Sandbox, files: &[&str]) -> Result<Approvals> {
        approve_with(project, files, &self.key(), PASSWORD)
    }

    #[track_caller]
    fn approves(&self, project: &Sandbox, files: &[&str]) {
        self.approve(project, files).unwrap();
    }
}

/// `generate_encrypted_keypair` returns the key as it is stored.
static ADA: LazyLock<Signer> = LazyLock::new(|| Signer::new(KeyAlgorithm::Ed25519));
static BOB: LazyLock<Signer> = LazyLock::new(|| Signer::new(KeyAlgorithm::Ed25519));

fn approve_with(
    project: &Sandbox,
    files: &[&str],
    key: &std::path::Path,
    password: &str,
) -> Result<Approvals> {
    let sandbox = project.path();
    let project = Project::find_or_at(sandbox);
    let config = Config::load(&project, Profile::Local, RUNNERS)?;
    let files: Vec<_> = files.iter().map(|file| sandbox.join(file)).collect();
    let policy = config.approvals.as_ref();
    approve(&project, policy, &files, key, |_| Ok(password.to_string()))
}

/// Ada may approve specs and the settings, Bob the constitution.
fn policy() -> String {
    format!(
        r#"
[approvals]
enabled = true
project = "example"

[approvals.keys]
ada = "{}"
bob = "{}"

[[approvals.rules]]
paths = ["specs/*/spec.md"]
signers = ["ada"]

[[approvals.rules]]
paths = [".specify/memory/constitution.md"]
signers = ["bob"]
"#,
        ADA.public, BOB.public
    )
}

/// Everything that the policy protects is approved.
fn protected() -> Sandbox {
    let project = Sandbox::initialized();
    project.write(CONFIG, policy());
    project.write(SPEC, TEXT);
    ADA.approves(&project, &[SPEC]);
    BOB.approves(&project, &[".specify/memory/constitution.md"]);
    project
}

/// Like [`protected`], committed as `main`, with the branch `work` on top.
fn repository() -> Sandbox {
    let project = protected();
    start(&project);
    project
}

fn start(project: &Sandbox) {
    git(project, &["init", "--quiet", "--initial-branch=main"]);
    commit(project);
    git(project, &["switch", "--quiet", "--create", "work"]);
}

/// The failure of a command names the file and the reason.
#[track_caller]
fn refuses(project: &Sandbox, args: &[&str], file: &str, reason: &str) -> CliResult {
    let result = project.run(args);
    result.assert_code(1);
    let named = result.stdout().lines().any(|line| {
        line.starts_with("FAIL") && line.contains(&format!("{file}: ")) && line.contains(reason)
    });
    assert!(named, "expected `{file}` with `{reason}`\n{result}");
    result
}

#[track_caller]
fn cannot_run(project: &Sandbox, args: &[&str], message: &str) {
    let result = project.run(args);
    let stderr = result.assert_code(2).stderr();
    assert!(stderr.contains(message), "expected `{message}`\n{result}");
}

fn signature(file: &str) -> String {
    format!("{file}.minisig")
}

fn remove(project: &Sandbox, file: &str) {
    std::fs::remove_file(project.path().join(file)).unwrap();
}

// [test:approval/fr-001#1]
mod without_protection {
    use super::*;

    fn with_results() -> Sandbox {
        let project = Sandbox::initialized();
        project.write(SPEC, TEXT);
        project.write(
            "vitest.json",
            r#"{"startTime": 99999999999999, "testResults": []}"#,
        );
        project
    }

    const VERIFY: [&str; 5] = ["verify", "--runner", "vitest", "--results", "vitest.json"];

    #[test]
    fn nothing_mentions_approvals() {
        let plain = with_results();
        let disabled = with_results();
        // incomplete on purpose: nobody asks for the rest
        disabled.write(CONFIG, "[approvals]\nenabled = false\nproject = \"?\"\n");
        let stray = with_results();
        stray.write(signature(SPEC), "nonsense");
        for project in [&plain, &disabled, &stray] {
            for args in [&CHECK[..], &["check", "--json"], &VERIFY] {
                let result = project.run(args);
                result.assert_code(0);
                assert!(!result.stdout().contains("approv"), "{result}");
            }
            let json = project.run(&[&VERIFY[..], &["--json"]].concat()).json();
            assert_eq!(json.get("approvals"), None);
        }
        let same = |args: &[&str]| assert_eq!(plain.run(args).stdout(), stray.run(args).stdout());
        same(&CHECK);
        same(&VERIFY);
    }

    #[test]
    fn a_base_without_a_policy_demands_nothing() {
        let project = Sandbox::initialized();
        project.write(SPEC, TEXT);
        start(&project);
        project.write(SPEC, "# Other\n");
        let result = project.run(&AGAINST_MAIN);
        assert!(
            result.assert_code(0).stdout().contains("not enabled"),
            "{result}"
        );
    }

    #[test]
    fn there_is_nothing_to_approve() {
        let project = Sandbox::initialized();
        project.write(SPEC, TEXT);
        let error = ADA.approve(&project, &[SPEC]).unwrap_err().to_string();
        assert!(error.contains("not enabled"), "{error}");
    }
}

// [test:approval/fr-002#1]
#[test]
fn an_unusable_policy_is_an_error() {
    let project = Sandbox::initialized();
    let valid = policy();
    let key = format!("ada = \"{}\"", ADA.public);
    for (from, to, message) in [
        ("project = \"example\"", "", "without a `project`"),
        ("\"example\"", "\"two words\"", "invalid approvals.project"),
        (&key[..], "ada = \"RWQ\"", "approvals.keys.ada"),
        (&key[..], "", "the signer `ada` has no key"),
        ("\"specs/*/spec.md\"", "\"../spec.md\"", "invalid pattern"),
        (
            "\"specs/*/spec.md\"",
            "\"specs/[0-9]/spec.md\"",
            "invalid pattern",
        ),
        ("\"specs/*/spec.md\"", "", "needs `paths` and `signers`"),
        (
            "signers = [\"ada\"]",
            "signers = []",
            "needs `paths` and `signers`",
        ),
        ("signers = [\"ada\"]", "signer = [\"ada\"]", "unknown field"),
        ("[approvals]", "[profiles.ci.approvals]", "unknown field"),
    ] {
        assert!(valid.contains(from), "{from}");
        project.write(CONFIG, valid.replace(from, to));
        cannot_run(&project, &CHECK, message);
    }
    project.write(
        CONFIG,
        "[approvals]\nenabled = true\nproject = \"example\"\n",
    );
    cannot_run(&project, &CHECK, "without `[[approvals.rules]]`");
    // the same in both profiles
    project.write(CONFIG, valid);
    project.write(SPEC, TEXT);
    for profile in ["local", "ci"] {
        refuses(
            &project,
            &["--profile", profile, "check"],
            SPEC,
            "no signature",
        );
    }
}

// [test:approval/fr-003#1]
mod approving {
    use super::*;

    #[track_caller]
    fn fails(result: Result<Approvals>, message: &str) {
        let error = result.unwrap_err().to_string();
        assert!(error.contains(message), "expected `{message}`: {error}");
    }

    #[test]
    fn writes_a_signature_and_keeps_the_document() {
        let project = protected();
        assert_eq!(project.read(SPEC), TEXT);
        project.run(&CHECK).assert_code(0);
        edit(&project, SPEC, "12", "14");
        ADA.approves(&project, &[SPEC]);
        project.run(&CHECK).assert_code(0);
    }

    #[test]
    fn needs_a_terminal() {
        let project = protected();
        project.write(OTHER, TEXT);
        let key = ADA.key();
        // `setsid` takes the terminal away, if the tests have one
        let binary = env!("CARGO_BIN_EXE_specknit");
        let key = key.to_str().unwrap();
        let args = ["--wait", binary, "approve", OTHER, "--secret-key", key];
        if cfg!(target_os = "linux") {
            let result = project.run_program("setsid", &args);
            let stderr = result.assert_code(2).stderr();
            assert!(stderr.contains("cannot ask for the password"), "{result}");
        }
        assert!(!project.path().join(signature(OTHER)).exists());
    }

    #[test]
    fn is_refused_for_an_unsafe_or_unknown_key() {
        let project = protected();
        let open = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
        fails(
            Signer::of(&open).approve(&project, &[SPEC]),
            "has no password",
        );

        project.write("keys/minisign.key", std::fs::read(ADA.key()).unwrap());
        start(&project);
        let inside = project.path().join("keys/minisign.key");
        let asked = Cell::new(false);
        let found = Project::at(project.path());
        let config = Config::load(&found, Profile::Local, RUNNERS).unwrap();
        let files = [project.path().join(SPEC)];
        let result = approve(&found, config.approvals.as_ref(), &files, &inside, |_| {
            asked.set(true);
            Ok(PASSWORD.to_string())
        });
        fails(result, "inside the repository");
        assert!(!asked.get());

        fails(
            approve_with(&project, &[SPEC], &ADA.key(), "wrong"),
            "Wrong password",
        );
        let stranger = Signer::new(KeyAlgorithm::Ed25519);
        fails(stranger.approve(&project, &[SPEC]), "not in approvals.keys");
    }

    #[test]
    fn is_all_or_nothing() {
        let project = protected();
        project.write(OTHER, TEXT);
        project.write("notes.md", TEXT);
        fails(
            ADA.approve(&project, &[OTHER, "notes.md"]),
            "notes.md is not a file",
        );
        let constitution = ".specify/memory/constitution.md";
        fails(
            ADA.approve(&project, &[OTHER, constitution]),
            "ada may not approve",
        );
        fails(ADA.approve(&project, &["../outside.md"]), "is not a file");
        assert!(!project.path().join(signature(OTHER)).exists());
    }
}

// [test:approval/fr-004#1]
#[test]
fn an_approval_is_a_minisign_signature_of_the_place() {
    for algorithm in [KeyAlgorithm::Ed25519, KeyAlgorithm::SlhDsa] {
        let signer = Signer::new(algorithm);
        let project = Sandbox::new();
        // a project in a subdirectory of its repository
        project.write(".git/HEAD", "");
        project.write("app/.specify/notes.txt", "");
        project.write(
            format!("app/{CONFIG}"),
            policy().replace(&ADA.public, &signer.public),
        );
        let spec = "app/specs/a b/spec.md";
        project.write(spec, TEXT);
        let root = Project::at(project.path().join("app"));
        let config = Config::load(&root, Profile::Local, RUNNERS).unwrap();
        let files = [project.path().join(spec)];
        let password = |_: &std::path::Path| Ok(PASSWORD.to_string());
        approve(
            &root,
            config.approvals.as_ref(),
            &files,
            &signer.key(),
            password,
        )
        .unwrap();

        // as any other implementation reads it
        let text = project.read(signature(spec));
        let signature = minisign::SignatureBox::from_string(&text).unwrap();
        let key = minisign::PublicKey::from_base64(&signer.public).unwrap();
        let content = std::io::Cursor::new(TEXT);
        minisign::verify(&key, &signature, content, true, false, false).unwrap();
        assert_eq!(
            signature.trusted_comment().unwrap(),
            "specknit approval v1 project:example path:app/specs/a b/spec.md"
        );
        let report = project.run_in("app", &["check", "--json"]).json();
        assert_eq!(
            report["approvals"]["approved"][0]["path"],
            "specs/a b/spec.md"
        );
        assert_eq!(report["approvals"]["approved"][0]["signer"], "ada");
    }
}

// [test:approval/fr-005#1]
mod refused {
    use super::*;

    #[test]
    fn a_missing_or_broken_signature() {
        let project = protected();
        let valid = project.read(signature(SPEC));
        remove(&project, &signature(SPEC));
        refuses(&project, &CHECK, SPEC, "no signature");
        for broken in [
            "",
            "nonsense",
            &valid[..valid.len() / 2],
            &valid.replace("trusted comment: ", "comment: "),
        ] {
            project.write(signature(SPEC), broken);
            refuses(&project, &CHECK, SPEC, "cannot be read");
        }
        project.write(signature(SPEC), [0xff, 0xfe]);
        refuses(&project, &CHECK, SPEC, "cannot be read");
    }

    #[test]
    fn a_legacy_signature() {
        let project = protected();
        // The mark of the algorithm is not signed: `ED` becomes `Ed`, which
        // says that the signature is about the bytes and not about their hash.
        edit(&project, &signature(SPEC), "\nRU", "\nRW");
        refuses(&project, &CHECK, SPEC, "legacy format");
    }

    #[test]
    fn a_changed_document_or_comment() {
        let project = protected();
        // one byte is enough, also in the line endings
        for changed in [TEXT.replace("12", "2"), TEXT.replace('\n', "\r\n")] {
            project.write(SPEC, changed);
            refuses(&project, &CHECK, SPEC, "does not fit the content");
        }
        project.write(SPEC, TEXT);
        project.run(&CHECK).assert_code(0);
        edit(&project, &signature(SPEC), "001-auth", "002-pay");
        refuses(&project, &CHECK, SPEC, "does not fit the content");
    }

    #[test]
    fn a_signature_for_another_place_or_project() {
        let project = protected();
        project.write(OTHER, TEXT);
        project.write(signature(OTHER), project.read(signature(SPEC)));
        refuses(&project, &CHECK, OTHER, "made for another place");
        remove(&project, OTHER);
        remove(&project, &signature(OTHER));

        edit(&project, CONFIG, "\"example\"", "\"another\"");
        refuses(&project, &CHECK, SPEC, "project:example");
    }

    #[test]
    fn a_signer_without_permission() {
        let project = protected();
        // Bob is trusted, but not for specs, and signs with other settings
        let (config, by_ada) = (project.read(CONFIG), project.read(signature(SPEC)));
        edit(
            &project,
            CONFIG,
            "signers = [\"ada\"]",
            "signers = [\"bob\"]",
        );
        BOB.approves(&project, &[SPEC]);
        project.write(CONFIG, &config);
        refuses(&project, &CHECK, SPEC, "signed by bob, who may not approve");
        // nobody has the key of a stranger
        edit(&project, CONFIG, &format!("ada = \"{}\"", ADA.public), "");
        edit(
            &project,
            CONFIG,
            "signers = [\"ada\"]",
            "signers = [\"bob\"]",
        );
        project.write(signature(SPEC), by_ada);
        refuses(&project, &CHECK, SPEC, "not in approvals.keys");
    }

    #[test]
    fn verify_fails_as_well() {
        let project = protected();
        project.write(
            "vitest.json",
            r#"{"startTime": 99999999999999, "testResults": []}"#,
        );
        let args = ["verify", "--runner", "vitest", "--results", "vitest.json"];
        project.run(&args).assert_code(0);
        project.write(SPEC, "# Weaker\n");
        let result = project.run(&args);
        assert!(result.assert_code(1).stdout().contains(SPEC), "{result}");
    }
}

// [test:approval/fr-006#1]
mod protected_files {
    use super::*;

    #[test]
    fn are_found_although_they_are_ignored() {
        let project = repository();
        project.write(OTHER, TEXT);
        project.write(".gitignore", "specs/002-pay/\n");
        project.write(".ignore", "specs/\n");
        refuses(&project, &CHECK, OTHER, "no signature");
    }

    #[cfg(unix)]
    #[test]
    fn are_not_links() {
        use std::os::unix::fs::symlink;
        let project = protected();
        let at = |file: &str| project.path().join(file);
        project.write("elsewhere/spec.md", TEXT);
        symlink(at("elsewhere"), at("specs/002-pay")).unwrap();
        refuses(&project, &CHECK, "specs/002-pay", "link to a directory");
        remove(&project, "specs/002-pay");

        remove(&project, SPEC);
        symlink(at("elsewhere/spec.md"), at(SPEC)).unwrap();
        refuses(&project, &CHECK, SPEC, "is a link");
        let error = ADA.approve(&project, &[SPEC]).unwrap_err().to_string();
        assert!(error.contains("is a link"), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn have_no_link_as_signature() {
        let project = protected();
        project.write(OTHER, "# Pay\n");
        remove(&project, &signature(SPEC));
        for target in [SPEC, OTHER] {
            let link = project.path().join(signature(SPEC));
            std::os::unix::fs::symlink(project.path().join(target), &link).unwrap();
            refuses(&project, &CHECK, &signature(SPEC), "is a link");
            let error = ADA.approve(&project, &[SPEC]).unwrap_err().to_string();
            assert!(error.contains("is a link"), "{error}");
            std::fs::remove_file(link).unwrap();
        }
        assert_eq!(project.read(SPEC), TEXT);
        assert_eq!(project.read(OTHER), "# Pay\n");
    }

    #[cfg(unix)]
    #[test]
    fn links_of_package_managers_do_not_count() {
        let project = protected();
        edit(&project, CONFIG, "specs/*/spec.md", "**/spec.md");
        project.write("app/node_modules/@scope/notes.txt", "");
        let link = project.path().join("app/node_modules/@scope/package");
        std::os::unix::fs::symlink(project.path(), link).unwrap();
        project.run(&CHECK).assert_code(0);
    }

    #[test]
    fn leave_no_signature_behind() {
        let project = protected();
        remove(&project, SPEC);
        refuses(
            &project,
            &CHECK,
            &signature(SPEC),
            "a file that is not there",
        );
        remove(&project, &signature(SPEC));
        let result = project.run(&CHECK);
        let note = "no file matches `specs/*/spec.md`";
        assert!(result.assert_code(0).stdout().contains(note), "{result}");
    }
}

// [test:approval/fr-007#1]
mod with_a_trusted_base {
    use super::*;

    fn approve_settings_too(project: &Sandbox) {
        edit(
            project,
            CONFIG,
            "[\"specs/*/spec.md\"]",
            "[\"specs/*/spec.md\", \"specknit.toml\"]",
        );
        ADA.approves(project, &[CONFIG]);
    }

    #[test]
    fn an_approved_change_passes() {
        let project = repository();
        project.run(&AGAINST_MAIN).assert_code(0);
        edit(&project, SPEC, "12", "14");
        refuses(&project, &AGAINST_MAIN, SPEC, "does not fit the content");
        ADA.approves(&project, &[SPEC]);
        commit(&project);
        let result = project.run(&AGAINST_MAIN);
        assert!(
            result
                .assert_code(0)
                .stdout()
                .contains("checked against main"),
            "{result}"
        );
        // settings that have nothing to do with approvals are free
        let config = project.read(CONFIG);
        project.write(CONFIG, format!("{config}\n[lint]\nfail_on = \"warning\"\n"));
        project.run(&AGAINST_MAIN).assert_code(0);
    }

    #[test]
    fn a_change_cannot_disable_or_replace_the_policy() {
        let project = repository();
        let config = project.read(CONFIG);
        let stranger = Signer::new(KeyAlgorithm::Ed25519);
        for changed in [
            None,
            Some(config.replace("enabled = true", "enabled = false")),
            Some(config.replace(&ADA.public, &stranger.public)),
            Some(config.replace("specs/*/spec.md", "specs/*/other.md")),
            Some(config.replace("signers = [\"bob\"]", "signers = [\"ada\"]")),
        ] {
            match changed {
                Some(changed) => project.write(CONFIG, changed),
                None => remove(&project, CONFIG),
            }
            // even if all signatures are still there
            refuses(
                &project,
                &AGAINST_MAIN,
                CONFIG,
                "changes the approvals of main",
            );
        }
        // the new key does not count, although the working tree trusts it
        project.write(CONFIG, config.replace(&ADA.public, &stranger.public));
        project.write(SPEC, "# Weaker\n");
        stranger.approves(&project, &[SPEC]);
        refuses(&project, &AGAINST_MAIN, SPEC, "not in approvals.keys");
        // nor does a disabled policy
        project.write(CONFIG, config.replace("enabled = true", "enabled = false"));
        refuses(&project, &AGAINST_MAIN, SPEC, "not in approvals.keys");
        project.run(&CHECK).assert_code(0);
    }

    #[test]
    fn protected_settings_can_be_changed_by_a_signer() {
        let project = protected();
        approve_settings_too(&project);
        start(&project);
        edit(&project, CONFIG, "[\"bob\"]", "[\"bob\", \"ada\"]");
        refuses(&project, &AGAINST_MAIN, CONFIG, "specknit approve");
        ADA.approves(&project, &[CONFIG]);
        project.run(&AGAINST_MAIN).assert_code(0);
    }

    #[test]
    fn a_branch_is_not_blamed_for_changes_of_its_base() {
        let project = repository();
        git(&project, &["switch", "--quiet", "main"]);
        edit(&project, CONFIG, "[\"bob\"]", "[\"bob\", \"ada\"]");
        project.write(OTHER, TEXT);
        ADA.approves(&project, &[OTHER]);
        commit(&project);
        git(&project, &["switch", "--quiet", "work"]);
        project.run(&AGAINST_MAIN).assert_code(0);
    }

    #[test]
    fn a_change_from_before_the_policy_is_held_against_it() {
        let project = Sandbox::initialized();
        project.write(SPEC, TEXT);
        start(&project);
        git(&project, &["switch", "--quiet", "main"]);
        project.write(CONFIG, policy());
        ADA.approves(&project, &[SPEC]);
        BOB.approves(&project, &[".specify/memory/constitution.md"]);
        commit(&project);
        git(&project, &["switch", "--quiet", "work"]);
        project.write(SPEC, "# Weaker\n");
        refuses(&project, &AGAINST_MAIN, SPEC, "no signature");
    }

    #[test]
    fn a_new_project_root_does_not_hide_the_old_one() {
        let project = repository();
        project.write("app/notes.txt", "");
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        project.run_in("app", &AGAINST_MAIN).assert_code(0);
        project.write("app/.specify/notes.txt", "");
        let result = project.run_in("app", &AGAINST_MAIN);
        let message = result.assert_code(2).stderr();
        assert!(message.contains("the root of the project"), "{result}");
    }

    #[test]
    fn the_revision_has_to_be_clear() {
        let project = repository();
        cannot_run(
            &project,
            &["check", "--trusted-base", "origin/main"],
            "git fetch",
        );
        cannot_run(&project, &["check", "--trusted-base=--all"], "--all");
        git(&project, &["tag", "main", "work"]);
        cannot_run(&project, &AGAINST_MAIN, "ambiguous");
        let full = ["check", "--trusted-base", "refs/heads/main"];
        project.run(&full).assert_code(0);
        git(&project, &["switch", "--quiet", "--orphan", "unrelated"]);
        git(
            &project,
            &["commit", "--quiet", "--allow-empty", "--message", "x"],
        );
        cannot_run(&project, &full, "no common commit");
        cannot_run(&protected(), &AGAINST_MAIN, "Git repository");
    }
}

// [test:approval/fr-008#1]
#[test]
fn a_deleted_document_is_named() {
    let project = repository();
    remove(&project, SPEC);
    remove(&project, &signature(SPEC));
    // nothing is left that a check of the working tree could find
    project.run(&CHECK).assert_code(0);
    refuses(
        &project,
        &AGAINST_MAIN,
        SPEC,
        "was deleted or moved since main",
    );
    commit(&project);
    refuses(
        &project,
        &AGAINST_MAIN,
        SPEC,
        "was deleted or moved since main",
    );
    // a directory does not take the place of the file
    project.write(format!("{SPEC}/notes.txt"), "");
    refuses(
        &project,
        &AGAINST_MAIN,
        SPEC,
        "was deleted or moved since main",
    );
    std::fs::remove_dir_all(project.path().join(SPEC)).unwrap();
    // a move is a deletion, and the new file needs its own approval
    project.write(OTHER, TEXT);
    let result = refuses(&project, &AGAINST_MAIN, SPEC, "was deleted or moved");
    assert!(
        result.stdout().contains(&format!("{OTHER}: no signature")),
        "{result}"
    );
}

// [test:approval/fr-009#1]
#[test]
fn the_reports_show_approvals() {
    let project = protected();
    project.write(OTHER, "# <b>Pay</b>\n");
    project.write(
        "vitest.json",
        r#"{"startTime": 99999999999999, "testResults": []}"#,
    );
    let expect = |report: &Value| {
        let approvals = &report["approvals"];
        assert_eq!(report["ok"], false);
        assert_eq!(approvals["ok"], false);
        assert_eq!(approvals["approved"].as_array().unwrap().len(), 2);
        assert_eq!(approvals["problems"][0]["path"], OTHER, "{report:#}");
    };
    expect(&project.run(&["check", "--json"]).json());
    let verify = ["verify", "--runner", "vitest", "--results", "vitest.json"];
    expect(&project.run(&[&verify[..], &["--json"]].concat()).json());

    let args = [
        &verify[..],
        &["--github-actions", "--html-report", "report.html"],
    ]
    .concat();
    let result = project.run_with_env(&args, &[("GITHUB_STEP_SUMMARY", "summary.md")]);
    let text = result.assert_code(1).stdout();
    assert!(
        text.contains(&format!("✘ approval  {OTHER}: no signature")),
        "{result}"
    );
    assert!(text.contains("approvals   2 approved"), "{result}");
    for file in ["report.html", "summary.md"] {
        let report = project.read(file);
        assert!(report.contains("no signature"), "{file}: {report}");
        assert!(report.contains("002-pay"), "{file}: {report}");
    }
}
