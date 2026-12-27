//! What a workspace says about running its tests: the scripts, the tasks of
//! Turborepo and the reports in the settings.

use std::collections::BTreeSet;
use std::path::{Component, Path};

use crate::config::TestReport;
use crate::error::Result;
use crate::project::Project;
use crate::workspace::{Package, Turbo, Workspace};

pub struct Repository<'a> {
    pub workspace: &'a Workspace,
    turbo: Option<Turbo>,
    /// In the order of the settings.
    pub sources: Vec<Source<'a>>,
}

/// A report that the settings expect.
pub struct Source<'a> {
    pub report: &'a TestReport,
    /// From the root of the project, which is empty.
    pub root: String,
    /// The package whose tests write it. `None` for the package in the root.
    pub package: Option<&'a Package>,
}

impl<'a> Repository<'a> {
    pub fn new(
        project: &Project,
        workspace: &'a Workspace,
        reports: &'a [TestReport],
    ) -> Result<Self> {
        let sources = reports.iter().map(|report| {
            let root = clean(report.root.as_deref().unwrap_or_default());
            Source {
                report,
                package: workspace.package_of(&root),
                root,
            }
        });
        Ok(Self {
            workspace,
            turbo: Turbo::load(project, workspace)?,
            sources: sources.collect(),
        })
    }

    /// Whether Turborepo runs the script of the package in `dir`.
    pub fn is_turbo_task(&self, dir: &str, script: &str) -> bool {
        let package = self.workspace.packages.iter().find(|p| p.dir == dir);
        self.turbo_with(package, script).is_some()
    }

    /// Turborepo, if it knows the task.
    pub fn turbo_with(&self, package: Option<&Package>, task: &str) -> Option<&Turbo> {
        self.turbo.as_ref().filter(|turbo| turbo.has(package, task))
    }

    pub fn sources_of(&self, package: Option<&Package>) -> impl Iterator<Item = &Source<'a>> {
        let dir = package.map(|package| package.dir.as_str());
        let sources = self.sources.iter();
        sources.filter(move |source| source.package.map(|p| p.dir.as_str()) == dir)
    }

    // [impl:run-plan/fr-002#1]
    /// The scripts that run the tests of a package: those that the settings
    /// name, or else what their names say.
    pub fn scripts(&self, package: &Package) -> Vec<String> {
        let named = self.sources_of(Some(package));
        let named: BTreeSet<&String> = named.filter_map(|s| s.report.task.as_ref()).collect();
        if named.is_empty() {
            return test_scripts(&package.scripts);
        }
        named.into_iter().cloned().collect()
    }

    /// The scripts of the root that the settings name.
    pub fn root_tasks(&self) -> impl Iterator<Item = &String> {
        let tasks = self.sources_of(None);
        let tasks: BTreeSet<&String> = tasks.filter_map(|s| s.report.task.as_ref()).collect();
        tasks.into_iter()
    }
}

/// `./a/b/` is `a/b`.
fn clean(path: &str) -> String {
    let parts = Path::new(path).components();
    let parts = parts.filter_map(|part| match part {
        Component::Normal(name) => Some(name.to_string_lossy()),
        _ => None,
    });
    parts.collect::<Vec<_>>().join("/")
}

/// The script `test`, or else those with names such as `test:unit`.
fn test_scripts(scripts: &BTreeSet<String>) -> Vec<String> {
    if let Some(script) = scripts.iter().find(|script| *script == "test") {
        return vec![script.clone()];
    }
    let scripts = scripts.iter().filter(|script| script.starts_with("test:"));
    scripts.cloned().collect()
}
