//! `specknit.toml` and `--profile`.

mod common;

use common::{CliResult, Sandbox};

const CONFIG: &str = "specknit.toml";
const SPEC: &str = "specs/001-app/spec.md";
const SUMMARY: &str = "summary.txt";
const OUTPUTS: &str = "outputs.txt";
const LINT: [&str; 1] = ["lint"];
const CI_LINT: [&str; 3] = ["--profile", "ci", "lint"];

/// The example of issue 17.
const EXAMPLE: &str = r#"
[reports.github_actions]
enabled = false

[profiles.local.lint]
fail_on = "error"

[profiles.ci.lint]
fail_on = "warning"

[profiles.ci.reports.github_actions]
enabled = true
"#;

/// Never initialized. A success criterion without an ID is a warning, the
/// only finding.
fn with_warning(config: &str) -> Sandbox {
    let project = Sandbox::new();
    project.write(SPEC, "- **SC-001**: Fast.\n");
    project.write(CONFIG, config);
    project
}

/// Run with both destinations of GitHub Actions available.
fn run_in_actions(project: &Sandbox, args: &[&str]) -> CliResult {
    let env = [("GITHUB_STEP_SUMMARY", SUMMARY), ("GITHUB_OUTPUT", OUTPUTS)];
    project.run_with_env(args, &env)
}

/// The effective settings: profile, threshold and reporting.
#[track_caller]
fn settings(project: &Sandbox, args: &[&str]) -> (String, String, bool) {
    let report = project.run(&[args, &["check", "--json"]].concat()).json();
    let config = &report["config"];
    (
        config["profile"].as_str().unwrap().to_string(),
        config["lint"]["fail_on"].as_str().unwrap().to_string(),
        config["reports"]["github_actions"]["enabled"]
            .as_bool()
            .unwrap(),
    )
}

fn expected(profile: &str, fail_on: &str, enabled: bool) -> (String, String, bool) {
    (profile.to_string(), fail_on.to_string(), enabled)
}

// [test:config/fr-001#1]
mod the_file {
    use super::*;

    #[test]
    fn is_found_from_a_subdirectory() {
        for initialized in [true, false] {
            let project = with_warning(EXAMPLE);
            project.write("src/deep/notes.txt", "");
            if initialized {
                project.write(".specify/notes.txt", "");
            }
            for dir in ["", "src", "src/deep"] {
                project.run_in(dir, &CI_LINT).assert_code(1);
                project.run_in(dir, &LINT).assert_code(0);
            }
        }
    }

    #[test]
    fn is_read_from_the_root_of_an_initialized_project() {
        let project = with_warning(EXAMPLE);
        project.write(".specify/notes.txt", "");
        project.write("src/specknit.toml", "nonsense");
        project.run_in("src", &CI_LINT).assert_code(1);
    }

    #[test]
    fn is_optional_and_may_be_empty() {
        let project = Sandbox::initialized();
        for profile in ["local", "ci"] {
            let defaults = expected(profile, "error", false);
            assert_eq!(settings(&project, &["--profile", profile]), defaults);
        }
        project.write(CONFIG, "");
        assert_eq!(settings(&project, &[]), expected("local", "error", false));
    }
}

// [test:config/fr-002#1]
#[test]
fn the_profile_is_local_unless_ci_is_selected() {
    let project = with_warning(EXAMPLE);
    let local = expected("local", "error", false);
    assert_eq!(settings(&project, &[]), local);
    assert_eq!(settings(&project, &["--profile", "local"]), local);
    let ci = expected("ci", "warning", true);
    assert_eq!(settings(&project, &["--profile", "ci"]), ci);

    // also after the command, and never because of the environment
    project.run(&["lint", "--profile", "ci"]).assert_code(1);
    let env = [("CI", "true"), ("GITHUB_ACTIONS", "true")];
    project.run_with_env(&LINT, &env).assert_code(0);

    let result = project.run(&["--profile", "staging", "lint"]);
    assert!(
        result.assert_code(2).stderr().contains("staging"),
        "{result}"
    );
}

// [test:config/fr-003#1]
mod a_setting {
    use super::*;

    #[test]
    fn is_inherited_unless_the_profile_sets_it() {
        let project = with_warning(
            "[lint]\nfail_on = \"warning\"\n[reports.github_actions]\nenabled = true\n\
             [profiles.local.lint]\nfail_on = \"error\"\n\
             [profiles.ci.reports.github_actions]\nenabled = false\n",
        );
        assert_eq!(settings(&project, &[]), expected("local", "error", true));
        let ci = expected("ci", "warning", false);
        assert_eq!(settings(&project, &["--profile", "ci"]), ci);
    }

    #[test]
    fn gives_way_to_an_option() {
        for (configured, option) in [(true, "--no-github-actions"), (false, "--github-actions")] {
            let project = with_warning(&format!(
                "[reports.github_actions]\nenabled = {configured}\n"
            ));
            run_in_actions(&project, &["lint", option]).assert_code(0);
            assert_eq!(project.path().join(SUMMARY).exists(), !configured);
        }
        let both = ["lint", "--github-actions", "--no-github-actions"];
        with_warning("").run(&both).assert_code(2);
    }
}

// [test:config/fr-004#1]
#[test]
fn the_threshold_decides_the_verdict_and_nothing_else() {
    let project = with_warning(EXAMPLE);
    let local = project.run(&LINT);
    let ci = project.run(&CI_LINT);
    let verdict = "ok: 0 error(s), 1 warning(s)";
    assert!(
        local
            .assert_code(0)
            .stdout()
            .ends_with(&format!("\n{verdict}\n")),
        "{local}"
    );
    let not_ok = local.stdout().replace(verdict, &format!("not {verdict}"));
    assert_eq!(ci.assert_code(1).stdout(), not_ok);

    let mut report = project.run(&["lint", "--json"]).json();
    assert_eq!(report["ok"], true);
    report["ok"] = false.into();
    let ci = project.run(&[&CI_LINT[..], &["--json"]].concat());
    assert_eq!(ci.assert_code(1).json(), report);

    let args = [&CI_LINT[..], &["--html-report", "r.html"]].concat();
    run_in_actions(&project, &args).assert_code(1);
    let title = "<title>specknit lint: defects found</title>";
    assert!(project.read("r.html").contains(title));
    assert!(project.read(SUMMARY).contains("❌ specknit lint"));
    assert_eq!(project.read(OUTPUTS), "ok=false\noutcome=defects\n");

    // without any finding, the strict profile is clean as well
    project.write(SPEC, "");
    project.run(&CI_LINT).assert_code(0);
}

// [test:config/fr-005#1]
#[test]
fn reporting_can_be_enabled_for_a_profile() {
    let project = with_warning(EXAMPLE);
    let commands = ["lint", "trace", "verify"];
    for command in commands {
        run_in_actions(&project, &[command]);
        run_in_actions(
            &project,
            &["--profile", "ci", command, "--no-github-actions"],
        );
    }
    assert!(!project.path().join(SUMMARY).exists());
    assert!(!project.path().join(OUTPUTS).exists());

    for command in commands {
        run_in_actions(&project, &["--profile", "ci", command]);
    }
    let summary = project.read(SUMMARY);
    for command in commands {
        assert!(
            summary.contains(&format!(" specknit {command}")),
            "{summary}"
        );
    }
    assert_eq!(project.read(OUTPUTS).lines().count(), 6);

    // outside of GitHub Actions there is nowhere to report to
    let result = project.run(&CI_LINT);
    assert_eq!(result.assert_code(1).stderr(), "");
}

// [test:config/fr-006#1]
mod a_broken_file {
    use super::*;

    #[test]
    fn stops_every_command_that_reads_it_and_is_named_with_the_place() {
        for (config, place, cause) in [
            ("[lint\n", ":1:6: ", ""),
            ("\n[lint]\nfail = 1\n", ":3:1: ", "`fail`"),
            ("[profiles.staging]\n", ":1:11: ", "`staging`"),
            // the profile that is not selected
            (
                "[profiles.ci.lint]\nfail_on = \"info\"\n",
                ":2:11: ",
                "`info`",
            ),
            (
                "[reports.github_actions]\nenabled = \"no\"\n",
                ":2:11: ",
                "boolean",
            ),
            ("[reports]\nhtml = \"ä\"\n", ":2:1: ", "`html`"),
        ] {
            let project = with_warning(config);
            for command in ["lint", "trace", "verify", "check"] {
                let result = project.run(&[command]);
                assert_eq!(result.assert_code(2).stdout(), "");
                let message = result.stderr();
                assert!(message.contains(&format!("{CONFIG}{place}")), "{result}");
                assert!(message.contains(cause), "{result}");
                assert_eq!(message.lines().count(), 1, "{result}");
            }
        }
    }

    #[test]
    fn may_be_unreadable() {
        let project = with_warning("");
        project.write(CONFIG, b"\xff\xfe");
        let result = project.run(&LINT);
        assert!(result.assert_code(2).stderr().contains(CONFIG), "{result}");

        let project = Sandbox::new();
        project.write("specknit.toml/file", "");
        let result = project.run(&LINT);
        assert!(result.assert_code(2).stderr().contains(CONFIG), "{result}");
    }

    #[test]
    fn is_recorded_where_the_options_say() {
        let project = with_warning("nonsense");
        let args = ["lint", "--github-actions", "--html-report", "r.html"];
        run_in_actions(&project, &args).assert_code(2);
        assert_eq!(project.read(OUTPUTS), "ok=false\noutcome=error\n");
        for file in [SUMMARY, "r.html"] {
            assert!(project.read(file).contains("could not run"), "{file}");
        }
    }

    #[test]
    fn does_not_block_commands_without_settings() {
        let project = Sandbox::initialized();
        project.write(CONFIG, "nonsense");
        project.run(&["feature", "new", "Login"]).assert_code(0);
        project.run(&["feature", "status"]).assert_code(0);
    }
}

// [test:config/fr-008#1]
#[test]
fn the_kinds_of_files_are_the_same_in_both_profiles() {
    let project = Sandbox::initialized();
    let config = |project: &Sandbox, profile: &str| {
        let report = project.run(&["--profile", profile, "check", "--json"]);
        report.json()["config"]["impact"].clone()
    };
    assert!(config(&project, "local").is_null());

    let table =
        "[impact]\ndocumentation = [\"docs/**\"]\nglobal_inputs = [\"turbo.json\", \"*.lock\"]\n";
    project.write(CONFIG, table);
    let expected = serde_json::json!({
        "documentation": ["docs/**"],
        "runtime_inputs": [],
        "global_inputs": ["turbo.json", "*.lock"],
    });
    for profile in ["local", "ci"] {
        assert_eq!(config(&project, profile), expected);
    }
    let text = project.run(&["check"]);
    let line = ", 1 of impact.documentation, 2 of impact.global_inputs\n";
    assert!(text.stdout().contains(line), "{text}");

    for (table, message) in [
        (
            "[impact]\nruntime_inputs = [\"../a\"]",
            "invalid pattern `../a` in impact.runtime_inputs",
        ),
        ("[impact]\nruntime = []", "unknown field `runtime`"),
        (
            "[profiles.ci.impact]\ndocumentation = []",
            "unknown field `impact`",
        ),
    ] {
        project.write(CONFIG, table);
        for command in ["check", "impact"] {
            let args = [command, "--base", "main"];
            let args = if command == "check" {
                &args[..1]
            } else {
                &args[..]
            };
            let result = project.run(args);
            assert!(result.assert_code(2).stderr().contains(message), "{result}");
        }
    }
}

// [test:config/fr-007#1]
#[test]
fn check_shows_the_file_the_profile_and_the_settings() {
    let project = Sandbox::initialized();
    let result = project.run(&["check"]);
    let line = "ok    config: no specknit.toml, profile local, lint.fail_on = \"error\", \
                reports.github_actions.enabled = false, reports.codeowners.enabled = false\n";
    assert!(result.assert_code(0).stdout().contains(line), "{result}");
    let report = project.run(&["check", "--json"]).json();
    assert!(report["config"]["path"].is_null(), "{report}");

    project.write(CONFIG, EXAMPLE);
    let result = project.run(&["--profile", "ci", "check"]);
    let settings = "specknit.toml, profile ci, lint.fail_on = \"warning\", \
                    reports.github_actions.enabled = true, reports.codeowners.enabled = false\n";
    assert!(
        result.assert_code(0).stdout().contains(settings),
        "{result}"
    );
    let report = project.run(&["check", "--json"]).json();
    let path = report["config"]["path"].as_str().unwrap();
    assert!(std::path::Path::new(path).is_absolute(), "{path}");
    assert!(path.ends_with(CONFIG), "{path}");
}
