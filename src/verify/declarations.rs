//! The source of tagged tests. Whether there are results does not matter.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::matching::Workspaces;
use crate::error::Result;
use crate::runners::{Declaration, TestSources, Unresolved, real};
use crate::snapshot::Snapshot;

pub struct Declarations {
    sources: Vec<Rc<dyn TestSources>>,
    workspaces: Workspaces,
    /// Workspaces that cannot be used, and why.
    unusable: Vec<(PathBuf, String)>,
}

impl Declarations {
    /// Prepare the workspaces that the inputs of a snapshot name. One that cannot be used is
    /// only a problem for the tests in it.
    pub fn load(snapshot: &Snapshot) -> Result<Self> {
        let (runners, inputs) = (snapshot.runners, &snapshot.inputs);
        let mut known = Vec::new();
        let mut declarations = Self {
            sources: Vec::new(),
            workspaces: Workspaces::default(),
            unusable: Vec::new(),
        };
        if inputs.is_empty() {
            // the reports that are looked for without settings, before a run
            for runner in runners.iter().filter(|runner| runner.directory().is_some()) {
                let sources = snapshot.tests(*runner, snapshot.project.root())?;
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
            match snapshot.tests(runner, &input.root) {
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
