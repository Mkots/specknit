//! Generated workspaces of a known size, for `benches/gate.rs` and
//! `tests/scale.rs`. The same shape always gives the same files.

use std::fmt::Write as _;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};

use super::example::{commit, git};
use super::report::Report;
use super::review::approve;
use super::{Sandbox, tag};

/// Shared by the packages in [`Shape::with_helper`].
pub const HELPER: &str = "packages/testing/src/expect.ts";
/// With one tagged test each. The first one has a scenario with a review.
const REQUIREMENTS: usize = 5;
/// The first requirement of each package relies on that of the one before, up
/// to this number.
const CHAIN: usize = 4;

/// How much there is of everything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    pub name: &'static str,
    pub packages: usize,
    /// In each package: a source, its test file and five requirements.
    pub modules: usize,
    /// In each test file, the tagged ones included.
    pub tests: usize,
}

pub const SHAPES: [Shape; 7] = [
    // 200 requirements, the example in README.md
    Shape::new("workspace", 40, 1, 50),
    Shape::new("small", 5, 4, 25),
    Shape::new("medium", 50, 4, 50),
    Shape::new("large", 200, 10, 50),
    Shape::new("stress", 500, 20, 50),
    Shape::new("20k", 100, 4, 50),
    Shape::new("50k", 100, 10, 50),
];

impl Shape {
    pub const fn new(name: &'static str, packages: usize, modules: usize, tests: usize) -> Self {
        Self {
            name,
            packages,
            modules,
            tests,
        }
    }

    pub fn requirements(&self) -> usize {
        self.packages * self.modules * REQUIREMENTS
    }

    pub fn all_tests(&self) -> usize {
        self.packages * self.modules * self.tests
    }

    /// One package in four.
    pub fn with_helper(&self) -> Vec<usize> {
        (0..self.packages).filter(|&p| uses_helper(p)).collect()
    }
}

/// What to measure.
#[derive(Debug, PartialEq, Eq)]
pub enum Subject {
    Generated(Shape),
    /// The root of a real project.
    Project(PathBuf),
}

impl Subject {
    // [impl:scale/fr-001#1]
    /// The size with this name, or the project in this directory.
    pub fn find(name: &str) -> Result<Self, String> {
        if let Some(shape) = SHAPES.into_iter().find(|shape| shape.name == name) {
            return Ok(Self::Generated(shape));
        }
        if Path::new(name).join("specs").is_dir() {
            return Ok(Self::Project(PathBuf::from(name)));
        }
        let names = SHAPES.map(|shape| shape.name).join(", ");
        Err(format!(
            "{name} is no project with specs/, and no size; there are: {names}"
        ))
    }
}

/// The last of a chain, so that a change of it selects no other package.
fn uses_helper(package: usize) -> bool {
    package % CHAIN == CHAIN - 1
}

fn name(package: usize) -> String {
    format!("package-{package:02}")
}

/// The first module of a package.
pub fn source(package: usize) -> String {
    format!("packages/{}/src/module-0.ts", name(package))
}

// [impl:scale/fr-002#1]
/// Everything is linked, passed, reviewed and committed as `main`.
pub fn workspace(shape: &Shape) -> Sandbox {
    let project = Sandbox::initialized();
    project.write(".gitignore", ".specknit/\n");
    project.write("package.json", "{\"private\": true}\n");
    add_helper(&project);
    let mut config = "[scenarios]\nrequire_current_review = true\n".to_string();
    for package in 0..shape.packages {
        let name = name(package);
        let _ = write!(
            config,
            "\n[[verify.reports]]\nrunner = \"specknit\"\nsource = \"{name}\"\nroot = \"packages/{name}\"\n"
        );
        add(&project, shape, package, 0..shape.modules);
    }
    project.write("specknit.toml", config);
    let all: Vec<usize> = (0..shape.packages).collect();
    keep_reports(&project, shape, &all);
    add_reviews(&project, shape);
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    project
}

fn add_helper(project: &Sandbox) {
    project.write("pnpm-workspace.yaml", "packages:\n  - packages/*\n");
    project.write(
        "packages/testing/package.json",
        "{\"name\": \"@x/testing\", \"main\": \"./src/index.ts\"}",
    );
    project.write(
        "packages/testing/src/index.ts",
        "export * from './expect';\n",
    );
    project.write(
        HELPER,
        "export const expectOk = (result) => expect(result).toBe(1);\n",
    );
}

/// A package with some of its modules.
fn add(project: &Sandbox, shape: &Shape, package: usize, modules: Range<usize>) {
    let name = name(package);
    let dir = format!("packages/{name}");
    let (dependencies, import, check) = if uses_helper(package) {
        (
            "{\"@x/testing\": \"workspace:*\"}",
            "import { expectOk } from '@x/testing';\n",
            "expectOk(work1())",
        )
    } else {
        ("{}", "", "expect(work1()).toBe(1)")
    };
    project.write(
        format!("{dir}/package.json"),
        format!(
            "{{\"name\": \"@x/{name}\", \"scripts\": {{\"test\": \"vitest run\"}}, \"devDependencies\": {dependencies}}}"
        ),
    );
    let mut spec = format!("# Feature Specification: {name}\n");
    let mut scenarios = "# Scenarios\n\n\
         | Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |\n\
         |---|---|---|---|---|---|---|---|\n"
        .to_string();
    for module in modules {
        let mut code = String::new();
        let mut tests = format!(
            "import {{ expect, test }} from 'vitest';\nimport {{ work1 }} from '../src/module-{module}';\n{import}"
        );
        for number in 1..=REQUIREMENTS {
            let in_package = module * REQUIREMENTS + number;
            let id = format!("{name}/fr-{in_package:03}");
            code += &tag(&format!("impl:{id}#1"));
            let _ = writeln!(code, "export const work{number} = () => 1;");
            tests += &tag(&format!("test:{id}#1"));
            let title = title(number, shape);
            let _ = writeln!(tests, "test('{title}', () => {{ {check}; }});");
            let relies_on = match package.checked_sub(1) {
                Some(before) if in_package == 1 && !package.is_multiple_of(CHAIN) => {
                    format!(", req:{}/fr-001#*", self::name(before))
                }
                _ => String::new(),
            };
            let _ = write!(
                spec,
                "\n#### FR-{in_package:03}: Work\n\n`req:{id}#1`\n\nIt MUST work.\n\nNeeds: impl, test{relies_on}\n"
            );
            if number == 1 {
                let _ = writeln!(
                    scenarios,
                    "| {} | success | yes | FR-{in_package:03} | | test:{id} | | no |",
                    scenario(module)
                );
            }
        }
        for number in REQUIREMENTS + 1..=shape.tests {
            let title = title(number, shape);
            let _ = writeln!(tests, "test('{title}', () => {{ {check}; }});");
        }
        project.write(format!("{dir}/src/module-{module}.ts"), code);
        project.write(format!("{dir}/{}", test_file(module)), tests);
    }
    let feature = feature(package);
    project.write(format!("{feature}/spec.md"), spec);
    project.write(format!("{feature}/scenarios.md"), scenarios);
}

fn feature(package: usize) -> String {
    format!("specs/{:03}-{}", package + 1, name(package))
}

fn scenario(module: usize) -> String {
    format!("Module {module} works")
}

/// The number has always as many digits, so that no title is the start of
/// another one.
fn title(number: usize, shape: &Shape) -> String {
    let digits = shape.tests.to_string().len();
    format!("works {number:0digits$}")
}

fn test_file(module: usize) -> String {
    format!("test/module-{module}.test.ts")
}

/// This many features with 20 tasks each, half of them done. The first open one
/// needs a task of the feature before.
pub fn many_features(count: usize) -> Sandbox {
    let project = Sandbox::initialized();
    for feature in 0..count {
        let mut tasks = "# Tasks\n\n## Phase 1: Work\n\n".to_string();
        for number in 0..20 {
            let mark = if number < 10 { "x" } else { " " };
            let needs = match feature {
                1.. if number == 10 => format!(" (depends on part-{}/T010)", feature - 1),
                _ => String::new(),
            };
            let _ = writeln!(
                tasks,
                "- [{mark}] T{number:03} Edit src/part{feature}/{number}.rs{needs}"
            );
        }
        let dir = format!("specs/{:03}-part-{feature}", feature + 1);
        let spec = format!("# Part\n\n`req:part-{feature}/fr-001#1`\n\nIt MUST work.\n");
        project.write(format!("{dir}/spec.md"), spec);
        project.write(format!("{dir}/tasks.md"), tasks);
    }
    project
}

/// How many tasks are in a phase of [`one_feature`].
const PHASE: usize = 50;

/// One feature with this many requirements, and as many edge cases, scenarios
/// and tasks. Since `main`, every text and revision changed, and one in three
/// requirements lost its code.
pub fn one_feature(count: usize) -> Sandbox {
    let project = Sandbox::initialized();
    let dir = "specs/001-big";
    let write = |revision: usize| {
        let mut spec = "# Feature Specification: big\n".to_string();
        let (mut code, mut tests) = (String::new(), String::new());
        for number in 0..count {
            // short chains, so that a change reaches some others
            let relies_on = match number % CHAIN {
                0 => String::new(),
                _ => format!(", req:big/fr-{}#*", number - 1),
            };
            let _ = write!(
                spec,
                "\n#### FR-{number}: Work\n\n`req:big/fr-{number}#{revision}`\n\nIt MUST work {revision}.\n\nNeeds: impl, test{relies_on}\n"
            );
            if revision == 1 || number % 3 > 0 {
                code += &tag(&format!("impl:big/fr-{number}#{revision}"));
            }
            tests += &tag(&format!("test:big/fr-{number}#{revision}"));
        }
        project.write(format!("{dir}/spec.md"), spec);
        project.write("src/big.js", code);
        project.write("test/big.test.js", tests);
    };
    let mut edges = "# Edge cases\n\n\
         | Case | Requirement | Decision | Expected | Source | Reason | Decided by | Checked against |\n\
         |---|---|---|---|---|---|---|---|\n"
        .to_string();
    let mut scenarios = "# Scenarios\n\n\
         | Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |\n\
         |---|---|---|---|---|---|---|---|\n"
        .to_string();
    let mut tasks = "# Tasks: big\n".to_string();
    for number in 0..count {
        let _ = writeln!(
            edges,
            "| Case {number} | FR-{number} | accepted | It works | spec.md | | | |"
        );
        let _ = writeln!(
            scenarios,
            "| Case {number} | success | yes | FR-{number} | | test:big/fr-{number} | | no |"
        );
        if number % PHASE == 0 {
            let _ = write!(tasks, "\n## Phase {}: Work\n\n", number / PHASE + 1);
        }
        let parallel = if number % 5 == 0 { "" } else { "[P] " };
        let _ = writeln!(
            tasks,
            "- [ ] T{number:03} {parallel}Write src/part-{number}/work.js"
        );
    }
    project.write(format!("{dir}/edges.md"), edges);
    project.write(format!("{dir}/scenarios.md"), scenarios);
    project.write(format!("{dir}/tasks.md"), tasks);
    write(1);
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    write(2);
    project
}

/// The commands whose work depends on the size of one feature or change.
pub const COMMANDS: [&[&str]; 8] = [
    &["review", "--base", "main", "--json"],
    &["impact", "--base", "main", "--json"],
    &["context", "--base", "main", "--brief", "--json"],
    &["scenarios", "--feature", "big", "--json"],
    &["edges", "--feature", "big", "--json"],
    &["tasks", "ready", "--feature", "big", "--json"],
    &["tasks", "waves", "--feature", "big", "--json"],
    &["tasks", "graph", "--feature", "big", "--json"],
];

/// The reports of these packages, as if only their tests had run.
pub fn keep_reports(project: &Sandbox, shape: &Shape, packages: &[usize]) {
    let results = project.path().join(".specknit/results");
    if results.exists() {
        std::fs::remove_dir_all(&results).expect("the reports can be removed");
    }
    for &package in packages {
        let name = name(package);
        let mut report = Report::new("vitest", &name, &format!("packages/{name}"));
        for module in 0..shape.modules {
            for number in 1..=shape.tests {
                let title = title(number, shape);
                report = report.test(project, &test_file(module), &title, "passed");
            }
        }
        report.write(project);
    }
}

/// Approving a scenario traces the project, which takes too long in a large
/// one. A review depends only on the module, so it is made in a small copy.
/// The gate would refuse it if that were wrong.
fn add_reviews(project: &Sandbox, shape: &Shape) {
    let next = AtomicUsize::new(0);
    let work = || {
        loop {
            let package = next.fetch_add(1, Ordering::Relaxed);
            if package >= shape.packages {
                break;
            }
            let mut all: Option<Value> = None;
            for module in 0..shape.modules {
                let review = review(shape, package, module);
                match &mut all {
                    None => all = Some(review),
                    Some(all) => {
                        let reviews = all["reviews"].as_array_mut().expect("it is a list");
                        reviews.push(review["reviews"][0].clone());
                    }
                }
            }
            let all = all.unwrap_or_else(|| json!({}));
            project.write(
                format!("{}/reviews.json", feature(package)),
                format!("{all:#}\n"),
            );
        }
    };
    // A panic of a thread is one of the scope.
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(1, usize::from) {
            scope.spawn(work);
        }
    });
}

fn review(shape: &Shape, package: usize, module: usize) -> Value {
    let copy = Sandbox::new();
    copy.write("package.json", "{\"private\": true}\n");
    add_helper(&copy);
    add(&copy, shape, package, module..module + 1);
    approve(&copy, &name(package), &scenario(module));
    let text = copy.read(format!("{}/reviews.json", feature(package)));
    serde_json::from_str(&text).expect("the reviews are JSON")
}
