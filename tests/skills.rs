//! The embedded agent skills, checked with the parser that flashtrace uses.

use flashtrace::parse_markdown::parse_markdown;
use specknit::testing::scaffold::agent;

const NAMES: [&str; 16] = [
    "constitution",
    "specify",
    "edges",
    "clarify",
    "plan",
    "tasks",
    "analyze",
    "implement",
    "review-tests",
    "converge",
    "auto",
    "checklist",
    "discover",
    "stack",
    "adr",
    "extract",
];

// [test:core/fr-025#1]
// [test:test-review/fr-001#1]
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
        // the ledger belongs to the project and not to a feature
        let content = file.content.replace("specknit extract setup --json", "");
        let uses_feature = ["specknit feature status", "setup --json"]
            .iter()
            .any(|command| content.contains(command));
        let explains = file.content.contains("add `--feature <feature>`");
        assert!(explains || !uses_feature, "{}", file.path);
        let consumes = file.content.contains("specknit context ");
        let expected = ["analyze", "implement", "converge", "auto", "discover"]
            .map(|name| format!("specknit-{name}/SKILL.md"));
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

// [test:scenario-review/fr-008#1]
#[test]
fn agents_leave_the_reviews_of_scenarios_to_people() {
    for name in ["plan", "converge", "implement"] {
        let skill = skill(name);
        for part in ["specknit scenarios approve", "`reviews.json`"] {
            assert!(skill.contains(part), "{name}: {part}");
        }
        assert!(skill.contains("only a person may"), "{name}");
    }
    let converge = skill("converge");
    for part in [
        "--preview",
        "`stale`",
        "Never record a review",
        "scenarios.require_current_review",
    ] {
        assert!(converge.contains(part), "{part}");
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
    let template = specknit::testing::scaffold::TASKS.content;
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

/// The part of a skill from one text to the next.
#[track_caller]
fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let (_, rest) = text.split_once(start).unwrap_or_else(|| panic!("{start}"));
    let (part, _) = rest.split_once(end).unwrap_or_else(|| panic!("{end}"));
    part
}

#[track_caller]
fn assert_has(text: &str, parts: &[&str]) {
    for part in parts {
        assert!(text.contains(part), "{part}");
    }
}

// [test:test-review/fr-003#1]
#[test]
fn the_reviewer_of_tests_is_independent() {
    let skill = skill("review-tests");
    let start = between(skill, "### 2.", "### 3.");
    assert_has(
        start,
        &["fresh context", "Never use a fork", "nothing else"],
    );
    // The message has the scope and no room for an explanation.
    let message = between(start, "```text\n", "```");
    let fields = message.lines().filter_map(|line| line.split_once(": <"));
    let fields: Vec<&str> = fields.map(|(name, _)| name).collect();
    assert_eq!(
        fields,
        ["Project", "Requirements", "Changed since <revision>"]
    );
    assert_has(start, &["not independent", "unavailable"]);

    let position = |part: &str| skill.find(part).unwrap_or_else(|| panic!("{part}"));
    let conditions = position("### A. Derive the conditions from the specification");
    let tests = position("### B. Read the tests");
    let code = position("### C. Consult production code");
    assert!(position("## For the reviewer") < conditions && conditions < tests && tests < code);
    assert_has(
        &skill[conditions..tests],
        &["Before you open any test, diff or"],
    );
}

// [test:test-review/fr-004#1]
#[test]
fn conditions_are_looked_up_in_all_linked_tests() {
    let skill = skill("review-tests");
    let conditions = between(skill, "### A.", "### B.");
    assert_has(conditions, &["a situation, an action and an outcome"]);
    let tests = between(skill, "### B.", "### C.");
    let parts = ["helper, fixture, mock", "**all** linked tests", "add up"];
    assert_has(tests, &parts);
}

/// What the skill can say about a condition.
const VERDICTS: [&str; 5] = [
    "covered",
    "partial",
    "missing",
    "contradictory",
    "inconclusive",
];

// [test:test-review/fr-005#1]
#[test]
fn a_condition_has_one_of_five_verdicts() {
    let skill = skill("review-tests");
    let list = between(skill, "### D.", "Read the last results");
    let verdicts = list.lines().filter_map(|line| line.strip_prefix("- `"));
    let verdicts: Vec<&str> = verdicts
        .filter_map(|line| Some(line.split_once('`')?.0))
        .collect();
    assert_eq!(verdicts, VERDICTS);
    let header = "| # | Condition | Verdict | Evidence | Gap | Smallest useful check |";
    assert_has(
        skill,
        &[header, "**unspecified**", "Its name is no evidence"],
    );
}

// [test:test-review/fr-006#1]
#[test]
fn the_review_names_the_ways_to_prove_nothing() {
    let tests = between(skill("review-tests"), "### B.", "### C.");
    for trap in [
        "cannot fail",
        "can be skipped",
        "failure swallowed",
        "mock instead of the behaviour",
        "message without the change",
    ] {
        assert_has(tests, &[&format!("- **{trap}**: ")]);
    }
}

// [test:test-review/fr-007#1]
#[test]
fn the_review_of_tests_changes_nothing() {
    let skill = skill("review-tests");
    let goal = between(skill, "## Goal", "## Steps");
    let parts = ["**read-only**", "do not run the tests", "**Reviewed**"];
    assert_has(goal, &parts);
    assert_has(skill, &["**Last test results**", "**Human review**"]);
    // Every command in it only reads.
    let commands = skill.split('`').filter(|part| {
        let program = part.split(' ').next();
        program == Some("specknit") || program == Some("git")
    });
    let mut count = 0;
    for command in commands.filter(|command| command.contains(' ')) {
        count += 1;
        let reads = [
            "specknit query ",
            "specknit impact ",
            "specknit matrix ",
            "specknit scenarios --",
            "specknit feature status",
            "specknit trace",
            "specknit verify",
            "git rev-parse ",
            "git --no-optional-locks status ",
        ];
        assert!(
            reads.iter().any(|read| command.starts_with(read)),
            "{command}"
        );
        assert!(!command.contains("--html-report"), "{command}");
    }
    assert!(count > 5, "{count}");
}

// [test:test-review/fr-008#1]
#[test]
fn findings_about_tests_become_tasks_once() {
    let converge = skill("converge");
    let table = between(converge, "| Verdict in the report | Gap type |", "\n\n");
    for verdict in VERDICTS {
        assert_has(table, &[&format!("`{verdict}`")]);
    }
    let undecided = table.lines().find(|line| line.contains("`inconclusive`"));
    let undecided = undecided.unwrap();
    assert_has(undecided, &["question about the spec", "no task"]);
    let once = "Do not append a gap that an open task already names";
    assert_has(converge, &[once, "about the current state"]);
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

// [test:auto/fr-013#1]
#[test]
fn the_loop_has_one_controller_and_independent_reviewers() {
    let auto = skill("auto");
    for rule in [
        "--resume",
        "specknit auto start",
        "specknit auto resume",
        "Only `specknit auto pass` and `reopen` change a box",
        "Do not commit, push, publish, merge or deploy, and do not change permissions",
        "Never weaken a requirement",
        "nothing about how the change came to be",
        "Never use a fork",
        "--reviewer same-session",
        "one at a time",
        "/specknit-converge",
        "Say \"complete\" only if `next` is `complete`",
    ] {
        assert!(auto.contains(rule), "{rule}");
    }
    // each command of the loop is one that exists, and each step is explained
    let help = std::process::Command::new(env!("CARGO_BIN_EXE_specknit"))
        .args(["auto", "--help"])
        .output()
        .unwrap();
    let help = String::from_utf8(help.stdout).unwrap();
    for command in auto.split("specknit auto ").skip(1) {
        let name: String = command
            .chars()
            .take_while(char::is_ascii_lowercase)
            .collect();
        // "`specknit auto` keeps the record"
        assert!(help.contains(&format!("\n  {name} ")), "{name}");
    }
    for step in [
        "start", "wait", "recheck", "converge", "finish", "stop", "complete",
    ] {
        assert!(auto.contains(&format!("| `{step}` |")), "{step}");
    }
}

// [test:project-memory/fr-013#1]
#[test]
fn the_stack_is_recorded_with_evidence_and_consent() {
    let stack = skill("stack");
    let position = |part: &str| stack.find(part).unwrap_or_else(|| panic!("{part}"));
    let asks = position("**Ask before you write.**");
    assert!(position("### 2. Collect the evidence") < asks);
    assert!(asks < position("```sh\nspecknit stack setup"));
    assert_has(
        stack,
        &[
            "manifests, the lockfiles, the CI configuration",
            "Record what the user chose, and nothing else",
            "a line with `?` as the evidence",
            "**Never write a version.**",
            "**not an inventory**",
        ],
    );
}

// [test:project-memory/fr-014#1]
#[test]
fn only_the_user_accepts_a_decision() {
    let adr = skill("adr");
    let position = |part: &str| adr.find(part).unwrap_or_else(|| panic!("{part}"));
    let drafts = position("specknit adr new");
    let asks = position("### 4. Ask for the decision");
    assert!(position("### 2. Compare the options") < drafts && drafts < asks);
    assert!(asks < position("set the status to Accepted"));
    let compared = between(adr, "### 2.", "### 3.");
    assert_has(
        compared,
        &["the constitution, the stack and the accepted decisions"],
    );
    assert_has(
        adr,
        &[
            "**only the user accepts or rejects it**",
            "The status stays **Proposed**",
            "is **not** an acceptance",
            "**Never rewrite** the context",
            "leave the old record exactly as it is",
        ],
    );
}

// [test:project-memory/fr-015#1]
#[test]
fn the_other_skills_respect_decisions() {
    let plan = skill("plan");
    let reads = plan.find("specknit adr list --status accepted").unwrap();
    assert!(reads < plan.find("### 2. Fill the plan").unwrap());
    assert_has(
        plan,
        &[
            "**against the code and the manifests**",
            "Never accept a proposal yourself",
        ],
    );
    assert_has(
        skill("discover"),
        &[
            "specknit adr list --status accepted",
            "**Decisions** that apply",
        ],
    );
    for name in ["plan", "discover", "analyze", "implement", "converge"] {
        assert_has(skill(name), &["/specknit-adr", "accepted"]);
    }
    for (name, rule) in [
        ("analyze", "never to edit the accepted record"),
        ("implement", "Never edit an accepted record"),
        ("converge", "Do not change the records"),
    ] {
        assert_has(skill(name), &[rule]);
    }
    // what users need, and not how
    assert!(!skill("specify").contains("specknit adr"));
}

// [test:stale-claims/fr-009#1]
#[test]
fn claimed_tasks_are_checked_before_each_step() {
    for (name, moments) in [
        (
            "implement",
            "before each task, before you\ncheck its box, and before the final gate",
        ),
        (
            "auto",
            "before each `begin`, before each `pass` and before `finish`",
        ),
    ] {
        let parts = ["specknit claim check <claim>", "`last_seen`", moments];
        assert_has(skill(name), &parts);
    }
    let rule = "Run `specknit claim renew` only after they agree";
    assert_has(
        skill("implement"),
        &[rule, "ask the user before you run `specknit claim widen"],
    );
    let rule =
        "Do not run `specknit claim renew`, `widen` or `takeover` without the consent of the user";
    assert_has(skill("auto"), &[rule]);
}
