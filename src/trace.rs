//! `specknit trace`: flashtrace over the whole project.
//!
//! The only module that runs the `flashtrace` crate. Without `--feature` the
//! output is what the flashtrace binary prints for the same tree, byte for
//! byte. With it, the whole project is still analyzed and the finished report
//! is narrowed. Narrowing the input instead, as `flashtrace --tags` does,
//! would turn other features' code into `unwanted` items.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use flashtrace::analyze::{Summary, analyze, is_clean};
use flashtrace::defects::Problem;
use flashtrace::files::collect_files;
use flashtrace::ids::{Forward, Item, canonical_id};
use flashtrace::parse_code::parse_code;
use flashtrace::parse_spec::spec_parser_for;
use flashtrace::paths::{display_relative, extension_of};
use flashtrace::report::report;
use flashtrace::report_json::{
    ItemDocument, LocationDocument, ReportDocument, build_report_document, report_json,
};
use serde::Serialize;

use crate::codeowners::{self, Codeowners, Ownership};
use crate::error::{Error, Outcome, Result};
use crate::ident::{self, FeatureGroup};
use crate::output::{Report, emit};
use crate::project::Project;
use crate::publish::{self, Publish};

/// Version of the linked crate, which it does not export. The JSON report
/// carries it; a test holds it against Cargo.lock.
pub const FLASHTRACE_VERSION: &str = "0.15.1";

#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Group, directory name or path of the only feature to show.
    pub feature: Option<String>,
    pub verbose: bool,
    pub json: bool,
}

// [impl:core/fr-001#1]
/// Trace the project, print the report and return it. Reported paths are
/// relative to `cwd`, as flashtrace does it.
pub fn run(
    project: &Project,
    cwd: &Path,
    options: &Options,
    owners: Option<&Codeowners>,
) -> Result<TraceReport> {
    let traced = trace(project)?;
    if let Some(feature) = &options.feature {
        let document = traced.document(cwd);
        let scope = Scope::resolve(project, cwd, feature, &document)?;
        let view = FeatureView::new(document, scope, options.verbose);
        emit(&view, options.json);
        return Ok(TraceReport::new(
            view.document,
            Some(view.view),
            cwd,
            owners,
        ));
    }
    if options.json {
        report_json(
            &traced.items,
            &traced.forwards,
            &traced.problems,
            cwd,
            FLASHTRACE_VERSION,
        );
    } else {
        report(&traced.items, &traced.problems, cwd, options.verbose);
    }
    Ok(TraceReport::new(traced.document(cwd), None, cwd, owners))
}

/// What was printed, for the other destinations.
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
    fn new(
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
    const TEMPLATE: &'static str = include_str!("../assets/reports/trace.html");

    fn outcome(&self) -> Outcome {
        outcome(self.document.ok)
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

fn outcome(clean: bool) -> Outcome {
    if clean {
        Outcome::Clean
    } else {
        Outcome::Defects
    }
}

struct Traced {
    files: Vec<String>,
    items: Vec<Item>,
    forwards: Vec<Forward>,
    problems: Vec<Problem>,
}

impl Traced {
    fn document(&self, cwd: &Path) -> ReportDocument {
        build_report_document(
            &self.items,
            &self.forwards,
            &self.problems,
            cwd,
            FLASHTRACE_VERSION,
        )
    }
}

/// Every file that is traced, as an absolute path.
pub fn files(project: &Project) -> Result<Vec<PathBuf>> {
    Ok(collect(project)?.into_iter().map(PathBuf::from).collect())
}

fn collect(project: &Project) -> Result<Vec<String>> {
    let root = project.root().to_string_lossy().into_owned();
    collect_files(&[root]).map_err(|error| Error::usage(error.to_string()))
}

/// The main flow of the flashtrace CLI, which the crate keeps private.
fn trace(project: &Project) -> Result<Traced> {
    let files = collect(project)?;
    let mut items = Vec::new();
    let mut forwards = Vec::new();
    let mut problems = Vec::new();
    for file in &files {
        let bytes = std::fs::read(file).map_err(Error::io("read", Path::new(file)))?;
        let text = String::from_utf8_lossy(&bytes);
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let parse = spec_parser_for(&extension_of(file)).unwrap_or(parse_code);
        items.extend(parse(file, text, &mut problems, &mut forwards));
    }
    analyze(&mut items, &mut forwards, &mut problems);
    Ok(Traced {
        files,
        items,
        forwards,
        problems,
    })
}

/// What `specknit verify` holds against the results of a test run.
pub struct Evidence {
    pub test_tags: Vec<TestTag>,
    /// Every file that was traced.
    pub files: Vec<PathBuf>,
    /// Defective items and problems of the project.
    pub defects: usize,
}

/// A tag of the kind `test` in code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TestTag {
    pub id: String,
    /// Relative to the working directory, as in the trace.
    pub file: String,
    pub line: usize,
    /// The requirements and design items that need this test.
    pub wanted_by: Vec<String>,
}

pub fn evidence(project: &Project, cwd: &Path) -> Result<Evidence> {
    let traced = trace(project)?;
    let document = traced.document(cwd);
    let test_tags = document
        .items
        .iter()
        .filter(|item| item.origin == "code" && item.id.starts_with("test:"))
        .map(|item| TestTag {
            id: item.id.clone(),
            file: item.location.file.clone(),
            line: item.location.line,
            wanted_by: item.wanted_by.iter().map(|by| by.id.clone()).collect(),
        })
        .collect();
    Ok(Evidence {
        test_tags,
        files: traced.files.iter().map(PathBuf::from).collect(),
        defects: document.summary.defective_items + document.summary.problems,
    })
}

/// What belongs to one feature: its ID group and its directory.
#[derive(Debug)]
struct Scope {
    group: String,
    /// `<dir>/` prefixes as the report spells them; empty for a group that
    /// exists in IDs only.
    dirs: Vec<String>,
    other_dirs: Vec<String>,
}

impl Scope {
    fn resolve(
        project: &Project,
        cwd: &Path,
        feature: &str,
        document: &ReportDocument,
    ) -> Result<Scope> {
        let name = feature.trim_end_matches(['/', '\\']);
        let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
        let specs = project.specs_dir();
        let features = ident::feature_groups(&specs).map_err(Error::io("read", &specs))?;
        let dir_name = |f: &FeatureGroup| {
            let name = f.dir.file_name().unwrap_or_default();
            name.to_string_lossy().into_owned()
        };
        let group = match features.iter().find(|f| dir_name(f) == name) {
            Some(feature) => feature
                .group
                .clone()
                .map_err(|error| Error::usage(error.to_string()))?,
            None => name.to_string(),
        };
        let is_own = |f: &FeatureGroup| f.group.as_ref() == Ok(&group);
        let known = features.iter().any(is_own)
            || document.items.iter().any(|item| in_group(&item.id, &group));
        if group.is_empty() || !known {
            let names: Vec<String> = features.iter().map(dir_name).collect();
            return Err(Error::usage(if names.is_empty() {
                format!("unknown feature \"{feature}\"; specs/ has no features")
            } else {
                format!(
                    "unknown feature \"{feature}\" (known: {})",
                    names.join(", ")
                )
            }));
        }
        let prefix = |f: &FeatureGroup| {
            if f.dir == cwd {
                // files below the working directory are shown without a prefix
                String::new()
            } else {
                display_relative(cwd, &f.dir.to_string_lossy()).replace('\\', "/") + "/"
            }
        };
        let (own, other): (Vec<_>, Vec<_>) = features.iter().partition(|f| is_own(f));
        Ok(Scope {
            dirs: own.into_iter().map(prefix).collect(),
            other_dirs: other.into_iter().map(prefix).collect(),
            group,
        })
    }

    fn owns_file(&self, file: &str) -> bool {
        contains(&self.dirs, file)
    }

    fn owns_id(&self, id: &str) -> bool {
        in_group(id, &self.group)
    }
}

/// Whether one of the directory prefixes holds `file`. An empty prefix is the
/// working directory, which holds everything not reached through `..`.
fn contains(prefixes: &[String], file: &str) -> bool {
    prefixes.iter().any(|prefix| {
        if prefix.is_empty() {
            !file.starts_with("../")
        } else {
            file.starts_with(prefix)
        }
    })
}

/// `req:login/fr-001#1` is in `login`, and so is `req:login/session/a#1`.
fn in_group(id: &str, group: &str) -> bool {
    id.split_once(':')
        .and_then(|(_, path)| path.strip_prefix(group))
        .is_some_and(|rest| rest.starts_with('/'))
}

/// flashtrace's report narrowed to one feature, plus what was left out.
#[derive(Debug, Serialize)]
struct FeatureView {
    #[serde(flatten)]
    document: ReportDocument,
    view: ViewInfo,
    /// Status and location by canonical ID over the whole project, so an edge
    /// leaving the feature is not shown as missing.
    #[serde(skip)]
    index: HashMap<String, (&'static str, String)>,
    #[serde(skip)]
    verbose: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ViewInfo {
    group: String,
    /// Defective items and problems of the project that this view omits.
    outside_defective_items: usize,
    outside_problems: usize,
}

impl FeatureView {
    // [impl:core/fr-003#1]
    // [impl:monorepo/fr-002#1]
    fn new(mut document: ReportDocument, scope: Scope, verbose: bool) -> Self {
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
            verbose,
        }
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

impl Report for FeatureView {
    fn text(&self) -> String {
        let mut lines = vec![format!("Feature {}", self.view.group), String::new()];
        for item in &self.document.items {
            if !self.verbose && !item.defective {
                continue;
            }
            let title = item
                .title
                .as_ref()
                .map_or(String::new(), |title| format!(" \"{title}\""));
            let (mark, at) = (mark(item.status), place(&item.location));
            if self.verbose {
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

    fn outcome(&self) -> Outcome {
        outcome(self.document.ok)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reported_version_is_the_linked_one() {
        let lock = include_str!("../Cargo.lock");
        assert!(lock.contains(&format!(
            "name = \"flashtrace\"\nversion = \"{FLASHTRACE_VERSION}\"\n"
        )));
    }

    #[test]
    fn a_group_owns_its_ids_and_nested_ones_only() {
        assert!(in_group("req:login/fr-001#1", "login"));
        assert!(in_group("impl:login/session/a#1", "login"));
        assert!(!in_group("req:login-page/fr-001#1", "login"));
        assert!(!in_group("req:login#1", "login"));
        assert!(!in_group("req:auth/login/a#1", "login"));
    }
}
