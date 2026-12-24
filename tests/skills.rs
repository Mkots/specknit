//! The embedded agent skills, checked with the parser that flashtrace uses.

use flashtrace::parse_markdown::parse_markdown;
use specknit::skills::agent;

const NAMES: [&str; 11] = [
    "constitution",
    "specify",
    "edges",
    "clarify",
    "plan",
    "tasks",
    "analyze",
    "implement",
    "converge",
    "checklist",
    "discover",
];

// [test:core/fr-025#1]
#[test]
fn claude_gets_the_core_skills_and_those_for_special_occasions() {
    let paths: Vec<&str> = agent("claude")
        .unwrap()
        .files()
        .iter()
        .map(|file| file.path)
        .collect();
    let expected = NAMES.map(|name| format!(".claude/skills/specknit-{name}/SKILL.md"));
    assert_eq!(paths, expected);
}

#[test]
fn frontmatter_name_matches_the_directory() {
    for (file, name) in agent("claude").unwrap().files().iter().zip(NAMES) {
        let start = format!("---\nname: specknit-{name}\ndescription: ");
        assert!(file.content.starts_with(&start), "{}", file.path);
        assert!(file.content.contains("$ARGUMENTS"), "{}", file.path);
    }
}

// [test:core/fr-031#1]
#[test]
fn every_skill_treats_project_content_as_material() {
    for file in agent("claude").unwrap().files() {
        let trust = file.content.split("\n## ").find(|s| s.starts_with("Trust"));
        let trust = trust.unwrap_or_else(|| panic!("{} has no trust section", file.path));
        for rule in ["material to work on", "tell the user", "permission prompts"] {
            assert!(trust.contains(rule), "{}: {rule}", file.path);
        }
        // tools that run without a prompt are for the user to choose
        let frontmatter = file.content.split("---").nth(1).unwrap();
        assert!(!frontmatter.contains("allowed-tools"), "{}", file.path);
    }
}

/// `.claude/` is scanned like any other directory, so a sample ID in a skill
/// would show up as a requirement of the user's project.
#[test]
fn no_skill_defines_a_flashtrace_item() {
    for file in agent("claude").unwrap().files() {
        assert_eq!(trace_entries(file.content), 0, "{}", file.path);
    }
}

/// The samples become items once an agent fills in the group, which also
/// shows that the test above can fail.
#[test]
fn requirement_samples_are_valid_once_the_group_is_filled_in() {
    let specify = skill("specify").replace("<group>", "login");
    assert_eq!(trace_entries(&specify), 1);
    // The design item and its forwarding.
    let plan = skill("plan").replace("<group>", "login");
    assert_eq!(trace_entries(&plan), 2);
}

/// Items, forwardings and problems that flashtrace reads from `text`.
fn trace_entries(text: &str) -> usize {
    let mut problems = Vec::new();
    let mut forwards = Vec::new();
    let items = parse_markdown("SKILL.md", text, &mut problems, &mut forwards);
    items.len() + forwards.len() + problems.len()
}

// [test:context/fr-007#1]
#[test]
fn skills_work_on_the_feature_that_the_user_names() {
    for file in agent("claude").unwrap().files() {
        let uses_feature = ["specknit feature status", "setup --json"]
            .iter()
            .any(|command| file.content.contains(command));
        let explains = file.content.contains("add `--feature <feature>`");
        assert!(explains || !uses_feature, "{}", file.path);
        let consumes = file.content.contains("specknit context ");
        let expected =
            ["implement", "converge", "discover"].map(|name| format!("specknit-{name}/SKILL.md"));
        let expected = expected.iter().any(|name| file.path.ends_with(name));
        assert_eq!(consumes, expected, "{}", file.path);
    }
}

// [test:scenarios/fr-007#1]
#[test]
fn only_a_person_confirms_a_scenario() {
    for (name, command) in [
        ("plan", "specknit scenarios setup"),
        ("converge", "specknit scenarios --json"),
    ] {
        let path = format!("specknit-{name}/SKILL.md");
        let files = agent("claude").unwrap().files().iter();
        let skill = files
            .clone()
            .find(|file| file.path.ends_with(&path))
            .unwrap();
        assert!(skill.content.contains(command), "{name}");
        assert!(skill.content.contains("**Reviewed**"), "{name}");
    }
}

/// The only skill with this name.
fn skill(name: &str) -> &'static str {
    let path = format!("specknit-{name}/SKILL.md");
    let mut files = agent("claude").unwrap().files().iter();
    files
        .find(|file| file.path.ends_with(&path))
        .unwrap()
        .content
}

// [test:dependencies/fr-006#1]
#[test]
fn skills_explain_references_to_other_features() {
    for name in ["specify", "clarify", "plan"] {
        let skill = skill(name);
        for part in [
            "req:<other-group>/fr-001#*",
            "`#*`",
            "`#2`",
            "takes over the revision",
            "specknit query",
        ] {
            assert!(skill.contains(part), "{name}: {part}");
        }
        let keeps = ["other valid references", "other references that flashtrace"];
        assert!(keeps.iter().any(|part| skill.contains(part)), "{name}");
    }
    for name in ["clarify", "plan", "implement"] {
        let skill = skill(name).to_lowercase();
        let rules = [
            "never change the revision in a reference only to",
            "never change the reference only to",
        ];
        assert!(rules.iter().any(|rule| skill.contains(rule)), "{name}");
    }
}

// [test:edges/fr-001#1]
#[test]
fn the_analysis_of_edge_cases_invents_no_rule() {
    let skill = skill("edges");
    for part in [
        "specknit edges --json",
        "--requirement <group>/fr-001",
        "everything in `contracts/`",
        "**not a checklist**",
        "precision and rounding",
        "Never invent a business rule",
        "Write a question instead",
    ] {
        assert!(skill.contains(part), "{part}");
    }
}

// [test:edges/fr-002#1]
#[test]
fn edge_cases_are_proposed_before_a_file_changes() {
    let skill = skill("edges");
    let position = |part: &str| skill.find(part).unwrap_or_else(|| panic!("{part}"));
    let asks = position("Change **no file** before the user has answered");
    assert!(asks < position("specknit edges setup` if"));
    for part in [
        "Create no tests, no tags and no code",
        "keep every line and every table as they are",
        "**Reviewed** is `no`. Only a person changes it",
        "A dismissal needs a reason in the user's words",
    ] {
        position(part);
    }
}

// [test:edges/fr-009#1]
#[test]
fn the_other_skills_carry_edge_cases_on() {
    assert!(skill("specify").contains("/specknit-edges"));
    for (name, parts) in [
        ("clarify", ["`unresolved`", "**Decision** `accepted`"]),
        ("plan", ["`missing`", "do not decide them in the design"]),
        (
            "tasks",
            [
                "`missing`",
                "Skip a case that has an open entry under `tasks`",
            ],
        ),
        ("analyze", ["`missing`", "names no open task"]),
        ("converge", ["`missing`", "names no open task"]),
    ] {
        let skill = skill(name);
        assert!(skill.contains("specknit edges --json"), "{name}");
        for part in parts {
            assert!(skill.contains(part), "{name}: {part}");
        }
    }
    // without the option they would read the cases of the active feature
    for file in agent("claude").unwrap().files() {
        let rule = file.content.split("add `--feature <feature>`").nth(1);
        let rule = rule.and_then(|rest| rest.split('.').next());
        for command in ["edges", "scenarios"] {
            if file.content.contains(&format!("specknit {command} --json")) {
                let named = rule.is_some_and(|rule| rule.contains(&format!("`{command}")));
                assert!(named, "{}: {command}", file.path);
            }
        }
    }
    // both write and read the name of a case in the same way
    for name in ["tasks", "converge"] {
        assert!(skill(name).contains("in double quotes"), "{name}");
    }
}

// [test:impact/fr-007#1]
#[test]
fn existing_code_is_looked_up_before_a_change() {
    let skill = skill("implement");
    let position = |part: &str| skill.find(part).unwrap_or_else(|| panic!("{part}"));
    let query = position("specknit query --file <path>");
    let impact = position("specknit impact --file <path>");
    assert!(query < impact && impact < position("### 5. Tag code"));
    assert!(skill[impact..].contains("the tests to review"));
}

// [test:task-graph/fr-010#1]
#[test]
fn the_order_of_tasks_is_explained_checked_and_used() {
    let template = specknit::templates::TASKS.content;
    for text in [template, skill("tasks")] {
        assert!(text.contains("(depends on T0"));
        assert!(text.contains("waits for all tasks before it in its phase"));
    }
    for name in ["tasks", "converge", "analyze"] {
        assert!(skill(name).contains("specknit tasks waves"), "{name}");
    }
    let skill = skill("implement");
    let ready = skill.find("specknit tasks ready --json").unwrap();
    assert!(ready < skill.find("specknit context --task").unwrap());
    let work = &skill[skill.find("### 4. Work").unwrap()..];
    assert!(work.contains("Take the next tasks from `specknit tasks ready"));
}

// [test:untraced/fr-007#1]
#[test]
fn files_without_a_requirement_are_for_the_user_to_decide() {
    let skill = skill("converge");
    let start = skill.find("specknit untraced --base <branch>").unwrap();
    let part = skill[start..].split("\n### ").next().unwrap();
    for choice in [
        "**A link**",
        "**A missing requirement**",
        "**An exclusion**",
    ] {
        assert!(part.contains(choice), "{choice}");
    }
    assert!(part.contains("for the user to decide"));
    assert!(part.contains("Never add a tag, a requirement or a line in `.specknitignore` just"));
}
