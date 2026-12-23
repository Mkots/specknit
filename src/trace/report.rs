//! What `specknit trace` found, for the destinations besides stdout.

use std::collections::BTreeMap;
use std::path::Path;

use flashtrace::report_json::{LocationDocument, ReportDocument};
use serde::Serialize;

use super::view::ViewInfo;
use crate::codeowners::{self, Codeowners, Ownership};
use crate::error::Outcome;
use crate::publish::{self, Publish};

/// The report with its owners.
#[derive(Debug, Serialize)]
pub struct TraceReport {
    #[serde(flatten)]
    document: ReportDocument,
    /// Set when the report is limited to one feature.
    #[serde(skip_serializing_if = "Option::is_none")]
    view: Option<ViewInfo>,
    /// Set when owners were looked up.
    #[serde(skip_serializing_if = "Option::is_none")]
    codeowners: Option<codeowners::Source>,
    /// By the file of a defective item or a problem.
    owners: BTreeMap<String, Ownership>,
}

impl TraceReport {
    pub(super) fn new(
        document: ReportDocument,
        view: Option<ViewInfo>,
        cwd: &Path,
        owners: Option<&Codeowners>,
    ) -> Self {
        let defective = document.items.iter().filter(|item| item.defective);
        let files = defective
            .map(|item| &item.location.file)
            .chain(document.problems.iter().map(|p| &p.location.file));
        let mut by_file = BTreeMap::new();
        if let Some(owners) = owners {
            for file in files {
                if !by_file.contains_key(file)
                    && let Some(ownership) = owners.of(cwd, file)
                {
                    by_file.insert(file.clone(), ownership);
                }
            }
        }
        Self {
            document,
            view,
            codeowners: owners.map(|owners| owners.source.clone()),
            owners: by_file,
        }
    }
}

impl Publish for TraceReport {
    const COMMAND: &'static str = "trace";
    const TEMPLATE: &'static str = include_str!("../../assets/reports/trace.html");

    fn outcome(&self) -> Outcome {
        Outcome::of(self.document.ok)
    }

    fn feature(&self) -> Option<&str> {
        self.view.as_ref().map(|view| view.group.as_str())
    }

    fn counts(&self) -> Vec<(&'static str, usize)> {
        let summary = &self.document.summary;
        let mut counts = vec![
            ("items", summary.items),
            ("ok", summary.ok_items),
            ("only shallow-covered", summary.shallow_covered_items),
            ("defective", summary.defective_items),
            ("problems", summary.problems),
        ];
        if let Some(view) = &self.view {
            let outside = view.outside_defective_items + view.outside_problems;
            counts.push(("defects in other features", outside));
        }
        counts
    }

    fn entries(&self) -> Vec<String> {
        let at = |location: &LocationDocument| publish::place(&location.file, Some(location.line));
        let items = self.document.items.iter().filter(|item| item.defective);
        let items = items.map(|item| {
            let defects = item.defects.iter().map(|d| publish::prose(&d.message));
            format!(
                "{} at {}: {}",
                publish::code(&item.id),
                at(&item.location),
                publish::enumerate(defects.collect())
            )
        });
        let problems = self.document.problems.iter();
        let problems = problems.map(|problem| {
            format!(
                "{} {}",
                at(&problem.location),
                publish::prose(&problem.message)
            )
        });
        items.chain(problems).collect()
    }
}
