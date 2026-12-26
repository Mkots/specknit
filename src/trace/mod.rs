//! `specknit trace`: flashtrace over the whole project.
//!
//! The only module that traces with the `flashtrace` crate. Without `--feature`
//! the output is what the flashtrace binary prints for the same tree, byte for
//! byte. With it, the whole project is still analyzed and the finished report
//! is narrowed. Narrowing the input instead, as `flashtrace --tags` does,
//! would turn other features' code into `unwanted` items.
//!
//! [`trace`] computes the result, and [`Trace`] prints it or turns it into a
//! report. [`Evidence`] and [`Requirements`] are what other commands need from the
//! trace, and [`Traced`] has both and the defects. They get it from a
//! [`Snapshot`], which traces once. [`Graph`] the links between
//! requirements.

mod analysis;
mod defects;
mod evidence;
mod graph;
mod lookup;
mod report;
mod requirements;
mod scope;
mod view;

use std::path::{Path, PathBuf};
use std::rc::Rc;

use flashtrace::paths::display_relative;
use flashtrace::report::report;
use flashtrace::report_json::serialize_report_document;

use crate::codeowners::Codeowners;
use crate::error::Result;
use crate::output::{Printed, print_line, to_json};
use crate::snapshot::Snapshot;
use scope::Scope;
pub use scope::in_group;
use view::FeatureView;

pub(crate) use analysis::Analysis;
pub use analysis::{FLASHTRACE_VERSION, files};
pub use defects::{Defect, Traced};
pub use evidence::{Evidence, TestTag};
pub use graph::{
    Direction, Edge, Graph, Node, Reached, Relation, Resolution, Traversal, feature_of,
};
pub use report::TraceReport;
pub use requirements::{Link, Requirement, Requirements, can_be_traced, fits, is_test, same_id};

#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Group, directory name or path of the only feature to show.
    pub feature: Option<String>,
    pub verbose: bool,
    pub json: bool,
}

/// Trace the project, print the report and return it.
pub fn run(
    snapshot: &Snapshot,
    cwd: &Path,
    options: &Options,
    owners: Option<&Codeowners>,
) -> Result<Printed<TraceReport>> {
    let trace = trace(snapshot, cwd, options.feature.as_deref())?;
    let written = trace.print(options.verbose, options.json);
    Ok(Printed {
        report: trace.into_report(owners),
        written,
    })
}

/// The finished analysis of a project, not shown yet.
pub struct Trace {
    analysis: Rc<Analysis>,
    /// Set when the trace is limited to one feature.
    view: Option<FeatureView>,
    cwd: PathBuf,
}

/// A path as the trace shows it to someone in `cwd`.
pub fn shown(cwd: &Path, file: &Path) -> String {
    display_relative(cwd, &file.to_string_lossy())
}

// [impl:core/fr-001#1]
/// Trace the project. Reported paths are relative to `cwd`, as flashtrace does
/// it. With `feature`, the result is limited to that one.
pub fn trace(snapshot: &Snapshot, cwd: &Path, feature: Option<&str>) -> Result<Trace> {
    let analysis = snapshot.analysis()?;
    let view = match feature {
        Some(feature) => {
            let document = analysis.document(cwd);
            let scope = Scope::resolve(&snapshot.project, cwd, feature, &document)?;
            Some(FeatureView::new(document, scope))
        }
        None => None,
    };
    Ok(Trace {
        analysis,
        view,
        cwd: cwd.to_path_buf(),
    })
}

impl Trace {
    /// Print to stdout. The text for the whole project is only available from a
    /// function of flashtrace that prints it and ignores failed writes, so
    /// they go unnoticed there.
    pub fn print(&self, verbose: bool, json: bool) -> Result<()> {
        match &self.view {
            Some(view) if json => print_line(&to_json(view)?),
            Some(view) => print_line(&view.text(verbose)),
            None if json => {
                let document = self.analysis.document(&self.cwd);
                print_line(&serialize_report_document(&document))
            }
            None => {
                let Analysis {
                    items, problems, ..
                } = &*self.analysis;
                report(items, problems, &self.cwd, verbose);
                Ok(())
            }
        }
    }

    /// The same result for the other destinations.
    pub fn into_report(self, owners: Option<&Codeowners>) -> TraceReport {
        let (document, view) = match self.view {
            Some(view) => (view.document, Some(view.view)),
            None => (self.analysis.document(&self.cwd), None),
        };
        TraceReport::new(document, view, &self.cwd, owners)
    }
}
