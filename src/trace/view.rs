//! flashtrace's report limited to one feature, as data and as text.

use std::collections::HashMap;

use flashtrace::analyze::{Summary, is_clean};
use flashtrace::ids::canonical_id;
use flashtrace::report_json::{ItemDocument, LocationDocument, ReportDocument};
use serde::Serialize;

use super::scope::{Scope, contains};

/// flashtrace's report narrowed to one feature, plus what was left out.
#[derive(Debug, Serialize)]
pub struct FeatureView {
    #[serde(flatten)]
    pub document: ReportDocument,
    pub view: ViewInfo,
    /// Status and location by canonical ID over the whole project, so an edge
    /// leaving the feature is not shown as missing.
    #[serde(skip)]
    index: HashMap<String, (&'static str, String)>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewInfo {
    pub group: String,
    /// Defective items and problems of the project that this view omits.
    pub outside_defective_items: usize,
    pub outside_problems: usize,
}

impl FeatureView {
    // [impl:core/fr-003#1]
    // [impl:monorepo/fr-002#1]
    pub fn new(mut document: ReportDocument, scope: Scope) -> Self {
        let index = document
            .items
            .iter()
            .map(|item| {
                (
                    canonical_id(&item.id),
                    (mark(item.status), place(&item.location)),
                )
            })
            .collect();
        let whole = (document.summary.defective_items, document.summary.problems);

        document
            .items
            .retain(|item| scope.owns_id(&item.id) || scope.owns_file(&item.location.file));
        document.forwards.retain(|forward| {
            scope.owns_id(&forward.from)
                || scope.owns_id(&forward.to)
                || scope.owns_file(&forward.location.file)
        });
        // A problem is not tied to an item, so one that may concern this
        // feature stays: only another feature's own files are left out.
        document.problems.retain(|problem| {
            let file = &problem.location.file;
            scope.owns_file(file) || !contains(&scope.other_dirs, file)
        });

        let count = |test: fn(&ItemDocument) -> bool| {
            document.items.iter().filter(|item| test(item)).count()
        };
        let items = document.items.len();
        let spec_items = count(|item| item.origin == "spec");
        let defective_items = count(|item| item.defective);
        let shallow_covered_items = count(|item| item.status == "shallow-covered");
        document.summary = Summary {
            items,
            spec_items,
            code_items: items - spec_items,
            ok_items: items - defective_items,
            defective_items,
            shallow_covered_items,
            problems: document.problems.len(),
        };
        document.ok = is_clean(&document.summary);

        FeatureView {
            view: ViewInfo {
                group: scope.group,
                outside_defective_items: whole.0 - defective_items,
                outside_problems: whole.1 - document.problems.len(),
            },
            document,
            index,
        }
    }

    /// `verbose` lists every item with its edges, not only the defective ones.
    pub fn text(&self, verbose: bool) -> String {
        let mut lines = vec![format!("Feature {}", self.view.group), String::new()];
        for item in &self.document.items {
            if !verbose && !item.defective {
                continue;
            }
            let title = item
                .title
                .as_ref()
                .map_or(String::new(), |title| format!(" \"{title}\""));
            let (mark, at) = (mark(item.status), place(&item.location));
            if verbose {
                lines.push(format!(
                    "{mark} {}{title}  {at}  [{}]",
                    item.id, item.status
                ));
                self.edges(item, &mut lines);
            } else {
                lines.push(format!("{mark} {}{title}  {at}", item.id));
            }
            for defect in &item.defects {
                let at = defect
                    .location
                    .as_ref()
                    .map_or(String::new(), |location| format!("  {}", place(location)));
                lines.push(format!("    • {}{at}", defect.message));
            }
            lines.push(String::new());
        }
        for problem in &self.document.problems {
            lines.push(format!(
                "⚠ {}  {}",
                problem.message,
                place(&problem.location)
            ));
        }
        if !self.document.problems.is_empty() {
            lines.push(String::new());
        }

        let summary = &self.document.summary;
        lines.push("Summary".to_string());
        lines.push(format!(
            "  items       {}  ({} from specs, {} from code)",
            summary.items, summary.spec_items, summary.code_items
        ));
        let shallow = match summary.shallow_covered_items {
            0 => String::new(),
            count => format!(
                "  ({} deep-covered, {count} only shallow-covered)",
                summary.ok_items - count
            ),
        };
        lines.push(format!("  ok          {}{shallow}", summary.ok_items));
        lines.push(format!("  defective   {}", summary.defective_items));
        if summary.problems > 0 {
            lines.push(format!("  problems    {}", summary.problems));
        }
        let (items, problems) = (
            self.view.outside_defective_items,
            self.view.outside_problems,
        );
        if items + problems > 0 {
            lines.push(format!(
                "  outside     {items} defective, {problems} problems; run `specknit trace` to see them"
            ));
        }
        lines.push(String::new());
        lines.push(if self.document.ok { "ok" } else { "not ok" }.to_string());
        lines.join("\n")
    }

    fn edges(&self, item: &ItemDocument, lines: &mut Vec<String>) {
        let target = |id: &str| match self.index.get(&canonical_id(id)) {
            Some((mark, place)) => format!("{mark} {place}"),
            None => "✘ missing".to_string(),
        };
        if let Some(to) = &item.forwards_to {
            lines.push(format!("    → {to}  {}", target(to)));
        } else {
            for need in &item.needs {
                if need.resolved_to.is_empty() {
                    lines.push(format!("    needs {}  ✘ missing", need.reference));
                }
                for id in &need.resolved_to {
                    let arrow = if *id == need.reference {
                        String::new()
                    } else {
                        format!(" (→ {id})")
                    };
                    lines.push(format!(
                        "    needs {}{arrow}  {}",
                        need.reference,
                        target(id)
                    ));
                }
            }
        }
        for cover in &item.covers {
            lines.push(format!(
                "    covers {}  {}",
                cover.reference,
                target(&cover.reference)
            ));
        }
        for wanting in &item.wanted_by {
            lines.push(format!(
                "    wanted by {}  {}",
                wanting.id,
                place(&wanting.location)
            ));
        }
    }
}

fn mark(status: &str) -> &'static str {
    match status {
        "defective" => "✘",
        "shallow-covered" => "~",
        _ => "✔",
    }
}

fn place(location: &LocationDocument) -> String {
    format!("{}:{}", location.file, location.line)
}
