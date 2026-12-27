//! The part of the plan for a program, such as a workflow that starts one job
//! for each unit.
//!
//! It is advice like the rest: `specknit gate` finds out by itself what it
//! needs. So what is not certain here is never left out in silence. Either
//! everything runs, or there are problems and no units.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;

use super::repository::{Repository, Source};
use crate::affected;
use crate::runners::{self, Registry};
use crate::workspace::{Package, is_plain};

/// Raised when something in the JSON changes its meaning or goes away.
const VERSION: u32 = 1;

// [impl:run-plan/fr-001#1]
#[derive(Debug, Serialize)]
pub struct Execution {
    pub version: u32,
    pub state: State,
    pub scope: Extent,
    /// The merge base, as a commit.
    pub base: String,
    /// The commit that is checked out.
    pub head: String,
    /// The working tree is not that of `head`.
    pub uncommitted: bool,
    /// Those that the gate evaluates. Empty if that is all of them.
    pub requirements: Vec<Selected>,
    /// Why everything has to run.
    pub fallback: Vec<String>,
    pub units: Vec<Unit>,
    pub suites: Suites,
    /// Why there are no units although tests have to run, and what to do.
    pub problems: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Run the units.
    Ready,
    /// The change needs no tests.
    Nothing,
    /// Tests have to run, and it is not known how. No reason to pass.
    Unresolved,
}

/// What the change can affect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Extent {
    Affected,
    Full,
    NoImpact,
    OnlyRemoved,
}

#[derive(Debug, Serialize)]
pub struct Selected {
    pub id: String,
    pub reasons: Vec<affected::Reason>,
}

/// One command, which can run in a job of its own.
#[derive(Debug, Clone, Serialize)]
pub struct Unit {
    /// Unique in the plan, and fit for the name of a file or an artifact.
    pub id: String,
    /// `None` for the package in the root.
    pub package: Option<String>,
    pub dir: String,
    /// The script, or the task of Turborepo with this name.
    pub task: String,
    pub tool: Tool,
    /// The program and its arguments. Not for a shell.
    pub command: Vec<String>,
    /// The part of the tests, if the settings divide them.
    pub shard: Option<Shard>,
    /// What the settings expect of the command.
    pub reports: Vec<ExpectedReport>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    Turbo,
    Pnpm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Shard {
    pub index: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExpectedReport {
    pub runner: String,
    pub source: Option<String>,
    /// What it is about.
    pub root: String,
    /// The file, or the directory where the runner writes.
    pub results: Option<String>,
    /// Each needs a result.
    pub projects: Vec<String>,
}

/// How many units there are. `total` is `None` if not all are known.
#[derive(Debug, Serialize)]
pub struct Suites {
    pub selected: usize,
    pub total: Option<usize>,
}

/// What has to run.
pub struct Wanted<'a> {
    /// The directories of the selected packages.
    pub packages: BTreeSet<&'a str>,
    /// The files with tests that the gate evaluates.
    pub tests: &'a BTreeSet<String>,
}

/// Units, or why there are none.
type Resolved = std::result::Result<Vec<Unit>, Vec<String>>;

pub struct Planner<'a> {
    pub repository: &'a Repository<'a>,
    pub runners: &'a Registry,
    /// All files with a tagged test.
    pub tagged: &'a BTreeSet<String>,
}

impl Execution {
    pub fn new(
        state: State,
        scope: Extent,
        [base, head]: [String; 2],
        uncommitted: bool,
        requirements: BTreeMap<String, Vec<affected::Reason>>,
        fallback: Vec<String>,
    ) -> Self {
        let requirements = requirements.into_iter();
        Self {
            version: VERSION,
            state,
            scope,
            base,
            head,
            uncommitted,
            requirements: requirements
                .map(|(id, reasons)| Selected { id, reasons })
                .collect(),
            fallback,
            units: Vec::new(),
            suites: Suites {
                selected: 0,
                total: None,
            },
            problems: Vec::new(),
        }
    }

    pub fn unresolved(&mut self, problems: Vec<String>) {
        self.state = State::Unresolved;
        self.problems = problems;
    }

    // [impl:run-plan/fr-005#1]
    /// Find the units for what is wanted, or for everything.
    pub fn resolve(&mut self, planner: &Planner, wanted: &Wanted) {
        let all = planner.units(None);
        self.suites.total = all.as_ref().ok().map(Vec::len);
        if self.state == State::Nothing {
            return;
        }
        let units = match self.scope {
            Extent::Full => all,
            _ => planner.units(Some(wanted)),
        };
        let is_unaffected = matches!(self.scope, Extent::NoImpact | Extent::OnlyRemoved);
        match units {
            // Packages changed, and none of them has any tests.
            Ok(units) if units.is_empty() && is_unaffected => self.state = State::Nothing,
            Ok(units) if units.is_empty() => self.unresolved(vec![
                "no package has a script for its tests, and verify.reports names none".to_string(),
            ]),
            Ok(units) => {
                self.suites.selected = units.len();
                self.units = units;
            }
            Err(problems) => self.unresolved(problems),
        }
    }
}

impl Planner<'_> {
    /// Those of all packages if nothing is wanted in particular.
    fn units(&self, wanted: Option<&Wanted>) -> Resolved {
        let mut units = Vec::new();
        let mut problems = Vec::new();
        let packages = self.repository.workspace.packages.iter();
        for package in packages.map(Some).chain([None]) {
            match self.units_of(package, wanted) {
                Ok(found) => units.extend(found),
                Err(found) => problems.extend(found),
            }
        }
        if !problems.is_empty() {
            return Err(problems);
        }
        let mut known: BTreeSet<String> = BTreeSet::new();
        for unit in &mut units {
            let id = unit.id.clone();
            let others = (2..).map(|number| format!("{id}-{number}"));
            let mut free = [id.clone()].into_iter().chain(others);
            let free = free.find(|id| !known.contains(id));
            unit.id = free.expect("there are enough numbers");
            known.insert(unit.id.clone());
        }
        Ok(units)
    }

    fn units_of(&self, package: Option<&Package>, wanted: Option<&Wanted>) -> Resolved {
        let is_selected = package.is_some_and(|package| {
            wanted.is_none_or(|wanted| wanted.packages.contains(package.dir.as_str()))
        });
        let all: Vec<&Source> = self.repository.sources_of(package).collect();
        let is_needed =
            |source: &&&Source| is_selected || wanted.is_none_or(|wanted| wanted.needs(source));
        let needed: Vec<&Source> = all.iter().filter(is_needed).copied().collect();
        if all.is_empty() {
            return match package.filter(|_| is_selected) {
                Some(package) => self.without_reports(package),
                None => Ok(Vec::new()),
            };
        }

        // Reports that one command writes belong to one unit.
        let mut tasks: BTreeMap<String, Vec<&Source>> = BTreeMap::new();
        let mut problems = Vec::new();
        for source in needed {
            match self.task_of(source, &all) {
                Ok(task) => tasks.entry(task).or_default().push(source),
                Err(problem) => problems.push(problem),
            }
        }
        let mut units = Vec::new();
        for (task, sources) in tasks {
            match self.unit(package, &task, &sources) {
                Ok(found) => units.extend(found),
                Err(problem) => problems.push(problem),
            }
        }
        match problems.is_empty() {
            true => Ok(units),
            false => Err(problems),
        }
    }

    /// The settings expect nothing of the package, but it can have tests.
    fn without_reports(&self, package: &Package) -> Resolved {
        let scripts = self.repository.scripts(package);
        let has_tests = || {
            let mut tagged = self.tagged.iter();
            tagged.any(|file| self.is_in(file, package))
        };
        if scripts.is_empty() && has_tests() {
            let Package { name, dir, .. } = package;
            return Err(vec![format!(
                "{name} has tests for requirements and no script `test`; add an entry with \
                 `root = \"{dir}\"` and `task` to verify.reports"
            )]);
        }
        let units = scripts
            .iter()
            .map(|script| self.unit(Some(package), script, &[]));
        let units: std::result::Result<Vec<_>, String> = units.collect();
        units
            .map(|units| units.concat())
            .map_err(|problem| vec![problem])
    }

    fn is_in(&self, file: &str, package: &Package) -> bool {
        let found = self.repository.workspace.package_of(file);
        found.is_some_and(|found| found.dir == package.dir)
    }

    /// The task that writes a report. `all` are those of the same package. If the
    /// settings do not say it, there has to be only one that it can be.
    fn task_of(&self, source: &Source, all: &[&Source]) -> std::result::Result<String, String> {
        let name = name(source);
        let Some(package) = source.package else {
            let scripts = &self.repository.workspace.root_scripts;
            return match &source.report.task {
                Some(task) if scripts.contains(task) => Ok(task.clone()),
                Some(task) => Err(format!(
                    "the package in the root has no script `{task}`, which is the task of {name} in \
                     verify.reports"
                )),
                None => Err(format!(
                    "{name} is about no single package, so nobody knows what writes it; give its \
                     entry in verify.reports the `root` of its package, or the `task` in the root"
                )),
            };
        };
        if let Some(task) = &source.report.task {
            return match package.scripts.contains(task) {
                true => Ok(task.clone()),
                false => Err(format!(
                    "{} has no script `{task}`, which is the task of {name} in verify.reports",
                    package.name
                )),
            };
        }
        let scripts = self.repository.scripts(package);
        let is_mixed = all.iter().any(|source| source.report.task.is_some());
        match scripts.as_slice() {
            [script] if !is_mixed => Ok(script.clone()),
            [] => Err(format!(
                "{} has no script `test`; name the one that writes {name} as `task` in \
                 verify.reports",
                package.name
            )),
            _ => Err(format!(
                "{} has several scripts for its tests; name the one that writes {name} as `task` \
                 in verify.reports",
                package.name
            )),
        }
    }

    // [impl:run-plan/fr-003#1]
    /// A unit, or one for each shard.
    fn unit(
        &self,
        package: Option<&Package>,
        task: &str,
        sources: &[&Source],
    ) -> std::result::Result<Vec<Unit>, String> {
        let name = package.map(|package| package.name.as_str());
        // One without a name is called by its directory.
        let bare = name.map(|name| name.trim_start_matches("./"));
        let bare = bare.map(|name| name.strip_prefix('@').unwrap_or(name));
        let mut names = [Some(task), bare].into_iter().flatten();
        if let Some(odd) = names.find(|name| !is_plain(name)) {
            return Err(format!(
                "`{odd}` can mean something else in a command of pnpm or Turborepo; rename it"
            ));
        }
        let shards: BTreeSet<usize> = sources
            .iter()
            .map(|source| source.report.shards.unwrap_or(1))
            .collect();
        let total = match shards.iter().copied().collect::<Vec<_>>().as_slice() {
            [] => 1,
            [total] => *total,
            _ => {
                return Err(format!(
                    "the task `{task}` of {} writes reports with different `shards`; give each its \
                     own task",
                    name.unwrap_or("the root")
                ));
            }
        };
        let turbo = self.repository.turbo_with(package, task);
        let mut command: Vec<String> = vec!["pnpm".into()];
        match (turbo, name) {
            (Some(turbo), _) => {
                command.extend(["exec", "turbo", "run", task].map(String::from));
                // A result from the cache is not one of this run.
                if turbo.is_cached(package, task) {
                    command.push("--force".into());
                }
                // Turborepo calls the root so.
                command.push(format!("--filter={}", name.unwrap_or("//")));
            }
            (None, Some(name)) => {
                let filter = format!("--filter={name}");
                command.extend([filter, "--fail-if-no-match".into()]);
                command.extend(["run", task].map(String::from));
            }
            (None, None) => command.extend(["run", task].map(String::from)),
        }
        let reports: Vec<ExpectedReport> = sources.iter().map(|s| self.expected(s)).collect();
        let units = (1..=total).map(|index| {
            let shard = (total > 1).then_some(Shard { index, total });
            let mut command = command.clone();
            let mut id = slug(&[name.unwrap_or("root"), task]);
            if shard.is_some() {
                // pnpm hands on what follows the name of the script
                if turbo.is_some() {
                    command.push("--".into());
                }
                command.push(format!("--shard={index}/{total}"));
                id += &format!("-{index}-of-{total}");
            }
            Unit {
                id,
                package: name.map(str::to_string),
                dir: package.map_or(".", |package| &package.dir).to_string(),
                task: task.to_string(),
                tool: if turbo.is_some() {
                    Tool::Turbo
                } else {
                    Tool::Pnpm
                },
                command,
                shard,
                reports: reports.clone(),
            }
        });
        Ok(units.collect())
    }

    fn expected(&self, source: &Source) -> ExpectedReport {
        let report = source.report;
        let directory = runners::find(self.runners, &report.runner)
            .and_then(|runner| runner.directory())
            .map(str::to_string);
        ExpectedReport {
            runner: report.runner.clone(),
            source: report.source.clone(),
            root: match source.root.as_str() {
                "" => ".".to_string(),
                root => root.to_string(),
            },
            results: report.results.clone().or(directory),
            projects: report.projects.clone(),
        }
    }
}

impl Wanted<'_> {
    // [impl:run-plan/fr-004#1]
    /// The gate asks for each report that can be about one of its tests, so its
    /// question is asked here, too.
    fn needs(&self, source: &Source) -> bool {
        let is_about = |path: &str| Path::new(path).starts_with(&source.root);
        self.tests.iter().any(|file| is_about(file))
            || self.packages.iter().any(|dir| is_about(dir))
    }
}

/// How people find the entry in the settings.
fn name(source: &Source) -> String {
    match &source.report.source {
        Some(name) => format!("the source `{name}`"),
        None if source.root.is_empty() => format!("the results of {}", source.report.runner),
        None => format!(
            "the results of {} in `{}`",
            source.report.runner, source.root
        ),
    }
}

/// Letters, digits and single dashes.
fn slug(names: &[&str]) -> String {
    let joined = names.join("-");
    let parts = joined.split(|c: char| !c.is_ascii_alphanumeric());
    let parts: Vec<&str> = parts.filter(|part| !part.is_empty()).collect();
    parts.join("-").to_ascii_lowercase()
}
