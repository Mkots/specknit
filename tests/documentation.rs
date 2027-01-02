//! The documentation in `docs/` against the repository and against specknit
//! itself. Its pages on the website are tested in `site/tests/docs.spec.ts`.

mod common;

use std::path::{Component, Path, PathBuf};

use common::example::{commit, edit, git, repository};
use common::report::Report;
use common::review::approve;
use common::rewrite::{remove, target};
use common::team::Team;
use common::{CliResult, Sandbox, dependency_case, tag};
use minisign::{KeyAlgorithm, KeyPair};
use specknit::cli::areas::AREAS;
use specknit::runners::real;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const WEBSITE: &str = "https://mkots.github.io/specknit/docs/";
const REPOSITORY: &str = "https://github.com/Mkots/specknit";

fn read(file: &str) -> String {
    std::fs::read_to_string(Path::new(ROOT).join(file))
        .unwrap_or_else(|error| panic!("cannot read {file}: {error}"))
}

/// The pages, as paths from the root of the repository.
fn pages() -> Vec<String> {
    let mut pages = Vec::new();
    let mut directories = vec![PathBuf::from("docs")];
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(Path::new(ROOT).join(&directory)).unwrap() {
            let entry = entry.unwrap();
            let path = directory.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                directories.push(path);
            } else {
                pages.push(path.to_str().unwrap().to_string());
            }
        }
    }
    pages.sort();
    assert!(pages.len() > 25, "{pages:?}");
    pages
}

/// A block of code, with the language after its fence.
struct Block {
    language: String,
    text: String,
}

/// The text of a document without its blocks of code, and these.
fn split(document: &str) -> (String, Vec<Block>) {
    let (mut text, mut blocks) = (String::new(), Vec::new());
    let mut open: Option<Block> = None;
    for line in document.lines() {
        let fence = line.trim_start().strip_prefix("```");
        match (&mut open, fence) {
            (None, Some(language)) => {
                open = Some(Block {
                    language: language.to_string(),
                    text: String::new(),
                });
            }
            (None, None) => text += &format!("{line}\n"),
            (Some(_), Some(_)) => blocks.extend(open.take()),
            (Some(block), None) => block.text += &format!("{line}\n"),
        }
    }
    assert!(open.is_none(), "a block of code is not closed: {document}");
    (text, blocks)
}

/// The anchors that GitHub and the website make from the headings.
fn anchors(document: &str) -> Vec<String> {
    let (text, _) = split(document);
    let headings = text.lines().filter_map(|line| {
        let title = line.trim_start_matches('#');
        (title.len() < line.len()).then(|| title.strip_prefix(' '))?
    });
    headings
        .map(|title| {
            title
                .to_lowercase()
                .chars()
                .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
                .map(|c| if c == ' ' { '-' } else { c })
                .collect()
        })
        .collect()
}

/// The targets of the links, also of those in a table.
fn links(document: &str) -> Vec<String> {
    let (text, _) = split(document);
    let after = text.split("](").skip(1);
    after
        .filter_map(|rest| Some(rest.split_once(')')?.0.to_string()))
        .collect()
}

/// The file and the section that a link leads to, if they are in this repository.
fn target_of(from: &str, link: &str) -> Option<(String, Option<String>)> {
    let (path, section) = match link.split_once('#') {
        Some((path, section)) => (path, Some(section.to_string())),
        None => (link, None),
    };
    if let Some(page) = path.strip_prefix(WEBSITE) {
        let page = page.trim_end_matches('/');
        let file = if page.is_empty() { "README" } else { page };
        return Some((format!("docs/{file}.md"), section));
    }
    if path == REPOSITORY && section.is_some() {
        return Some(("README.md".to_string(), section));
    }
    for view in ["blob", "tree"] {
        if let Some(file) = path.strip_prefix(&format!("{REPOSITORY}/{view}/main/")) {
            return Some((file.to_string(), section));
        }
    }
    if path.contains("://") {
        return None;
    }
    if path.is_empty() {
        return Some((from.to_string(), section));
    }
    let mut resolved = PathBuf::new();
    for part in Path::new(from).parent().unwrap().join(path).components() {
        match part {
            Component::ParentDir => {
                assert!(resolved.pop(), "{link} in {from} leaves the repository")
            }
            part => resolved.push(part),
        }
    }
    Some((resolved.to_str().unwrap().to_string(), section))
}

// [test:documentation/fr-002#1]
#[test]
fn every_link_leads_somewhere() {
    let mut documents = pages();
    for file in [
        "README.md",
        "CONTRIBUTING.md",
        "SECURITY.md",
        "examples/postgres-migrations/README.md",
        "examples/turborepo/README.md",
        "npm/launcher/README.md",
        "packages/playwright/README.md",
        "packages/vitest/README.md",
        "schemas/README.md",
    ] {
        documents.push(file.to_string());
    }
    let (mut broken, mut sections) = (Vec::new(), 0);
    for document in &documents {
        for link in links(&read(document)) {
            let Some((file, section)) = target_of(document, &link) else {
                continue;
            };
            let path = Path::new(ROOT).join(&file);
            let there = path.exists();
            // GitHub shows the README of a directory.
            let file = if path.is_dir() {
                format!("{file}/README.md")
            } else {
                file
            };
            let found = there
                && section.is_none_or(|section| {
                    sections += 1;
                    anchors(&read(&file)).contains(&section)
                });
            if !found {
                broken.push(format!("{document}: {link}"));
            }
        }
    }
    assert!(broken.is_empty(), "{broken:#?}");
    assert!(sections > 50, "{sections}");
}

/// The headings of the README of 0.3.0, which other places link to.
const OLD_SECTIONS: &[&str] = &[
    "specknit",
    "why-specknit",
    "quick-start",
    "example",
    "specknit-or-spec-kit",
    "the-whole-workflow",
    "install",
    "without-nodejs",
    "how-requirements-are-written",
    "commands",
    "dependencies-between-features",
    "before-and-after-a-change",
    "review-a-change",
    "files-without-a-requirement",
    "approvals",
    "a-fresh-session",
    "stack-and-decisions",
    "upgrades",
    "what-specknit-is-responsible-for",
    "several-agents",
    "order-of-tasks",
    "implementation-loop",
    "test-results",
    "rust",
    "execution-evidence",
    "vitest-and-playwright",
    "several-reports",
    "focused-test-runs",
    "matrix",
    "scenarios",
    "reviews-of-scenarios",
    "review-of-assertions",
    "what-a-test-relies-on",
    "edge-cases",
    "from-an-existing-application-to-a-new-one",
    "baseline",
    "export",
    "parity",
    "one-gate",
    "only-what-a-change-affects",
    "configuration",
    "monorepos",
    "reports",
    "code-owners",
    "developing-specknit",
    "license",
];

// [test:documentation/fr-003#2]
#[test]
fn old_sections_of_the_readme_lead_on() {
    let readme = read("README.md");
    let headings = anchors(&readme);
    for old in OLD_SECTIONS {
        let anchor = format!("<a id=\"{old}\"></a>[");
        // An anchor belongs to the link after it.
        let link = readme.split_once(&anchor).and_then(|(_, rest)| {
            let (_, target) = rest.split_once("](")?;
            Some(target.starts_with("docs/"))
        });
        let heading = headings.iter().any(|name| name == old);
        assert!(heading || link == Some(true), "{old} is gone");
        assert!(!heading || link.is_none(), "{old} is there twice");
    }
}

// [test:documentation/fr-009#1]
mod the_readme {
    use super::*;

    #[test]
    fn is_an_introduction() {
        let readme = read("README.md");
        let lines = readme.lines().count();
        assert!(lines <= 250, "{lines} lines, move the details to docs/");
        let parts = [
            "\n## Why specknit\n",
            "\n## Quick start\n",
            "\n## Example\n",
            "\n## Install\n",
            "\n## Commands\n",
            "\n## Documentation\n",
            // What it shows is compared with specknit below.
            "\n✘ impl:greeting/fr-001#1",
            "npm install -g specknit",
            "](docs/README.md)",
        ];
        for part in parts {
            assert!(readme.contains(part), "{part:?} is missing");
        }
    }

    #[test]
    fn lists_every_command_in_its_area() {
        /// The commands in the tables, with whether their first row says since when.
        fn rows(text: &str) -> Vec<(&str, bool)> {
            let mut rows: Vec<(&str, bool)> = Vec::new();
            for line in text.lines() {
                let Some(row) = line.strip_prefix("| `specknit ") else {
                    continue;
                };
                let name = row.split([' ', '`']).next().unwrap();
                let purpose = row.split(" | ").nth(1).unwrap();
                if !rows.iter().any(|(other, _)| *other == name) {
                    let new = purpose.trim_start_matches('*').starts_with("Since ");
                    rows.push((name, new));
                }
            }
            rows
        }
        let (readme, reference) = (read("README.md"), read("docs/reference/commands.md"));
        let marked = rows(&reference);
        let mut listed = 0;
        for area in &AREAS {
            let (_, text) = readme
                .split_once(&format!("\n**{}**: ", area.name))
                .unwrap();
            let text = text.split("\n**").next().unwrap();
            let shown = rows(text);
            let names: Vec<_> = shown.iter().map(|(name, _)| *name).collect();
            assert_eq!(names, area.commands, "{}", area.name);
            for row in &shown {
                assert!(marked.contains(row), "{row:?} differs in the reference");
            }
            listed += shown.len();
        }
        let all = readme
            .lines()
            .filter(|line| line.starts_with("| `specknit "));
        assert_eq!(all.count(), listed, "a command is there twice");
    }
}

// [test:areas/fr-004#1]
#[test]
fn the_checks_need_no_skills() {
    let project = Sandbox::new();
    let guide = read("docs/guides/without-the-skills.md");
    for block in split(&guide).1 {
        let file = match block.language.as_str() {
            "markdown" => "specs/greeting.md",
            "ts" => {
                let first = block.text.lines().next().unwrap();
                first.strip_prefix("// ").unwrap()
            }
            _ => continue,
        };
        project.write(file, &block.text);
    }
    let test = "src/greeting.test.ts";
    Report::new("vitest", "unit", ".")
        .test(&project, test, "greets by name", "passed")
        .write(&project);
    for name in [".specify", ".claude"] {
        assert!(!project.path().join(name).exists());
    }
    for command in ["lint", "trace", "verify", "gate"] {
        assert!(guide.contains(&format!("specknit {command}")), "{command}");
        project.run(&[command]).assert_code(0);
    }

    // They do not pass because they looked at nothing.
    edit(&project, "specs/greeting.md", "by-name#1", "by-name#2");
    for command in ["trace", "gate"] {
        project.run(&[command]).assert_code(1);
    }
}

/// The words of a command in the documentation, without its placeholders for
/// something optional.
fn words(command: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut quote = None;
    for c in command.chars() {
        match (quote, c) {
            (None, '#') if words.last().is_some_and(String::is_empty) => break,
            (None, '"' | '\'') => quote = Some(c),
            (None, '<') => quote = Some('>'),
            (Some(end), c) if c == end => quote = None,
            (None, '[' | ']') => {}
            (None, ' ') => words.push(String::new()),
            _ => words.last_mut().unwrap().push(c),
        }
    }
    words.retain(|word| !word.is_empty() && word != "...");
    for word in &mut words {
        // stands for a number
        if word == "N" {
            *word = "1".to_string();
        }
    }
    words
}

/// The commands in a page: lines of scripts and workflows, and code in the text.
fn commands(document: &str) -> Vec<String> {
    let (text, blocks) = split(document);
    let mut commands: Vec<String> = Vec::new();
    for block in blocks {
        if !matches!(block.language.as_str(), "sh" | "yaml") {
            continue;
        }
        for line in block.text.lines() {
            let line = line.trim_start().trim_start_matches("- ");
            let line = line.trim_start_matches("run: ");
            if line.starts_with("specknit ") {
                commands.push(line.to_string());
            }
        }
    }
    let code = text.split('`').skip(1).step_by(2);
    let code = code.map(|code| code.replace('\n', " "));
    commands.extend(code.filter(|code| code.starts_with("specknit ")));
    commands
}

/// A page, the start of an output in it, and what makes this output.
type Output = (&'static str, &'static str, fn() -> CliResult);

// [test:documentation/fr-004#1]
mod the_examples {
    use super::*;

    #[test]
    fn are_commands_of_the_program() {
        let sandbox = Sandbox::new();
        let (mut refused, mut checked) = (Vec::new(), 0);
        for page in pages() {
            for command in commands(&read(&page)) {
                let mut args = words(&command);
                args.remove(0);
                // The text can name an option without its value.
                if args.last().is_some_and(|last| last == "--base") {
                    args.push("main".to_string());
                }
                // The rest of the arguments is read before the help is shown.
                args.push("--help".to_string());
                let args: Vec<_> = args.iter().map(String::as_str).collect();
                let result = sandbox.run(&args);
                if result.code() != 0 {
                    refused.push(format!("{page}: {command}\n{}", result.stderr()));
                }
                checked += 1;
            }
        }
        assert!(refused.is_empty(), "{}", refused.join("\n"));
        assert!(checked > 150, "{checked}");
    }

    #[test]
    fn are_settings_that_specknit_knows() {
        let key = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519)
            .unwrap()
            .pk
            .to_base64();
        let mut checked = 0;
        for page in pages() {
            for block in split(&read(&page)).1 {
                // The first line names the file if it is another one, or says that
                // it was accepted before.
                let text = block.text.trim_start();
                let other = ["# .", "# specs/", "# before"];
                let other = other.iter().any(|start| text.starts_with(start));
                if block.language != "toml" || other {
                    continue;
                }
                let sandbox = Sandbox::new();
                sandbox.write("specknit.toml", block.text.replace("RW...", &key));
                let result = sandbox.run(&["lint"]);
                assert!(result.code() < 2, "{page}\n{}\n{result}", block.text);
                checked += 1;
            }
        }
        assert!(checked > 10, "{checked}");
    }

    #[test]
    fn are_what_specknit_prints() {
        let outputs: &[Output] = &[
            ("README.md", "✘ impl:greeting/fr-001#1", stale),
            (
                "docs/concepts/dependencies.md",
                "req:billing/fr-008#1",
                receipts,
            ),
            ("docs/concepts/dependencies.md", "flowchart LR", diagram),
            ("docs/guides/changes.md", "req:greeting/fr-001#1", edited),
            ("docs/guides/claims.md", "  billing/T001  stale", claimed),
            ("docs/guides/edit-hook.md", "Requirements that", hooked),
            (
                "docs/guides/files-without-a-requirement.md",
                "Files without",
                untraced,
            ),
            (
                "docs/guides/history.md",
                "req:auth/fr-001#3 was split",
                split_review,
            ),
            (
                "docs/guides/history.md",
                "req:auth/fr-001 does not exist",
                split_query,
            ),
            ("docs/guides/history.md", "FAIL  policy", deleted),
            ("docs/guides/order-of-tasks.md", "Ready, can start", ready),
            (
                "docs/guides/rewrite.md",
                "$ specknit baseline diff",
                rewritten,
            ),
            (
                "docs/guides/review-of-a-change.md",
                "  Made by alice",
                unreviewed,
            ),
            ("docs/guides/revisions.md", "FAIL  policy", changed_text),
            ("docs/guides/stack-and-decisions.md", "Platform", stack),
            ("docs/security/weaker-checks.md", "POLICY WEAKENED", less),
            ("docs/verification/gate.md", "FAIL  policy", declined),
            ("docs/verification/gate.md", "Evidence", declined),
            (
                "docs/verification/joint-changes.md",
                "Code and tests",
                adjusted,
            ),
            ("docs/verification/matrix.md", "Requirement  ", matrix),
            (
                "docs/verification/old-tests.md",
                "Needs attention",
                replayed,
            ),
            ("docs/verification/rust.md", "app/fr-001#1", evidence),
            ("docs/verification/scenarios.md", "? The payment", weakened),
        ];
        // What people type into Claude Code, and trees of files
        let others = ["/specknit-", "> What", ".specify/", "specs/NNN-name/"];

        let mut documents = pages();
        documents.push("README.md".to_string());
        let (mut wrong, mut compared) = (Vec::new(), 0);
        for page in documents {
            for block in split(&read(&page)).1 {
                if !matches!(block.language.as_str(), "text" | "mermaid")
                    || others.iter().any(|start| block.text.starts_with(start))
                {
                    continue;
                }
                let output = outputs
                    .iter()
                    .find(|(file, start, _)| *file == page && block.text.starts_with(start));
                let Some((_, _, run)) = output else {
                    panic!("no test knows this output in {page}:\n{}", block.text);
                };
                wrong
                    .extend(not_printed(&block.text, &run()).map(|line| format!("{page}: {line}")));
                compared += 1;
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        assert_eq!(compared, outputs.len());
    }
}

/// The first line of `shown` that is not in the output, or not in this order.
fn not_printed(shown: &str, result: &CliResult) -> Option<String> {
    let mut printed = result.stdout().lines().map(str::trim_end);
    let shown = shown.lines().map(str::trim_end);
    let mut shown =
        shown.filter(|line| !line.is_empty() && line.trim() != "..." && !line.starts_with("$ "));
    let missing = shown.find(|line| !printed.any(|other| other == *line))?;
    Some(format!(
        "specknit does not print this line here: {missing}\n{result}"
    ))
}

/// A file with the code of four requirements, one of which is about the edit.
fn hooked() -> CliResult {
    let project = Sandbox::initialized();
    let texts = [
        "Sessions MUST end after an hour.",
        "Accounts MUST be locked after five attempts.",
        "Every attempt MUST be logged.",
        "Passwords MUST be hashed.",
    ];
    let (mut spec, mut code) = (String::new(), String::new());
    for (number, text) in (1..).zip(texts) {
        let id = format!("login/fr-{number:03}#1");
        spec += &format!("`req:{id}`\n\n{text}\n\nNeeds: impl\n\n");
        code += &tag(&format!("impl:{id}"));
    }
    project.write("specs/001-login/spec.md", spec);
    project.write("src/login.rs", code + "fn hash() {}\n");
    let input = r#"{"tool_input": {"file_path": "src/login.rs", "old_string": "fn hash()"}}"#;
    project.run_with_input(&["hook", "pre-tool-use"], input)
}

const GREETING: &str = "specs/001-greeting/spec.md";

/// The example after a revision was raised.
fn stale() -> CliResult {
    let project = repository();
    edit(
        &project,
        GREETING,
        "`req:greeting/fr-001#1`",
        "`req:greeting/fr-001#2`",
    );
    project.run(&["trace"])
}

/// The example after a text was changed and the revision was not.
fn edited() -> CliResult {
    let project = repository();
    edit(&project, GREETING, "are dropped", "are preserved");
    project.run(&["review", "--base", "main"])
}

/// A demanded length that changed, while the code stayed as it was.
fn changed_text() -> CliResult {
    const SPEC: &str = "specs/001-auth/spec.md";
    let project = Sandbox::initialized();
    project.write(
        "specknit.toml",
        "[policy]\nrequire_revision_on_change = true\n",
    );
    project.write(
        SPEC,
        "# Feature Specification: Auth\n\n#### FR-001: Password\n\n`req:auth/fr-001#1`\n\n\
         The password MUST have at least 8 characters.\n\nNeeds: impl\n",
    );
    project.write("src/auth.ts", tag("impl:auth/fr-001#1"));
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    edit(&project, SPEC, "8 characters", "12 characters");
    project.run(&["gate", "--revision-base", "main"])
}

/// A requirement that was split as the page records it.
fn divided() -> Sandbox {
    const SPEC: &str = "specs/001-auth/spec.md";
    let spec = |ids: &[&str]| {
        let items = ids.iter().map(|id| {
            format!("#### FR: Password\n\n`{id}`\n\nThe password MUST be good.\n\nNeeds: impl\n\n")
        });
        format!(
            "# Feature Specification: Auth\n\n{}",
            items.collect::<String>()
        )
    };
    let project = Sandbox::initialized();
    project.write(SPEC, spec(&["req:auth/fr-001#3"]));
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    project.write(SPEC, spec(&["req:auth/fr-008#1", "req:auth/fr-009#1"]));
    let (_, blocks) = split(&read("docs/guides/history.md"));
    let record = blocks.iter().find(|block| block.language == "toml");
    project.write("specs/001-auth/changes.toml", &record.unwrap().text);
    project
}

fn split_review() -> CliResult {
    divided().run(&["review", "--base", "main"])
}

fn split_query() -> CliResult {
    divided().run(&["query", "auth/fr-001"])
}

/// The same requirement deleted without a record. Another feature stays.
fn deleted() -> CliResult {
    const OTHER: &str = "# Feature Specification: Shop\n\n#### FR-001: Pay\n\n\
                         `req:shop/fr-001#1`\n\nIt MUST sell.\n\nNeeds: impl\n";
    let project = divided();
    // as before the split
    git(&project, &["checkout", "--quiet", "main", "--", "specs"]);
    std::fs::remove_file(project.path().join("specs/001-auth/changes.toml")).unwrap();
    project.write("specs/002-shop/spec.md", OTHER);
    project.write("src/shop.ts", tag("impl:shop/fr-001#1"));
    commit(&project);
    std::fs::remove_dir_all(project.path().join("specs/001-auth")).unwrap();
    project.run(&["--profile", "ci", "gate", "--base", "main"])
}

/// Code that was broken, with a test that was changed to match.
fn adjusted() -> CliResult {
    let project = adjusted_shop();
    project.run(&["impact", "--base", "origin/main"])
}

/// The same, with reports that say that the old test fails on the new code.
fn replayed() -> CliResult {
    let project = adjusted_shop();
    project.write(".gitignore", ".specknit/\n");
    commit(&project);
    let runs = [
        ("old-old", "main", "passed"),
        ("new-new", "work", "passed"),
        ("old-new", "work", "failed"),
    ];
    for (name, code, status) in runs {
        git(&project, &["switch", "--quiet", code]);
        if name == "old-new" {
            git(&project, &["restore", "--source=main", "web/shop.test.ts"]);
        }
        let report = Report::new("vitest", "web", "web")
            .test(&project, "shop.test.ts", "rejects 101", status)
            .tested(&project);
        project.write(format!(".specknit/replay/{name}/web.json"), report.text());
    }
    git(&project, &["restore", "."]);
    let results = ["--results", ".specknit/replay"];
    project.run(&[&["replay", "evaluate"], &results[..]].concat())
}

fn adjusted_shop() -> Sandbox {
    const CODE: &str = "web/shop.ts";
    const TEST: &str = "web/shop.test.ts";
    let project = Sandbox::initialized();
    project.write(
        "specs/001-shop/spec.md",
        "# Feature Specification: Shop\n\n#### FR-001: Limit\n\n`req:shop/fr-001#1`\n\n\
         The shop MUST reject amounts over 100.\n\nNeeds: impl, test\n",
    );
    let code = "export const pay = (n: number) => n <= 100;\n";
    project.write(CODE, tag("impl:shop/fr-001#1") + code);
    let test = "test(\"rejects 101\", () => {\n  expect(pay(101)).toBe(false);\n});\n";
    project.write(
        TEST,
        "import { expect, test } from \"vitest\";\nimport { pay } from \"./shop\";\n\n".to_string()
            + &tag("test:shop/fr-001#1")
            + test,
    );
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    git(
        &project,
        &["update-ref", "refs/remotes/origin/main", "main"],
    );
    git(&project, &["switch", "--quiet", "--create", "work"]);
    edit(&project, CODE, "n <= 100", "true");
    edit(&project, TEST, "toBe(false)", "toBe(true)");
    project
}

/// Settings that ask for less than those of `main`.
fn less() -> CliResult {
    let report = |source: &str, projects: &str| {
        format!(
            "[[verify.reports]]\nrunner = \"specknit\"\nsource = \"{source}\"\nprojects = [{projects}]\n"
        )
    };
    let project = Sandbox::initialized();
    let strict = "gate.require_scenarios = true\nscenarios.require_current_review = true\n";
    let both = report("e2e", "") + &report("web-e2e", "\"desktop\", \"phone\"");
    project.write("specknit.toml", strict.to_string() + &both);
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    project.write("specknit.toml", report("web-e2e", "\"desktop\""));
    project.run(&["policy", "diff", "--base", "main"])
}

fn receipts() -> CliResult {
    dependency_case("raised").run(&["query", "billing/fr-008"])
}

fn diagram() -> CliResult {
    let project = dependency_case("raised");
    project.run(&["query", "auth/fr-001", "--downstream", "--mermaid"])
}

fn untraced() -> CliResult {
    let project = Sandbox::initialized();
    project.write(
        "specs/001-reports/spec.md",
        "#### FR-001: Export\n\n`req:reports/fr-001#1`\n\nIt MUST export.\n\nNeeds: impl, test\n",
    );
    project.write("src/lib.rs", tag("impl:reports/fr-001#1"));
    project.write("tests/it.rs", tag("test:reports/fr-001#1"));
    project.write("src/legacy.rs", "fn old() {}\n");
    let export = "use std::io;\n\n\n".to_string() + &tag("impl:reports/fr-012#1");
    project.write("src/export.rs", export);
    project.run(&["untraced"])
}

/// A requirement changes that the one of the claimed task needs.
fn claimed() -> CliResult {
    let team = Team::new();
    let tasks = "seed/specs/002-billing/tasks.md";
    let text = team.dir.read(tasks);
    team.dir
        .write(tasks, text.replace("invoice.rs", "invoice.rs (FR-001)"));
    team.commit("Name the requirement");
    team.join("alice");
    let args = ["take", "billing/T001", "--request", "5f2c9a1be07d4433"];
    team.claim("alice", &args).assert_code(0);
    let spec = "seed/specs/001-login/spec.md";
    let text = team.dir.read(spec);
    team.dir.write(spec, text.replace("fr-001#1", "fr-001#2"));
    team.commit("Raise a revision");
    team.claim("alice", &["check", "5f2c9a1be07d4433-1"])
}

/// A change under the settings that the page shows.
fn unreviewed() -> CliResult {
    let project = Sandbox::initialized();
    let page = read("docs/guides/review-of-a-change.md");
    let (_, blocks) = split(&page);
    let settings = blocks.iter().find(|block| block.language == "toml");
    project.write("specknit.toml", &settings.unwrap().text);
    let commit = || {
        let who = ["-c", "user.name=alice", "-c", "user.email=alice@localhost"];
        let what = ["commit", "-q", "--no-gpg-sign", "-m", "Work"];
        for args in [&["add", "-A"][..], &[&who[..], &what].concat()] {
            project.run_program("git", args).assert_code(0);
        }
    };
    let init = ["init", "-q", "--initial-branch=main"];
    project.run_program("git", &init).assert_code(0);
    commit();
    let branch = ["switch", "-q", "--create", "work"];
    project.run_program("git", &branch).assert_code(0);
    project.write("src/card.rs", "fn pay() {}\n");
    commit();
    project.run(&["review", "check", "--trusted-base", "main"])
}

/// The task list is the one that the page shows.
fn ready() -> CliResult {
    let project = Sandbox::initialized();
    let page = read("docs/guides/order-of-tasks.md");
    let (_, blocks) = split(&page);
    let tasks = blocks.iter().find(|block| block.language == "markdown");
    project.write(
        "specs/001-shop/spec.md",
        "# Feature Specification: Shop\n\n#### FR-001: Serve\n\n`req:shop/fr-001#1`\n\n\
         The shop MUST serve.\n\nNeeds: impl\n",
    );
    let tasks = format!("# Tasks: Shop\n\n{}", tasks.unwrap().text);
    project.write("specs/001-shop/tasks.md", tasks);
    project.run(&["tasks", "ready", "--feature", "shop"])
}

fn rewritten() -> CliResult {
    let project = target();
    remove(&project, 4);
    project.run(&["baseline", "diff", "original"])
}

fn stack() -> CliResult {
    let project = Sandbox::initialized();
    project.write("Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\nrust-version = \"1.100\"\n");
    let page = read("docs/guides/stack-and-decisions.md");
    let (_, blocks) = split(&page);
    let table = blocks.iter().find(|block| block.language == "markdown");
    let text = format!("# Stack\n\n{}", table.unwrap().text);
    project.write(".specify/memory/stack.md", text);
    project.run(&["stack"])
}

fn evidence() -> CliResult {
    let project = Sandbox::copy_of("tests/fixtures/evidence/gap");
    // As if the tests had run in this directory, after all changes.
    let root = real(project.path()).display().to_string();
    let mut directories = vec![project.path().join("evidence")];
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                directories.push(path);
            } else {
                let text = std::fs::read_to_string(&path).unwrap();
                std::fs::write(&path, text.replace("/fixture", &root)).unwrap();
            }
        }
    }
    let report = project.read("junit.xml");
    let start = report.find("timestamp=\"").unwrap() + "timestamp=\"".len();
    let end = start + report[start..].find('"').unwrap();
    let report = [&report[..start], "2999-01-01T00:00:00Z", &report[end..]].concat();
    project.write("target/nextest/default/junit.xml", report);
    project.run(&["verify"])
}

const CHECKOUT: &str = "specs/001-checkout";

/// A checkout with a payment and a refusal, tested in a browser and with Vitest,
/// whose reviews are current.
fn checkout() -> Sandbox {
    let project = Sandbox::initialized();
    project.write(".gitignore", ".specknit/\n");
    project.write(
        format!("{CHECKOUT}/spec.md"),
        "# Feature Specification: Checkout\n\n\
         #### FR-001: Pay\n\n`req:checkout/fr-001#1`\n\nThe shop MUST accept a payment by card.\n\n\
         Needs: impl, test:checkout/fr-001-page\n\n\
         #### FR-002: Decline\n\n`req:checkout/fr-002#1`\n\nThe shop MUST say that a card is declined.\n\n\
         Needs: impl, test\n",
    );
    project.write(format!("{CHECKOUT}/contracts/pay.md"), "# Pay\n");
    project.write(
        "src/pay.ts",
        tag("impl:checkout/fr-001#1")
            + "export const pay = 1;\n"
            + &tag("impl:checkout/fr-002#1")
            + "export const decline = 2;\n",
    );
    project.write(
        "e2e/checkout.spec.ts",
        "import { expect, test } from '@playwright/test';\n".to_string()
            + &tag("test:checkout/fr-001-page#1")
            + "test('pays', async ({ page }) => {\n  await expect(page.getByText('Paid $10')).toBeVisible();\n});\n",
    );
    project.write(
        "test/expect.ts",
        "export function expectDeclined(result: string) {\n  if (result !== 'declined') throw new Error(result);\n}\n",
    );
    project.write(
        "test/pay.test.ts",
        "import { test } from 'vitest';\nimport { expectDeclined } from './expect';\n\n"
            .to_string()
            + &tag("test:checkout/fr-002#1")
            + "test('declines', () => {\n  expectDeclined('declined');\n});\n",
    );
    results(&project, "passed");
    project
}

fn results(project: &Sandbox, declines: &str) {
    Report::new("playwright", "e2e", ".")
        .test(project, "e2e/checkout.spec.ts", "pays", "passed")
        .write(project);
    Report::new("vitest", "unit", ".")
        .test(project, "test/pay.test.ts", "declines", declines)
        .write(project);
}

fn scenarios(project: &Sandbox, rows: &[&str]) {
    let header = "| Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |\n\
                  |---|---|---|---|---|---|---|---|";
    let rows = rows.join("\n");
    project.write(
        format!("{CHECKOUT}/scenarios.md"),
        format!("# Scenarios\n\n{header}\n{rows}\n"),
    );
}

/// One test stands for two outcomes, and was changed after the review.
fn weakened() -> CliResult {
    let project = checkout();
    scenarios(
        &project,
        &[
            "| The payment is accepted | success | yes | FR-001 | contracts/pay.md | test:checkout/fr-001-page | | no |",
            "| The receipt is shown | success | yes | FR-001 | contracts/pay.md | test:checkout/fr-001-page | | no |",
        ],
    );
    approve(&project, "checkout", "The payment is accepted");
    edit(&project, "e2e/checkout.spec.ts", "'Paid $10'", "'Paid'");
    results(&project, "passed");
    project.run(&["scenarios", "--feature", "checkout"])
}

/// A test fails after its helper was changed.
fn declined() -> CliResult {
    let project = checkout();
    let name = "The card is declined";
    scenarios(
        &project,
        &[&format!(
            "| {name} | validation | yes | FR-002 | contracts/pay.md | test:checkout/fr-002 | | no |"
        )],
    );
    let edges = project
        .run(&["edges", "--feature", "checkout", "--json"])
        .json();
    let requirements = edges["requirements"].as_array().unwrap().iter();
    let mut requirements = requirements.filter(|one| one["id"] == "req:checkout/fr-002#1");
    let fingerprint = requirements.next().unwrap()["fingerprint"]
        .as_str()
        .unwrap();
    project.write(
        format!("{CHECKOUT}/edges.md"),
        format!(
            "# Edge cases\n\n\
             | Case | Requirement | Decision | Expected | Source | Reason | Decided by | Checked against |\n\
             |---|---|---|---|---|---|---|---|\n\
             | {name} | FR-002 | accepted | It says so | spec.md | | | {fingerprint} |\n"
        ),
    );
    approve(&project, "checkout", name);
    edit(
        &project,
        "test/expect.ts",
        "throw new Error(result)",
        "return",
    );
    results(&project, "failed");
    project.run(&["gate"])
}

/// Four requirements in Rust: one test failed, and one did not run.
fn matrix() -> CliResult {
    let project = dependency_case("raised");
    project.write(
        "Cargo.toml",
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    let test = |id: &str, name: &str| format!("{}#[test]\nfn {name}() {{}}\n", tag(id));
    project.write("tests/auth.rs", test("test:auth/fr-001#3", "session"));
    project.write(
        "tests/permissions.rs",
        test("test:permissions/fr-003#1", "roles"),
    );
    project.write(
        "tests/billing.rs",
        test("test:billing/fr-007#1", "invoices") + &test("test:billing/fr-008#1", "receipts"),
    );
    project.write(
        "target/nextest/default/junit.xml",
        r#"<testsuites timestamp="2999-01-01T00:00:00Z">
             <testsuite name="app::auth"><testcase name="session"/></testsuite>
             <testsuite name="app::permissions"><testcase name="roles"><failure/></testcase></testsuite>
             <testsuite name="app::billing"><testcase name="receipts"/></testsuite>
           </testsuites>"#,
    );
    project.run(&["matrix"])
}

// [test:documentation/fr-005#1]
#[test]
fn samples_are_no_items() {
    let pages: String = pages().iter().map(|page| read(page)).collect();
    // The pages have an ID as people would write it, and a tag.
    assert!(pages.contains("\n`req:permissions/fr-003#1`\n"));
    assert!(pages.contains(&tag("impl:login/fr-001#1")));

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_specknit"))
        .args(["trace", "--json"])
        .current_dir(ROOT)
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let items = report["items"].as_array().unwrap();
    assert!(items.len() > 500, "{}", items.len());
    for item in items {
        let place = item["location"]["file"].as_str().unwrap();
        assert!(!place.starts_with("docs/"), "{item}");
    }
}
