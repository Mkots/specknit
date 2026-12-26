//! The source of tagged tests. Whether there are results does not matter.

use std::path::{Path, PathBuf};

use super::source::Input;
use super::workspaces::Workspaces;
use crate::error::Result;
use crate::project::Project;
use crate::runners::{Declaration, Registry, TestSources, Unresolved, real};

pub struct Declarations {
    sources: Vec<Box<dyn TestSources>>,
    workspaces: Workspaces,
    /// Workspaces that cannot be used, and why.
    unusable: Vec<(PathBuf, String)>,
}

impl Declarations {
    /// Prepare the workspaces that `inputs` name. One that cannot be used is
    /// only a problem for the tests in it.
    pub fn load(project: &Project, runners: &Registry, inputs: &[Input]) -> Result<Self> {
        let mut known = Vec::new();
        let mut declarations = Self {
            sources: Vec::new(),
            workspaces: Workspaces::default(),
            unusable: Vec::new(),
        };
        if inputs.is_empty() {
            // the reports that are looked for without settings, before a run
            for runner in runners.iter().filter(|runner| runner.directory().is_some()) {
                let sources = runner.sources(project.root(), project.root())?;
                declarations.sources.push(sources);
            }
        }
        for input in inputs {
            let runner = input.runner(runners)?;
            // Several reports can be about the same tests.
            if known.contains(&(runner.name(), &input.root)) {
                continue;
            }
            known.push((runner.name(), &input.root));
            match runner.sources(project.root(), &input.root) {
                Ok(sources) => declarations.sources.push(sources),
                Err(error) => {
                    let unusable = (input.root.clone(), error.to_string());
                    declarations.unusable.push(unusable);
                }
            }
        }
        let sources = declarations.sources.iter().map(|sources| &**sources);
        declarations.workspaces = Workspaces::of(sources);
        Ok(declarations)
    }

    // [impl:scenario-review/fr-004#1]
    /// The source of the test at a tag, or the reason why it is uncertain.
    pub fn at(&self, file: &Path, line: usize) -> std::result::Result<Declaration, String> {
        let mut found: Vec<Declaration> = Vec::new();
        let mut here = Vec::new();
        for index in self.workspaces.around(&real(file)) {
            match self.sources[index].declaration(file, line) {
                Ok(declaration) => found.push(declaration),
                Err(Unresolved::Here(reason)) => here.push(reason),
                Err(Unresolved::Elsewhere(_)) => {}
            }
        }
        // Several runners can understand a file, but not all of its tests.
        if let Some(first) = found.pop() {
            return if found.iter().all(|other| *other == first) {
                Ok(first)
            } else {
                Err("the test runners read it differently".to_string())
            };
        }
        let unusable = self.unusable.iter();
        here.extend(
            unusable
                .filter(|(root, _)| file.starts_with(root))
                .map(|(_, reason)| reason.clone()),
        );
        let mut reasons = here;
        if reasons.is_empty() {
            let answers = self.sources.iter();
            let answers = answers.map(|source| source.declaration(file, line));
            reasons.extend(answers.filter_map(|answer| match answer {
                Err(Unresolved::Elsewhere(reason)) => Some(reason),
                _ => None,
            }));
        }
        reasons.dedup();
        if reasons.is_empty() {
            reasons.push("no test runner is configured for it".to_string());
        }
        Err(reasons.join("; "))
    }
}
