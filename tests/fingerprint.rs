//! What a run tested, held against the files by their content.

mod common;

use std::path::Path;
use std::time::{Duration, SystemTime};

use common::example::{commit, edit, git};
use common::report::Report;
use common::{CliResult, Sandbox, tag};
use jiff::{SignedDuration, Timestamp};

const RUST: &str = "src/lib.rs";
const SCRIPT: &str = "web/cart.test.ts";
const JUNIT: &str = "target/nextest/default/junit.xml";
const RUN: &str = "5f0c7a52-0000-4000-8000-000000000001";
/// The setting that CI should have.
const STRICT: &str = "verify.require_fingerprint = true\n";

/// What wrote the report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Runner {
    Nextest,
    Vitest,
    Playwright,
}

use Runner::{Nextest, Playwright, Vitest};

const ALL: [Runner; 3] = [Nextest, Vitest, Playwright];

impl Runner {
    /// The file with the test.
    fn file(self) -> &'static str {
        match self {
            Nextest => RUST,
            _ => SCRIPT,
        }
    }
}

/// A repository with one commit, and one requirement with one tagged test.
fn repository(runner: Runner) -> Sandbox {
    let project = Sandbox::initialized();
    project.write(
        "specs/001-shop/spec.md",
        "# Feature Specification: Shop\n\n`req:shop/cart#1`\n\nA cart.\n\nNeeds: test\n",
    );
    project.write(".gitignore", "target/\n");
    project.write("web/helper.ts", "export const one = 1;\n");
    let tag = tag("test:shop/cart#1");
    if runner == Nextest {
        project.write(
            "Cargo.toml",
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        );
        project.write(
            "Cargo.lock",
            "version = 4\n\n[[package]]\nname = \"app\"\nversion = \"0.1.0\"\n",
        );
        project.write(RUST, format!("{tag}#[test]\nfn adds() {{}}\n"));
    } else {
        project.write(SCRIPT, format!("{tag}test('adds', () => {{}})\n"));
    }
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    project
}

/// Record a run that tests what is there now, and started an hour ago.
fn run(project: &Sandbox, runner: Runner) {
    if runner == Nextest {
        let env = [("NEXTEST_RUN_ID", RUN)];
        project.run_with_env(&["fingerprint"], &env).assert_code(0);
        without_fingerprint(project, runner);
    } else {
        report(project, runner).tested(project).write(project);
    }
}

fn report(project: &Sandbox, runner: Runner) -> Report {
    let name = if runner == Vitest {
        "vitest"
    } else {
        "playwright"
    };
    Report::new(name, "unit", ".")
        .started(an_hour_ago())
        .test(project, SCRIPT, "adds", "passed")
}

/// The same without a word about what was tested.
fn without_fingerprint(project: &Sandbox, runner: Runner) {
    if runner == Nextest {
        let started = an_hour_ago();
        let text = format!(
            "<testsuites uuid=\"{RUN}\" timestamp=\"{started}\"><testsuite name=\"app\">\
             <testcase name=\"adds\"/></testsuite></testsuites>"
        );
        project.write(JUNIT, text);
    } else {
        report(project, runner).write(project);
    }
}

fn an_hour_ago() -> Timestamp {
    Timestamp::now() - SignedDuration::from_hours(1)
}

/// Give every file a time long before the run, as an archive or a cache does.
fn make_old(dir: &Path) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != ".git") {
                make_old(&path);
            }
            continue;
        }
        let file = std::fs::File::options().append(true).open(&path).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(24 * 3600))
            .unwrap();
    }
}

/// `verify` and `gate`, which have to agree.
fn both(project: &Sandbox) -> [CliResult; 2] {
    ["verify", "gate"].map(|command| project.run(&[command]))
}

#[track_caller]
fn assert_passes(project: &Sandbox) {
    for result in both(project) {
        assert!(!result.assert_code(0).stdout().contains('⚠'), "{result}");
    }
}

/// `gate` knows which test has no result that counts, so for it that is a
/// defect.
#[track_caller]
fn assert_outdated(project: &Sandbox, file: &str) {
    let [verify, gate] = both(project);
    let reason = format!("{file}; run the tests again");
    assert!(verify.assert_code(2).stderr().contains(&reason), "{verify}");
    assert!(verify.stderr().contains("another content of"), "{verify}");
    assert!(gate.assert_code(1).stdout().contains(&reason), "{gate}");
}

/// Neither has a verdict, for this reason.
#[track_caller]
fn assert_error(project: &Sandbox, parts: &[&str]) {
    for result in both(project) {
        let all = format!("{}{}", result.assert_code(2).stdout(), result.stderr());
        for part in parts {
            assert!(all.contains(part), "{part} is missing\n{result}");
        }
    }
}

// [test:fingerprint/fr-002#1]
mod the_content {
    use super::*;

    #[test]
    fn counts_and_not_the_time() {
        for runner in ALL {
            let project = repository(runner);
            run(&project, runner);
            // every file is newer than the run, as in a new checkout
            assert_passes(&project);

            // a change that no time shows
            let text = project.read(runner.file());
            project.write(runner.file(), format!("{text}// changed\n"));
            make_old(project.path());
            assert_outdated(&project, runner.file());

            project.write(runner.file(), text);
            assert_passes(&project);
        }
    }

    #[test]
    fn of_a_working_tree_with_changes_counts() {
        for runner in ALL {
            let project = repository(runner);
            project.write("web/helper.ts", "export const one = 2 - 1;\n");
            project.write("web/new.ts", "export const two = 2;\n");
            run(&project, runner);
            assert_passes(&project);
            // the same files in another commit
            commit(&project);
            assert_passes(&project);

            // what the commit had, but the run had not
            project.write("web/helper.ts", "export const one = 1;\n");
            make_old(project.path());
            assert_outdated(&project, "web/helper.ts");
        }
    }

    #[test]
    fn has_new_and_deleted_files() {
        for runner in ALL {
            let project = repository(runner);
            project.write("web/untracked.ts", "export const two = 2;\n");
            run(&project, runner);

            let new = tag("impl:shop/cart#1");
            project.write("web/other.ts", &new);
            make_old(project.path());
            assert_outdated(&project, "web/other.ts");
            std::fs::remove_file(project.path().join("web/other.ts")).unwrap();
            assert_passes(&project);

            for file in ["web/helper.ts", "web/untracked.ts"] {
                let text = project.read(file);
                std::fs::remove_file(project.path().join(file)).unwrap();
                assert_outdated(&project, file);
                project.write(file, text);
                assert_passes(&project);
            }
        }
    }

    #[test]
    fn has_the_last_file_of_its_kind() {
        let project = repository(Vitest);
        project.write("web/tax.py", "RATE = 1\n");
        commit(&project);
        run(&project, Vitest);
        assert_passes(&project);
        std::fs::remove_file(project.path().join("web/tax.py")).unwrap();
        assert_outdated(&project, "web/tax.py");
    }

    #[test]
    fn of_documents_about_the_work_does_not_matter() {
        let project = repository(Vitest);
        run(&project, Vitest);
        project.write("specs/002-more/spec.md", "More.\n");
        commit(&project);
        assert_passes(&project);
    }

    #[test]
    fn is_what_git_makes_of_it() {
        let project = repository(Vitest);
        project.write(".gitattributes", "*.ts text eol=crlf\n");
        commit(&project);
        run(&project, Vitest);
        // a checkout on another system
        let text = project.read("web/helper.ts").replace('\n', "\r\n");
        project.write("web/helper.ts", text);
        assert_passes(&project);
    }
}

// [test:fingerprint/fr-001#1]
// [test:fingerprint/fr-004#1]
mod the_command {
    use super::*;

    fn recorded(project: &Sandbox, run: &str) -> serde_json::Value {
        let text = project.read(format!(".specknit/runs/{run}.json"));
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn names_the_commit_or_what_differs() {
        let project = repository(Nextest);
        let head = git(&project, &["rev-parse", "HEAD"]);
        let head = head.stdout().trim();
        project
            .run(&["fingerprint", "--run-id", "one"])
            .assert_code(0);
        let expected = serde_json::json!({ "schemaVersion": 1, "commit": head });
        assert_eq!(recorded(&project, "one"), expected);
        // and hides its files from Git
        let status = project.run_program("git", &["status", "--porcelain"]);
        assert_eq!(status.stdout(), "");

        project.write("web/helper.ts", "changed\n");
        std::fs::remove_file(project.path().join(RUST)).unwrap();
        project.write("target/ignored.ts", "");
        let result = project.run(&["fingerprint", "--run-id", "two", "--json"]);
        let report = result.assert_code(0).json();
        assert_eq!(report["changed"], 2, "{report}");
        let id = project.run_program("git", &["hash-object", "web/helper.ts"]);
        let tree = &recorded(&project, "two")["workingTree"];
        assert_eq!(tree["commit"], head);
        let files = serde_json::json!({ "web/helper.ts": id.stdout().trim(), RUST: null });
        assert_eq!(tree["files"], files);
    }

    #[test]
    #[cfg(unix)]
    fn has_where_a_link_leads() {
        let project = repository(Nextest);
        let link = project.path().join("web/link.ts");
        std::os::unix::fs::symlink("helper.ts", &link).unwrap();
        commit(&project);
        project
            .run(&["fingerprint", "--run-id", "x"])
            .assert_code(0);
        assert!(recorded(&project, "x")["workingTree"].is_null());
        std::fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink("cart.ts", &link).unwrap();
        project
            .run(&["fingerprint", "--run-id", "x"])
            .assert_code(0);
        // the ID of the text `cart.ts`
        project.write("name", "cart.ts");
        let id = project.run_program("git", &["hash-object", "name"]);
        let files = serde_json::json!({ "web/link.ts": id.stdout().trim() });
        assert_eq!(recorded(&project, "x")["workingTree"]["files"], files);
    }

    #[test]
    fn starts_at_the_project_in_a_larger_repository() {
        let all = Sandbox::new();
        all.write("README.md", "All.\n");
        all.write("app/specs/001-shop/spec.md", "A shop.\n");
        all.write("app/.specify/.keep", "");
        git(&all, &["init", "--quiet", "--initial-branch=main"]);
        commit(&all);
        all.write("README.md", "Changed.\n");
        all.write("app/web/one.ts", "1\n");
        let result = all.run_in("app", &["fingerprint", "--run-id", "x"]);
        result.assert_code(0);
        let text = all.read("app/.specknit/runs/x.json");
        let tested: serde_json::Value = serde_json::from_str(&text).unwrap();
        let id = all.run_program("git", &["hash-object", "app/web/one.ts"]);
        let files = serde_json::json!({ "web/one.ts": id.stdout().trim() });
        assert_eq!(tested["workingTree"]["files"], files);
    }

    #[test]
    fn belongs_to_one_run() {
        let project = repository(Nextest);
        run(&project, Nextest);
        // a later run without it
        let text = project.read(JUNIT).replace(RUN, "another-run");
        project.write(JUNIT, text);
        make_old(project.path());
        let result = project.run(&["verify"]);
        let text = result.assert_code(0).stdout();
        assert!(text.contains("only the times of the files"), "{result}");
    }

    #[test]
    fn keeps_the_last_runs() {
        let project = repository(Nextest);
        let runs = project.path().join(".specknit/runs");
        for run in 0..25 {
            let name = format!("run-{run}");
            let args = ["fingerprint", "--run-id", &name];
            project.run(&args).assert_code(0);
        }
        assert_eq!(std::fs::read_dir(&runs).unwrap().count(), 20);
        assert!(runs.join("run-24.json").exists());
    }

    #[test]
    fn fails_if_it_cannot_tell() {
        let project = repository(Nextest);
        for (args, part) in [
            (&["fingerprint"][..], "--run-id"),
            (&["fingerprint", "--run-id", "../x"], "bad ID"),
        ] {
            let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_specknit"));
            let command = command.args(args).current_dir(project.path());
            let output = command.env_remove("NEXTEST_RUN_ID").output().unwrap();
            assert_eq!(output.status.code(), Some(2));
            let message = String::from_utf8_lossy(&output.stderr);
            assert!(message.contains(part), "{message}");
        }
        let project = Sandbox::initialized();
        let result = project.run(&["fingerprint", "--run-id", "x"]);
        assert!(
            result.assert_code(2).stderr().contains("only Git"),
            "{result}"
        );
    }

    #[test]
    fn leaves_no_file_that_is_misread() {
        let project = repository(Nextest);
        run(&project, Nextest);
        let file = format!(".specknit/runs/{RUN}.json");
        let good = project.read(&file);
        for bad in [
            "{".to_string(),
            good.replace("\"schemaVersion\": 1", "\"schemaVersion\": 2"),
            good.replace("\"commit\": \"", "\"commit\": \"x"),
        ] {
            project.write(&file, bad);
            assert_error(&project, &[&file]);
        }
    }
}

// [test:fingerprint/fr-005#1]
mod without_a_fingerprint {
    use super::*;

    #[test]
    fn the_times_decide_with_a_warning() {
        for runner in ALL {
            let project = repository(runner);
            make_old(project.path());
            without_fingerprint(&project, runner);
            let what = match runner {
                Nextest => "specknit fingerprint",
                _ => "@mkots/specknit-playwright",
            };
            for result in both(&project) {
                let text = result.assert_code(0).stdout();
                for part in ["only the times", "which files were tested", what] {
                    assert!(text.contains(part), "{part} is missing\n{result}");
                }
            }
            // a file is newer
            edit(&project, "web/helper.ts", "1", "2");
            let result = project.run(&["verify"]);
            let message = result.assert_code(2).stderr();
            assert!(message.contains("older than"), "{result}");
        }
    }

    #[test]
    fn of_a_known_commit_it_is_the_same() {
        let project = repository(Vitest);
        make_old(project.path());
        report(&project, Vitest)
            .with("commit", "a".repeat(40))
            .write(&project);
        let result = project.run(&["verify"]);
        let text = result.assert_code(0).stdout();
        assert!(text.contains("is not in this repository"), "{result}");
    }
}

// [test:fingerprint/fr-006#1]
mod a_required_fingerprint {
    use super::*;

    #[test]
    fn has_to_be_there() {
        for runner in ALL {
            let project = repository(runner);
            project.write("specknit.toml", STRICT);
            commit(&project);
            run(&project, runner);
            assert_passes(&project);

            // nothing changed, but nobody can know that
            make_old(project.path());
            let _ = std::fs::remove_dir_all(project.path().join(".specknit/runs"));
            without_fingerprint(&project, runner);
            let how = match runner {
                Nextest => "[scripts.setup.specknit]",
                _ => "Raise the reporter",
            };
            assert_error(&project, &["verify.require_fingerprint", how]);
        }
    }

    #[test]
    fn has_to_be_of_the_commit_that_is_checked_out() {
        for runner in ALL {
            let project = repository(runner);
            project.write("specknit.toml", STRICT);
            commit(&project);
            run(&project, runner);
            project.write("specs/002-more/spec.md", "More.\n");
            assert_passes(&project);
            commit(&project);
            assert_error(&project, &["is about the commit", "is checked out"]);
        }
    }

    #[test]
    fn can_be_a_setting_of_one_profile() {
        let project = repository(Vitest);
        project.write("specknit.toml", format!("[profiles.ci]\n{STRICT}"));
        make_old(project.path());
        without_fingerprint(&project, Vitest);
        project.run(&["verify"]).assert_code(0);
        let result = project.run(&["--profile", "ci", "verify"]);
        result.assert_code(2);
        let result = project.run(&["--profile", "ci", "check"]);
        let text = result.stdout();
        assert!(text.contains("verify.require_fingerprint = true"), "{text}");
    }
}

// [test:fingerprint/fr-007#1]
mod its_time_decides {
    use super::*;

    #[test]
    fn for_a_file_that_git_ignores() {
        let project = repository(Nextest);
        project.write(".gitignore", "target/\nCargo.lock\n");
        git(&project, &["rm", "--quiet", "--cached", "Cargo.lock"]);
        commit(&project);
        make_old(project.path());
        run(&project, Nextest);
        let result = project.run(&["verify"]);
        let text = result.assert_code(0).stdout();
        for part in ["⚠", "Cargo.lock", "ignored by Git"] {
            assert!(text.contains(part), "{part} is missing\n{result}");
        }
        project.write("specknit.toml", STRICT);
        commit(&project);
        make_old(project.path());
        run(&project, Nextest);
        assert_error(&project, &["Cargo.lock", "ignored by Git"]);
    }

    #[test]
    #[cfg(unix)]
    fn for_what_a_link_leads_to_outside_of_the_project() {
        let project = repository(Nextest);
        let elsewhere = Sandbox::new();
        elsewhere.write("Cargo.lock", project.read("Cargo.lock"));
        make_old(elsewhere.path());
        let link = project.path().join("Cargo.lock");
        std::fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink(elsewhere.path().join("Cargo.lock"), &link).unwrap();
        commit(&project);
        make_old(project.path());
        run(&project, Nextest);
        let result = project.run(&["verify"]);
        let text = result.assert_code(0).stdout();
        for part in ["⚠", "Cargo.lock", "outside of the project"] {
            assert!(text.contains(part), "{part} is missing\n{result}");
        }

        elsewhere.write("Cargo.lock", "# Changed\n");
        let result = project.run(&["verify"]);
        assert!(
            result.assert_code(2).stderr().contains("Cargo.lock"),
            "{result}"
        );
        make_old(elsewhere.path());
        project.write("specknit.toml", STRICT);
        commit(&project);
        make_old(project.path());
        run(&project, Nextest);
        assert_error(&project, &["Cargo.lock", "outside of the project"]);
    }
}
