//! What several evaluations of one project need, each loaded when somebody asks
//! for it and only once.

use std::cell::OnceCell;
use std::collections::BTreeSet;

use super::declarations::Declarations;
use super::inspection::{Inspection, inspect_traced};
use super::source::Input;
use crate::error::Result;
use crate::inputs::{Declared, Files};
use crate::project::Project;
use crate::runners::Registry;
use crate::trace::{Requirements, Traced};

// [impl:gate/fr-011#1]
pub struct Shared<'a> {
    pub project: &'a Project,
    pub runners: &'a Registry,
    pub inputs: &'a [Input],
    /// The only files whose tests matter.
    only: Option<BTreeSet<String>>,
    traced: OnceCell<Traced>,
    inspection: OnceCell<Inspection>,
    declarations: OnceCell<Declarations>,
    files: OnceCell<Files>,
}

impl<'a> Shared<'a> {
    pub fn new(project: &'a Project, runners: &'a Registry, inputs: &'a [Input]) -> Self {
        Self {
            project,
            runners,
            inputs,
            only: None,
            traced: OnceCell::new(),
            inspection: OnceCell::new(),
            declarations: OnceCell::new(),
            files: OnceCell::new(),
        }
    }

    /// Look only at the tests in these files. Reports about others are left
    /// out, also if they cannot be used.
    pub fn limit_to(&mut self, files: BTreeSet<String>) {
        self.only = Some(files);
        self.inspection = OnceCell::new();
    }

    pub fn traced(&self) -> Result<&Traced> {
        once(&self.traced, || Traced::load(self.project))
    }

    pub fn requirements(&self) -> Result<&Requirements> {
        Ok(&self.traced()?.requirements)
    }

    pub fn inspection(&self) -> Result<&Inspection> {
        once(&self.inspection, || {
            let evidence = &self.traced()?.evidence;
            let only = self.only.as_ref();
            inspect_traced(self.project, self.runners, self.inputs, evidence, only)
        })
    }

    pub fn declarations(&self) -> Result<&Declarations> {
        once(&self.declarations, || {
            Declarations::load(self.project, self.runners, self.inputs)
        })
    }

    /// For what tests rely on. `declared` is the same in every call.
    pub fn files(&self, declared: &[Declared]) -> Result<&Files> {
        once(&self.files, || {
            Ok(Files::new(self.project, self.requirements()?, declared))
        })
    }

    /// How many sources were read for what tests rely on.
    pub fn parsed(&self) -> usize {
        self.files.get().map_or(0, Files::parsed)
    }
}

/// The value in `cell`. A failure is not kept.
fn once<T>(cell: &OnceCell<T>, load: impl FnOnce() -> Result<T>) -> Result<&T> {
    if cell.get().is_none() {
        let _ = cell.set(load()?);
    }
    Ok(cell.get().expect("it was set"))
}
