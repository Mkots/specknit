//! A pnpm workspace in which everything is linked, passed, decided, reviewed
//! and committed.

use serde_json::Value;

use super::example::{commit, edit, git};
use super::report::Report;
use super::review::approve_packages;
use super::{Sandbox, field, tag};

/// Packages with a requirement of the same name. `gift` relies on `lone` at a
/// fixed revision, and `shop` and `cart` on a helper of `testing`.
pub const PACKAGES: [&str; 4] = ["cart", "gift", "lone", "shop"];
pub const HELPER: &str = "packages/testing/src/expect.ts";
pub const LOCK: &str = "pnpm-lock.yaml";
/// A package without a requirement, which has [`HELPER`].
const TESTING: &str = "testing";

/// A package with code, a test and a requirement.
#[derive(Debug, Clone)]
pub struct Package {
    pub name: String,
    /// The packages that it imports.
    pub uses: Vec<String>,
    /// The packages whose requirements its own one relies on.
    pub relies: Vec<String>,
}

impl Package {
    pub fn new(name: &str, uses: &[&str], relies: &[&str]) -> Self {
        let owned = |names: &[&str]| names.iter().map(ToString::to_string).collect();
        Self {
            name: name.to_string(),
            uses: owned(uses),
            relies: owned(relies),
        }
    }
}

pub fn id(package: &str) -> String {
    format!("req:{package}/fr-001#1")
}

pub fn spec(package: &str) -> String {
    format!("specs/001-{package}/{}", "spec.md")
}

pub fn code_file(package: &str) -> String {
    format!("packages/{package}/{package}.ts")
}

pub fn test_file(package: &str) -> String {
    format!("packages/{package}/{package}.test.ts")
}

/// The workspace with [`PACKAGES`].
pub fn workspace() -> Sandbox {
    workspace_of(&[
        Package::new("cart", &[TESTING], &[]),
        Package::new("gift", &[], &["lone"]),
        Package::new("lone", &[], &[]),
        Package::new("shop", &[TESTING], &[]),
    ])
}

/// Committed as `main`, with the branch `work` on top.
pub fn workspace_of(packages: &[Package]) -> Sandbox {
    super::timed("workspace", || create_workspace(packages))
}

fn create_workspace(packages: &[Package]) -> Sandbox {
    let project = Sandbox::initialized();
    project.write(".gitignore", ".specknit/\n");
    project.write("package.json", "{\"private\": true}\n");
    project.write("pnpm-workspace.yaml", "packages:\n  - packages/*\n");
    project.write(LOCK, "lockfileVersion: 9\n");
    project.write("README.md", "# Shop\n");
    let mut config = "[scenarios]\nrequire_current_review = true\n".to_string();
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
    for package in packages {
        let name = &package.name;
        config += &format!(
            "\n[[verify.reports]]\nrunner = \"specknit\"\nsource = \"{name}\"\nroot = \"packages/{name}\"\n"
        );
        add(&project, package);
    }
    project.write("specknit.toml", config);
    let names = || packages.iter().map(|package| package.name.as_str());
    decide(&project, names());
    names().for_each(|name| result(&project, name, "passed"));
    approve_packages(&project, names());
    git(&project, &["init", "--quiet", "--initial-branch=main"]);
    commit(&project);
    git(&project, &["switch", "--quiet", "--create", "work"]);
    names().for_each(|name| result(&project, name, "passed"));
    project
}

fn add(project: &Sandbox, package: &Package) {
    let Package { name, uses, relies } = package;
    let dir = format!("packages/{name}");
    let dependencies = uses
        .iter()
        .map(|used| format!("\"@x/{used}\": \"workspace:*\""));
    let dependencies = dependencies.collect::<Vec<_>>().join(", ");
    project.write(
        format!("{dir}/package.json"),
        format!(
            "{{\"name\": \"@x/{name}\", \"main\": \"./{name}.ts\", \"scripts\": {{\"test\": \"vitest run\"}}, \"devDependencies\": {{{dependencies}}}}}"
        ),
    );
    let mut code = String::new();
    let mut import = "";
    let mut check = "expect(work()).toBe(1)";
    for used in uses {
        if used == TESTING {
            import = "import { expectOk } from '@x/testing';\n";
            check = "expectOk(work())";
        } else {
            code += &format!("import {{ work as {used} }} from '@x/{used}';\n");
        }
    }
    project.write(
        code_file(name),
        code + &tag(&format!("impl:{name}/fr-001#1")) + "export const work = () => 1;\n",
    );
    project.write(
        test_file(name),
        format!(
            "import {{ test, expect }} from 'vitest';\nimport {{ work }} from './{name}';\n{import}"
        ) + &tag(&format!("test:{name}/fr-001#1"))
            + &format!("test('{name}', () => {{ {check}; }});\n"),
    );
    let relies: String = relies.iter().map(|on| format!(", {}", id(on))).collect();
    project.write(
        spec(name),
        format!(
            "# Feature Specification: {name}\n\n#### FR-001: Work\n\n`{}`\n\nIt MUST work.\n\nNeeds: impl, test{relies}\n",
            id(name)
        ),
    );
    project.write(format!("specs/001-{name}/contracts/api.md"), "# API\n");
    project.write(
        format!("specs/001-{name}/scenarios.md"),
        format!(
            "# Scenarios\n\n\
             | Scenario | Kind | Applies | Requirement | Contract | Tests | Projects | Reviewed |\n\
             |---|---|---|---|---|---|---|---|\n\
             | {name} works | success | yes | FR-001 | contracts/api.md | test:{name}/fr-001 | | no |\n"
        ),
    );
    project.write(
        format!("specs/001-{name}/edges.md"),
        format!(
            "# Edge cases\n\n\
             | Case | Requirement | Decision | Expected | Source | Reason | Decided by | Checked against |\n\
             |---|---|---|---|---|---|---|---|\n\
             | {name} works | FR-001 | accepted | It works | spec.md | | | TODO |\n"
        ),
    );
}

/// The edge case of each package was decided for the text of now.
fn decide<'a>(project: &Sandbox, packages: impl Iterator<Item = &'a str>) {
    for name in packages {
        let args = ["edges", "--feature", name, "--json"];
        let report = project.run(&args).json();
        let now = field(&report["requirements"], "fingerprint")[0].to_string();
        edit(project, &format!("specs/001-{name}/edges.md"), "TODO", &now);
    }
}

/// The report about a package, whose sources are older.
#[track_caller]
pub fn result(project: &Sandbox, package: &str, status: &str) {
    let file = format!("{package}.test.ts");
    Report::new("vitest", package, &format!("packages/{package}"))
        .test(project, &file, package, status)
        .write(project);
}

/// The whole project, or the part that the changes since `main` affect.
#[track_caller]
pub fn gate(project: &Sandbox, options: &[&str]) -> Value {
    let result = project.run(&[&["gate", "--json"], options].concat());
    let report = result.json();
    let code = match report["verdict"].as_str() {
        Some("pass") => 0,
        Some("fail") => 1,
        _ => 2,
    };
    result.assert_code(code);
    report
}

#[track_caller]
pub fn affected(project: &Sandbox) -> Value {
    gate(project, &["--base", "main"])
}
