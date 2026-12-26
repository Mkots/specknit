//! One state of a project, as every command sees it.
//!
//! A command asks a [`Snapshot`] for the requirements, the results of the tests
//! and what the tests rely on, and nobody else loads them. Each part is loaded
//! when somebody asks for it and only once, so a command pays for nothing that
//! it does not need, and two parts of a command cannot disagree. An error stays with the
//! part that has it.
//!
//! Both sides of a comparison have a snapshot, see [`Snapshot::beside`]. A
//! command that writes files makes a new one afterwards.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::error::Result;
use crate::git::BaseTree;
use crate::inputs::{Declared, Files};
use crate::project::Project;
use crate::runners::{Registry, Runner, TestSources, real};
use crate::sources::Sources;
use crate::trace::{Analysis, Evidence, Requirements, Traced};
use crate::verify::{Declarations, Input, Inspection, Reports};
use crate::workspace::Workspace;

/// The declarations of tests, by the name of the runner and the workspace.
type Tests = HashMap<(&'static str, PathBuf), Rc<dyn TestSources>>;

// [impl:gate/fr-011#2]
// [impl:snapshot/fr-001#1]
pub struct Snapshot<'a> {
    pub project: Project,
    /// Where the results of tests are. Both are empty for a command that is
    /// not about results.
    pub runners: &'a Registry,
    pub inputs: Vec<Input>,
    /// What the settings say that tests rely on.
    declared: Vec<Declared>,
    pub(crate) sources: Rc<Sources>,
    /// Files that are only there as long as somebody has this.
    tree: Option<Rc<BaseTree>>,
    pub(crate) reports: RefCell<Reports>,
    /// The only files whose tests matter.
    only: Option<BTreeSet<String>>,
    tests: Rc<RefCell<Tests>>,
    analysis: RefCell<Option<Rc<Analysis>>>,
    keeps_analysis: Cell<bool>,
    requirements: OnceCell<Rc<Requirements>>,
    traced: OnceCell<Rc<Traced>>,
    evidence: OnceCell<Rc<Evidence>>,
    inspection: OnceCell<Inspection>,
    declarations: OnceCell<Declarations>,
    files: OnceCell<Rc<Files>>,
    workspace: OnceCell<Rc<Option<Workspace>>>,
}

impl Snapshot<'static> {
    /// The project without results of tests.
    pub fn of(project: &Project) -> Self {
        Self::new(project, &[], &[], &[])
    }
}

impl<'a> Snapshot<'a> {
    /// `declared` is what tests rely on although their source does not say so.
    pub fn new(
        project: &Project,
        runners: &'a Registry,
        inputs: &[Input],
        declared: &[Declared],
    ) -> Self {
        Self {
            project: project.clone(),
            runners,
            inputs: inputs.to_vec(),
            declared: declared.to_vec(),
            sources: Rc::default(),
            tree: None,
            reports: RefCell::new(Reports::new(project, None)),
            only: None,
            tests: Rc::default(),
            analysis: RefCell::default(),
            keeps_analysis: Cell::default(),
            requirements: OnceCell::new(),
            traced: OnceCell::new(),
            evidence: OnceCell::new(),
            inspection: OnceCell::new(),
            declarations: OnceCell::new(),
            files: OnceCell::new(),
            workspace: OnceCell::new(),
        }
    }

    // [impl:snapshot/fr-003#1]
    /// Another state of the same project, such as the base of a comparison.
    /// What is the same in both is parsed once.
    pub fn beside(&self, tree: &Rc<BaseTree>) -> Snapshot<'static> {
        Snapshot {
            sources: self.sources.clone(),
            tree: Some(tree.clone()),
            declared: self.declared.clone(),
            ..Snapshot::of(&tree.project)
        }
    }

    /// The same state, but only with the tests in these files. Reports about
    /// others are left out, also if they cannot be used.
    pub fn limited_to(&self, files: BTreeSet<String>) -> Self {
        let wanted = files.iter().map(|file| self.project.root().join(file));
        let wanted = wanted.map(|file| real(&file)).collect();
        Self {
            reports: RefCell::new(Reports::new(&self.project, Some(wanted))),
            only: Some(files),
            ..self.with_results(self.runners, &self.inputs)
        }
    }

    /// The same state with other results of tests.
    pub fn with_results<'b>(&self, runners: &'b Registry, inputs: &[Input]) -> Snapshot<'b> {
        Snapshot {
            sources: self.sources.clone(),
            tree: self.tree.clone(),
            tests: self.tests.clone(),
            analysis: self.analysis.clone(),
            keeps_analysis: self.keeps_analysis.clone(),
            requirements: self.requirements.clone(),
            traced: self.traced.clone(),
            evidence: self.evidence.clone(),
            files: self.files.clone(),
            workspace: self.workspace.clone(),
            ..Snapshot::new(&self.project, runners, inputs, &self.declared)
        }
    }

    /// The same state for a command that knows the settings.
    pub fn declaring(self, declared: &[Declared]) -> Self {
        Self {
            declared: declared.to_vec(),
            files: OnceCell::new(),
            ..self
        }
    }

    /// Whether the tests in a file matter, with its path from the root.
    pub(crate) fn has_tests_of(&self, file: &str) -> bool {
        self.only.as_ref().is_none_or(|only| only.contains(file))
    }

    /// Whether a report about a workspace matters.
    pub(crate) fn is_wanted(&self, workspace: &Path) -> bool {
        self.reports.borrow().is_about(workspace)
    }

    /// What flashtrace found, for its own report.
    pub(crate) fn analysis(&self) -> Result<Rc<Analysis>> {
        self.keeps_analysis.set(true);
        self.traced_once()
    }

    /// The one run of flashtrace, for the parts that are made of it.
    fn traced_once(&self) -> Result<Rc<Analysis>> {
        if let Some(analysis) = &*self.analysis.borrow() {
            return Ok(analysis.clone());
        }
        let analysis = Rc::new(Analysis::new(&self.project)?);
        *self.analysis.borrow_mut() = Some(analysis.clone());
        Ok(analysis)
    }

    /// The tags of tests and the traced files.
    pub fn evidence(&self) -> Result<&Evidence> {
        let evidence = once(&self.evidence, || match self.traced.get() {
            Some(traced) => Ok(traced.evidence.clone()),
            None => {
                let analysis = self.traced_once()?;
                Ok(Rc::new(Evidence::new(&analysis, &self.project)))
            }
        });
        evidence.map(|evidence| &**evidence)
    }

    pub fn requirements(&self) -> Result<&Requirements> {
        let requirements = once(&self.requirements, || {
            let analysis = self.traced_once()?;
            let requirements = Requirements::of(&analysis, &self.project);
            // Nobody asks for the tags or defects of a base, and it is large.
            if self.tree.is_some() {
                self.analysis.take();
            }
            Ok(Rc::new(requirements))
        });
        requirements.map(|requirements| &**requirements)
    }

    /// The tags and the defects, each at its requirement.
    pub fn traced(&self) -> Result<&Traced> {
        let requirements = self.requirements()?;
        let traced = once(&self.traced, || {
            let analysis = self.traced_once()?;
            let traced = Traced::new(&analysis, &self.project, requirements);
            // It is large, and all other parts are there now.
            if !self.keeps_analysis.get() {
                self.analysis.take();
            }
            Ok(Rc::new(traced))
        });
        traced.map(|traced| &**traced)
    }

    /// The tests that a runner finds in the workspace at `root`.
    pub(crate) fn tests(&self, runner: &dyn Runner, root: &Path) -> Result<Rc<dyn TestSources>> {
        let key = (runner.name(), root.to_path_buf());
        if let Some(tests) = self.tests.borrow().get(&key) {
            return Ok(tests.clone());
        }
        let tests = runner.sources(&self.sources, self.project.root(), root)?;
        let tests: Rc<dyn TestSources> = Rc::from(tests);
        self.tests.borrow_mut().insert(key, tests.clone());
        Ok(tests)
    }

    pub fn inspection(&self) -> Result<&Inspection> {
        once(&self.inspection, || Inspection::load(self))
    }

    pub fn declarations(&self) -> Result<&Declarations> {
        once(&self.declarations, || Declarations::load(self))
    }

    /// For what tests rely on.
    pub fn files(&self) -> Result<&Files> {
        let files = once(&self.files, || {
            Files::new(self, &self.declared).map(Rc::new)
        });
        files.map(|files| &**files)
    }

    /// How many sources were read for what tests rely on.
    pub fn parsed(&self) -> usize {
        self.files.get().map_or(0, |files| files.parsed())
    }

    /// The packages, if the project says that it has some.
    pub fn workspace(&self) -> Result<Option<&Workspace>> {
        let workspace = once(&self.workspace, || {
            Workspace::load(&self.project).map(Rc::new)
        });
        workspace.map(|workspace| workspace.as_ref().as_ref())
    }
}

/// The value in `cell`. A failure is not kept.
fn once<T>(cell: &OnceCell<T>, load: impl FnOnce() -> Result<T>) -> Result<&T> {
    if cell.get().is_none() {
        let _ = cell.set(load()?);
    }
    Ok(cell.get().expect("it was set"))
}
