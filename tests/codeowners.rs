//! `reports.codeowners`: who owns the findings of `lint`, `trace` and `verify`.

mod common;

use common::Sandbox;
use serde_json::{Value, json};
use specknit::testing::Project;
use specknit::testing::codeowners::{Codeowners, Format};
use specknit::testing::config;

const CONFIG: &str = "specknit.toml";
const SPEC: &str = "specs/001-app/spec.md";
const GITHUB: &str = "[reports.codeowners]\nenabled = true\nformat = \"github\"\n";
const GITLAB: &str = "[reports.codeowners]\nenabled = true\nformat = \"gitlab\"\n";
const COMMANDS: [&str; 3] = ["lint", "trace", "verify"];

/// Never initialized. Every command finds something: a requirement without an
/// ID, one without code, and a failed test.
fn defective(config: &str) -> Sandbox {
    let project = Sandbox::new();
    project.write(CONFIG, config);
    project.write(
        "Cargo.toml",
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    project.write(
        SPEC,
        "- **FR-002**: Sign in.\n\n`req:app/fr-001#1`\n\nNeeds: test, impl:app/other\n",
    );
    project.write("src/lib.rs", "");
    // written out whole, the tag would be an item of this repository
    let tag = format!("// [{}:app/fr-001#1]\n", "test");
    project.write("tests/it.rs", tag + "#[test]\nfn works() {}\n");
    project.write(
        "target/nextest/default/junit.xml",
        "<testsuites timestamp=\"2999-01-01T00:00:00Z\"><testsuite name=\"app::it\">\
         <testcase name=\"works\"><failure/></testcase></testsuite></testsuites>",
    );
    project
}

/// Load `text` as the file of a repository that has nothing else.
fn parse(format: Format, text: &str) -> (Sandbox, Codeowners) {
    let repository = Sandbox::new();
    repository.write("CODEOWNERS", text);
    let settings = config::Codeowners {
        enabled: true,
        format: Some(format),
        path: None,
    };
    let owners = Codeowners::load(&Project::at(repository.path()), &settings).unwrap();
    (repository, owners)
}

/// The owners of a path as `section: @a @b`, one string for each section.
fn owners(format: Format, text: &str, path: &str) -> Vec<String> {
    let (repository, codeowners) = parse(format, text);
    let Some(ownership) = codeowners.of(repository.path(), path) else {
        return Vec::new();
    };
    assert_eq!(ownership.path, path);
    let entries = ownership.entries.into_iter();
    entries
        .map(|entry| {
            let section = entry.section.map_or(String::new(), |name| name + ": ");
            section + &entry.owners.join(" ")
        })
        .collect()
}

#[track_caller]
fn assert_matches(format: Format, pattern: &str, matching: &[&str], others: &[&str]) {
    let text = format!("{pattern} @a\n");
    for (paths, expected) in [(matching, &["@a"][..]), (others, &[])] {
        for path in paths {
            assert_eq!(owners(format, &text, path), expected, "{pattern} on {path}");
        }
    }
}

/// Lines and messages of the diagnostics.
fn diagnostics(format: Format, text: &str) -> Vec<(usize, String)> {
    let (_, codeowners) = parse(format, text);
    let diagnostics = codeowners.source.diagnostics.into_iter();
    diagnostics.map(|d| (d.line.unwrap(), d.message)).collect()
}

/// The owners of the only finding of `lint`, without sections.
#[track_caller]
fn lint_owners(project: &Sandbox, args: &[&str]) -> Value {
    let report = project.run(&[args, &["lint", "--json"]].concat()).json();
    report["findings"][0]["ownership"]["entries"][0]["owners"].clone()
}

#[track_caller]
fn assert_contains(text: &str, parts: &[&str]) {
    for part in parts {
        assert!(text.contains(part), "{part} missing in:\n{text}");
    }
}

// [test:codeowners/fr-001#1]
mod the_settings {
    use super::*;

    #[test]
    fn select_the_platform_for_each_profile() {
        let config = format!("{GITHUB}[profiles.ci.reports.codeowners]\nformat = \"gitlab\"\n");
        let project = defective(&config);
        project.write(".github/CODEOWNERS", "* @on-github\n");
        project.write(".gitlab/CODEOWNERS", "* @on-gitlab\n");
        assert_eq!(lint_owners(&project, &[]), json!(["@on-github"]));
        let ci = ["--profile", "ci"];
        assert_eq!(lint_owners(&project, &ci), json!(["@on-gitlab"]));

        let result = project.run(&["--profile", "ci", "check"]);
        let shown = "reports.codeowners.enabled = true, reports.codeowners.format = \"gitlab\"\n";
        assert_contains(result.stdout(), &[shown]);
    }

    #[test]
    fn are_off_unless_enabled() {
        for config in ["", "[reports.codeowners]\nformat = \"github\"\n"] {
            let project = defective(config);
            project.write("CODEOWNERS", "* @a\n");
            assert_eq!(lint_owners(&project, &[]), Value::Null);
        }
        let off = format!("{GITHUB}[profiles.ci.reports.codeowners]\nenabled = false\n");
        let project = defective(&off);
        project.write("CODEOWNERS", "* @a\n");
        assert_eq!(lint_owners(&project, &[]), json!(["@a"]));
        assert_eq!(lint_owners(&project, &["--profile", "ci"]), Value::Null);
    }

    #[test]
    fn are_refused_with_a_mistake() {
        let broken = "[reports.codeowners]\n";
        for (settings, place, cause) in [
            ("format = \"bitbucket\"\n", ":2:10: ", "`bitbucket`"),
            ("path = \"../CODEOWNERS\"\n", ":2:8: ", "`../CODEOWNERS`"),
            ("path = \"/etc/passwd\"\n", ":2:8: ", "`/etc/passwd`"),
            ("path = \"\"\n", ":2:8: ", "inside the repository"),
            ("enabled = true\n", ": ", "without a format"),
        ] {
            let project = defective(&format!("{broken}{settings}"));
            for command in ["lint", "trace", "verify", "check"] {
                let result = project.run(&[command]);
                let message = result.assert_code(2).stderr();
                assert_contains(message, &[&format!("{CONFIG}{place}"), cause]);
            }
        }
        // the profile that is not selected
        let project = defective("[profiles.ci.reports.codeowners]\nenabled = true\n");
        let result = project.run(&["lint"]);
        assert_contains(result.assert_code(2).stderr(), &["profile ci"]);
    }
}

// [test:codeowners/fr-002#1]
mod the_file {
    use super::*;

    #[test]
    fn is_the_first_one_in_the_order_of_the_platform() {
        for (config, order) in [
            (
                GITHUB,
                [".github/CODEOWNERS", "CODEOWNERS", "docs/CODEOWNERS"],
            ),
            (
                GITLAB,
                ["CODEOWNERS", "docs/CODEOWNERS", ".gitlab/CODEOWNERS"],
            ),
        ] {
            let project = defective(config);
            for (index, file) in order.iter().enumerate().rev() {
                project.write(file, format!("* @owner{index}\n"));
                let report = project.run(&["lint", "--json"]).json();
                assert_eq!(report["codeowners"]["file"], *file);
                let owner = json!([format!("@owner{index}")]);
                assert_eq!(lint_owners(&project, &[]), owner);
            }
        }
    }

    #[test]
    fn can_be_configured() {
        let project = defective(&format!("{GITLAB}path = \"owners/gitlab\"\n"));
        project.write("CODEOWNERS", "* @standard\n");
        project.write("owners/gitlab", "* @configured\n");
        assert_eq!(lint_owners(&project, &[]), json!(["@configured"]));
        let result = project.run(&["check"]);
        let shown = "reports.codeowners.path = \"owners/gitlab\"\n";
        assert_contains(result.stdout(), &[shown]);
    }
}

// [test:codeowners/fr-003#1]
#[test]
fn paths_start_at_the_root_of_the_repository() {
    // a worktree has a file instead of the directory
    for git in [".git/HEAD", ".git"] {
        let repository = Sandbox::new();
        repository.write(git, "");
        repository.write("CODEOWNERS", "/app/specs/ @specs\n/app/src/ @src\n");
        repository.write("app/specknit.toml", GITHUB);
        repository.write("app/CODEOWNERS", "* @wrong\n");
        repository.write(
            "app/specs/001-app/spec.md",
            "- **FR-001**: Sign in.\n\n`req:app/fr-002#1`\n\nNeeds: impl\n",
        );
        repository.write("app/src/deep/notes.txt", "");
        for dir in ["app", "app/src/deep"] {
            let report = repository.run_in(dir, &["lint", "--json"]).json();
            let ownership = &report["findings"][0]["ownership"];
            assert_eq!(ownership["path"], "app/specs/001-app/spec.md");
            assert_eq!(ownership["entries"][0]["owners"], json!(["@specs"]));

            // the trace shows places relative to the working directory
            let html = ["trace", "--html-report", "r.html"];
            repository.run_in(dir, &html).assert_code(1);
            let html = repository.read(format!("{dir}/r.html"));
            assert_contains(&html, &["<code>@specs</code>"]);
        }
    }
}

// [test:codeowners/fr-004#1]
mod github {
    use super::*;

    fn matches(pattern: &str, matching: &[&str], others: &[&str]) {
        assert_matches(Format::Github, pattern, matching, others);
    }

    #[test]
    fn patterns_are_those_of_gitignore() {
        matches("*", &["a", ".a", "a/b/c.md"], &[]);
        matches("*.js", &["a.js", "x/y/a.js", "x.js/a"], &["a.jsx", "js"]);
        matches("/*", &["a.md"], &["docs/a.md"]);
        matches("docs/*", &["docs/a.md"], &["docs/x/a.md", "x/docs/a.md"]);
        matches("apps/", &["apps/a", "x/apps/y/a"], &["apps", "myapps/a"]);
        matches("/docs/", &["docs/a", "docs/x/a"], &["x/docs/a", "docs"]);
        matches("**/logs", &["logs", "logs/a", "x/y/logs/a"], &["xlogs"]);
        matches(
            "/apps/github",
            &["apps/github/a", "apps/github"],
            &["apps/githubs"],
        );
        matches("docs", &["docs", "docs/a", "x/docs/a"], &["docs.md"]);
        matches("/docs/**", &["docs/a", "docs/x/a"], &["docs", "x/docs/a"]);
        matches("a/**/b", &["a/b", "a/x/y/b", "a/b/c"], &["ab", "x/a/b"]);
        matches("a?c", &["abc", "x/abc"], &["ac", "a/c", "abbc"]);
        matches("/Docs/", &["Docs/a"], &["docs/a"]);
        matches("a+(b).md", &["a+(b).md"], &["aab.md"]);
        matches(r"/my\ docs/", &["my docs/a"], &["my/a", "docs/a"]);
    }

    #[test]
    fn the_last_matching_rule_counts_with_all_its_owners() {
        let text = "# default\n* @one @org/team # reviewers @nobody\n*.js @js me@example.com\n\
                    /apps/ @apps\n/apps/github\n";
        let owners = |path| owners(Format::Github, text, path);
        assert_eq!(owners("README.md"), ["@one @org/team"]);
        assert_eq!(owners("src/a.js"), ["@js me@example.com"]);
        assert_eq!(owners("apps/a.js"), ["@apps"]);
        assert!(owners("apps/github/a.js").is_empty());
    }

    #[test]
    fn sections_do_not_exist() {
        let text = "* @a\n[Docs] @b\n*.md @c\n";
        assert_eq!(owners(Format::Github, text, "a.md"), ["@c"]);
        assert_eq!(owners(Format::Github, text, "a.rs"), ["@a"]);
    }
}

// [test:codeowners/fr-005#1]
mod gitlab {
    use super::*;

    fn matches(pattern: &str, matching: &[&str], others: &[&str]) {
        assert_matches(Format::Gitlab, pattern, matching, others);
    }

    #[test]
    fn patterns_are_those_of_fnmatch() {
        matches("*", &["a", ".a", "x/y/.a"], &[]);
        matches(
            "README.md",
            &["README.md", "x/y/README.md"],
            &["README.mdx"],
        );
        matches("/README.md", &["README.md"], &["x/README.md"]);
        matches("in/a.md", &["in/a.md", "x/in/a.md"], &["xin/a.md"]);
        matches("/docs/", &["docs/a", "docs/x/.a"], &["x/docs/a"]);
        matches("docs/", &["docs/a", "x/docs/y/a"], &["docs"]);
        // unlike GitHub, neither of these covers everything below
        matches("/docs", &["docs"], &["docs/a"]);
        matches("/docs/**", &["docs/a"], &["docs/x/a"]);
        matches("/docs/*", &["docs/a"], &["docs/x/a"]);
        matches("/docs/**/*", &["docs/a", "docs/x/y/a"], &["a"]);
        matches("/docs/**/a.md", &["docs/a.md", "docs/x/y/a.md"], &["a.md"]);
        matches("/docs/*spec*", &["docs/a_spec.rb"], &["docs/x/spec"]);
        matches("/[a-c]?.md", &["b1.md"], &["d1.md", "b.md"]);
        matches("/x[!a]y", &["xby"], &["xay", "x/y"]);
        matches(r"/\[a]", &["[a]"], &["a"]);
        matches(r"\#a", &["#a", "x/#a"], &["a"]);
        matches(r"/my\ docs/*.md", &["my docs/a.md"], &["my", "docs/a.md"]);
    }

    #[test]
    fn each_section_has_its_own_last_match() {
        let text = "* @admin\n\n[README Owners]\nREADME.md @user1 @user2\n\
                    internal/README.md @user4\n\n[README other owners]\nREADME.md @user3\n";
        let owners = |path| owners(Format::Gitlab, text, path);
        assert_eq!(
            owners("README.md"),
            [
                "@admin",
                "README Owners: @user1 @user2",
                "README other owners: @user3"
            ]
        );
        assert_eq!(
            owners("internal/README.md"),
            [
                "@admin",
                "README Owners: @user4",
                "README other owners: @user3"
            ]
        );
        assert_eq!(owners("src/a.rs"), ["@admin"]);
    }

    #[test]
    fn a_heading_gives_default_owners() {
        let text = "[Docs][2] @docs-team @group/sub\ndocs/\nREADME.md @me\n\
                    ^[Database] @db\nmodel/\n\
                    [DOCS] @late\n*.txt\n";
        let owners = |path| owners(Format::Gitlab, text, path);
        assert_eq!(owners("docs/a"), ["Docs: @docs-team @group/sub"]);
        assert_eq!(owners("README.md"), ["Docs: @me"]);
        // the same section again, with other default owners
        assert_eq!(owners("docs/a.txt"), ["Docs: @late"]);
        assert_eq!(owners("model/a.txt"), ["Docs: @late", "Database: @db"]);
    }

    #[test]
    fn an_exclusion_is_final_in_its_section() {
        let text = "* @default\n!*.rb\n/special/*.rb @late\n[Ruby]\n*.rb @ruby\n!/config/**/*.rb\n";
        let owners = |path| owners(Format::Gitlab, text, path);
        assert_eq!(owners("a.py"), ["@default"]);
        assert_eq!(owners("special/a.rb"), ["Ruby: @ruby"]);
        assert!(owners("config/x/a.rb").is_empty());
    }

    #[test]
    fn owners_can_be_roles_groups_and_addresses() {
        let text = "* @@maintainer @a/b/c me@example.com @a/b/c\n";
        let expected = ["@@maintainer @a/b/c me@example.com"];
        assert_eq!(owners(Format::Gitlab, text, "a"), expected);
    }
}

// [test:codeowners/fr-006#1]
mod a_broken_file {
    use super::*;

    #[test]
    fn keeps_the_rules_that_github_would_use() {
        let text = "* @a\n!*.md @b\n[ab].md @b\n\\#x @b\n***/x @b\n*.md b\n*.md @b, @c\n/ok @d\n";
        let found = diagnostics(Format::Github, text);
        let lines: Vec<_> = found.iter().map(|(line, _)| *line).collect();
        assert_eq!(lines, [2, 3, 4, 5, 6, 7], "{found:?}");
        assert_contains(&found[4].1, &["GitHub skips this line", "\"b\""]);
        assert_eq!(owners(Format::Github, text, "a.md"), ["@a"]);
        assert_eq!(owners(Format::Github, text, "ok"), ["@d"]);
    }

    #[test]
    fn keeps_the_owners_that_gitlab_would_use() {
        let text =
            "/a @group user @me\n/b\n[Docs\n/c @c\n[Team]] @t\n/d\n[] @e\n/[x @e\n/f nobody\n";
        let found = diagnostics(Format::Gitlab, text);
        let lines: Vec<_> = found.iter().map(|(line, _)| *line).collect();
        assert_eq!(lines, [1, 2, 3, 5, 6, 7, 8, 9, 9], "{found:?}");
        assert_contains(&found[0].1, &["\"user\""]);
        let owners = |path| owners(Format::Gitlab, text, path);
        assert_eq!(owners("a"), ["@group @me"]);
        assert!(owners("b").is_empty());
        // the heading is ignored, the rule after it is not
        assert_eq!(owners("c"), ["@c"]);
        assert!(owners("f").is_empty());
    }

    #[test]
    fn is_named_on_the_error_stream_and_in_the_reports() {
        let project = defective(GITHUB);
        project.write("CODEOWNERS", "* @a\n!*.md @b\n");
        for command in COMMANDS {
            let result = project.run(&[command, "--html-report", "r.html"]);
            let message = "GitHub skips this line: a pattern cannot be negated";
            let expected = format!("warning: CODEOWNERS:2: {message}");
            assert_contains(result.assert_code(1).stderr(), &[&expected]);
            let html = project.read("r.html");
            assert_contains(&html, &["<code>CODEOWNERS:2</code>", message]);
            assert_contains(&html, &["<code>@a</code>"]);
        }
        for command in ["lint", "verify"] {
            let report = project.run(&[command, "--json"]).json();
            assert_eq!(report["codeowners"]["diagnostics"][0]["line"], 2);
        }
    }

    #[test]
    fn may_be_missing_or_unreadable() {
        let missing = defective(GITLAB);
        let configured = defective(&format!("{GITHUB}path = \"owners\"\n"));
        let directory = defective(&format!("{GITHUB}path = \"src\"\n"));
        let large = defective(GITHUB);
        large.write("CODEOWNERS", "* @a\n".repeat(700_000));
        for (project, message) in [
            (missing, "docs/CODEOWNERS, .gitlab/CODEOWNERS"),
            (configured, "owners: the file does not exist"),
            (directory, "src: cannot read the file"),
            (large, "CODEOWNERS: GitHub ignores the file"),
        ] {
            for command in COMMANDS {
                let result = project.run(&[command, "--html-report", "r.html"]);
                assert_contains(result.assert_code(1).stderr(), &["warning: ", message]);
            }
            assert_eq!(lint_owners(&project, &[]), Value::Null);
        }
    }

    #[test]
    #[cfg(unix)]
    fn may_be_a_link_out_of_the_repository() {
        let outside = Sandbox::new();
        outside.write("secret", "* @a\n");
        let project = defective(GITHUB);
        let link = project.path().join("CODEOWNERS");
        std::os::unix::fs::symlink(outside.path().join("secret"), link).unwrap();
        let result = project.run(&["lint"]);
        assert_contains(result.assert_code(1).stderr(), &["leads out"]);
        assert_eq!(lint_owners(&project, &[]), Value::Null);
    }
}

// [test:codeowners/fr-007#1]
mod owners_are_shown {
    use super::*;

    const OWNERS: &str = "[Specs] @spec-team\n/specs/\n[<Tests>]\n/tests/ @testers\n";

    fn project() -> Sandbox {
        let project = defective(GITLAB);
        project.write(".gitlab/CODEOWNERS", OWNERS);
        project
    }

    #[test]
    fn in_json() {
        let project = project();
        let source = json!({"format": "gitlab", "file": ".gitlab/CODEOWNERS", "diagnostics": []});
        let ownership = |path: &str, section: &str, owner: &str, line: usize| {
            let entry = json!({"section": section, "owners": [owner], "line": line});
            json!({"path": path, "entries": [entry]})
        };
        let lint = project.run(&["lint", "--json"]).json();
        assert_eq!(lint["codeowners"], source);
        let expected = ownership(SPEC, "Specs", "@spec-team", 2);
        assert_eq!(lint["findings"][0]["ownership"], expected);

        let verify = project.run(&["verify", "--json"]).json();
        assert_eq!(verify["codeowners"], source);
        let expected = ownership("tests/it.rs", "<Tests>", "@testers", 4);
        assert_eq!(verify["tags"][0]["ownership"], expected);
    }

    #[test]
    fn in_html() {
        let project = project();
        for (command, section, owner) in [
            ("lint", "Specs", "@spec-team"),
            ("trace", "Specs", "@spec-team"),
            ("verify", "&lt;Tests&gt;", "@testers"),
        ] {
            let args = [command, "--html-report", "r.html"];
            project.run(&args).assert_code(1);
            // MiniJinja escapes slashes too
            let html = project.read("r.html").replace("&#x2f;", "/");
            assert_contains(
                &html,
                &[
                    "Owners: <code>.gitlab/CODEOWNERS</code>, format <code>gitlab</code>",
                    "<th>Owners</th>",
                    &format!("{section}:</span> <code>{owner}</code>"),
                ],
            );
            assert_eq!(html.matches("<code>@").count(), 1, "{html}");
        }
    }

    #[test]
    fn for_problems_of_the_trace() {
        let project = project();
        // flashtrace takes the patterns above for the start of a comment, so
        // written out whole, this would be a forwarding of this repository
        let forward = format!("`[{}:app/fr-001#7 --> dsn:app/a#1]`\n", "req");
        let plan = format!("`dsn:app/a#1`\n\n{forward}");
        project.write("specs/001-app/plan.md", plan);
        project.run(&["trace", "--html-report", "r.html"]);
        let html = project.read("r.html");
        let (_, problems) = html.split_once("<h2>Problems</h2>").unwrap();
        let (problems, _) = problems.split_once("</table>").unwrap();
        assert_contains(problems, &["<code>@spec-team</code>"]);
    }

    #[test]
    fn for_the_spec_when_a_finding_is_about_a_directory() {
        let project = defective(GITHUB);
        project.write("CODEOWNERS", "spec.md @writers\n");
        project.write(SPEC, "");
        project.write("specs/002-app/spec.md", "");
        let report = project.run(&["lint", "--json"]).json();
        let finding = &report["findings"][0];
        assert_eq!(finding["file"], "specs/002-app");
        let ownership = &finding["ownership"];
        assert_eq!(ownership["path"], "specs/002-app/spec.md");
        assert_eq!(ownership["entries"][0]["owners"], json!(["@writers"]));
    }

    #[test]
    fn unless_nothing_matches() {
        let project = defective(GITHUB);
        project.write("CODEOWNERS", "/elsewhere/ @a\n");
        for (command, findings) in [("lint", "findings"), ("verify", "tags")] {
            let report = project.run(&[command, "--json"]).json();
            assert!(report[findings][0].get("ownership").is_none(), "{report}");
        }
    }
}

// [test:codeowners/fr-008#1]
#[test]
fn owners_change_neither_outcomes_nor_other_output() {
    let without = defective("");
    let with = defective(GITHUB);
    let broken = defective(GITHUB);
    with.write("CODEOWNERS", "* @a\n");
    broken.write("CODEOWNERS", "* @a\n!x\n");
    for args in [
        &["lint"][..],
        &["trace"],
        &["trace", "--json"],
        &["trace", "--feature", "app"],
        &["trace", "--feature", "app", "--json"],
        &["verify"],
    ] {
        let expected = without.run(args);
        assert_eq!(expected.stderr(), "");
        for project in [&with, &broken] {
            let result = project.run(args);
            assert_eq!(result.stdout(), expected.stdout());
            assert_eq!(result.code(), expected.code());
        }
        assert_eq!(with.run(args).stderr(), "");
    }

    // a problem with the file alone is no defect
    broken.write(SPEC, "");
    broken.run(&["lint"]).assert_code(0);

    // while it is disabled, the file is not even mentioned
    without.write("CODEOWNERS", "!x\n");
    for command in COMMANDS {
        let args = [command, "--html-report", "r.html"];
        assert_eq!(without.run(&args).stderr(), "");
        assert!(!without.read("r.html").contains("Owners"));
    }
    for command in ["lint", "verify"] {
        let json = without.run(&[command, "--json"]);
        assert!(!json.stdout().contains("owners"), "{json}");
    }
}
