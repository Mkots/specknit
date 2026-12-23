//! `specknit verify`: the trace, backed by the results of a test run.
//!
//! flashtrace proves that a test exists for a requirement. This command adds
//! that the test passed. It reads the report of a run and starts none itself.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use serde::Serialize;

use crate::codeowners::{self, Codeowners, Ownership};
use crate::error::{Error, Outcome, Result};
use crate::output::Report;
use crate::project::Project;
use crate::publish::{self, Publish};
use crate::runners::{
    self, Names, Registry, Runner, Selection, Status, Suite, TestCase, TestRun, TestSources,
    Unresolved, real,
};
use crate::trace::{self, TestTag};

#[derive(Debug, Serialize)]
pub struct VerifyReport {
    pub ok: bool,
    /// The report, if there is only one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub results: Option<PathBuf>,
    pub sources: Vec<SourceReport>,
    pub tags: Vec<TagReport>,
    pub summary: Summary,
    /// Set when owners were looked up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub codeowners: Option<codeowners::Source>,
}

/// A report that the tags were checked against.
#[derive(Debug, Serialize)]
pub struct SourceReport {
    pub runner: &'static str,
    pub results: PathBuf,
    pub root: PathBuf,
    pub started: String,
}

#[derive(Debug, Serialize)]
pub struct Summary {
    pub tags: usize,
    pub verified: usize,
    /// Defective items and problems that `specknit trace` reports.
    pub trace_defects: usize,
}

#[derive(Debug, Serialize)]
pub struct TagReport {
    #[serde(flatten)]
    pub tag: TestTag,
    pub verified: bool,
    pub tests: Vec<TestReport>,
    /// Why no test belongs to the tag.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Who owns the source file of an unverified tag.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ownership: Option<Ownership>,
}

#[derive(Debug, Serialize)]
pub struct TestReport {
    pub suite: String,
    pub name: String,
    /// The project or browser, if the runner names one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
    pub status: Status,
}

/// A report to check against, before it is read.
#[derive(Debug, Clone)]
pub struct Input {
    /// Name in the registry. Without it, the first runner is meant.
    pub runner: Option<String>,
    /// Without it, the runner's default.
    pub results: Option<PathBuf>,
    /// The workspace that the report is about.
    pub root: PathBuf,
}

/// A report and the declarations of the tests it is about.
struct Source {
    runner: &'static dyn Runner,
    results: PathBuf,
    root: PathBuf,
    tests: Box<dyn TestSources>,
    run: TestRun,
}

impl Source {
    fn load(project: &Project, runners: &Registry, input: &Input) -> Result<Self> {
        let runner = match &input.runner {
            Some(name) => runners::find(runners, name)
                .ok_or_else(|| Error::usage(runners::unknown(runners, name)))?,
            None => *runners.first().expect("there is a runner"),
        };
        let tests = runner.sources(project.root(), &input.root)?;
        let results = input.results.clone().or_else(|| tests.default_report());
        let results = results.ok_or_else(|| {
            Error::usage(format!(
                "the runner {} has no default report\n{}",
                runner.name(),
                runner.hint()
            ))
        })?;
        let run = read(runner, &results, &input.root)?;
        Ok(Self {
            runner,
            results,
            root: input.root.clone(),
            tests,
            run,
        })
    }

    /// The cases that match, by suite and name.
    fn cases<'a>(
        &'a self,
        suite: &'a Suite,
        names: &'a Names,
    ) -> impl Iterator<Item = &'a TestCase> {
        let cases = self.run.cases.iter();
        cases.filter(move |case| case.suite == *suite && names.contain(&case.path))
    }
}

// [impl:verify/fr-008#1]
fn read(runner: &dyn Runner, results: &Path, root: &Path) -> Result<TestRun> {
    let text = std::fs::read_to_string(results).map_err(|error| error.to_string());
    text.and_then(|text| runner.read(&text, root))
        .map_err(|reason| {
            Error::usage(format!(
                "no usable test results in {}: {reason}\n{}",
                results.display(),
                runner.hint()
            ))
        })
}

/// Check the project against the results that `inputs` name.
pub fn verify(
    project: &Project,
    cwd: &Path,
    runners: &Registry,
    inputs: &[Input],
) -> Result<VerifyReport> {
    let evidence = trace::evidence(project, cwd)?;
    let sources = inputs
        .iter()
        .map(|input| Source::load(project, runners, input))
        .collect::<Result<Vec<_>>>()?;
    refuse_outdated(project, &sources, &evidence.files)?;

    let tags: Vec<TagReport> = evidence
        .test_tags
        .into_iter()
        .map(|tag| check_tag(tag, project, cwd, &sources))
        .collect();
    let summary = Summary {
        tags: tags.len(),
        verified: tags.iter().filter(|tag| tag.verified).count(),
        trace_defects: evidence.defects,
    };
    Ok(VerifyReport {
        // [impl:verify/fr-002#1]
        ok: summary.verified == summary.tags && summary.trace_defects == 0,
        results: match sources.as_slice() {
            [source] => Some(source.results.clone()),
            _ => None,
        },
        sources: sources.iter().map(SourceReport::new).collect(),
        tags,
        summary,
        codeowners: None,
    })
}

// [impl:verify/fr-006#1]
// [impl:runners/fr-008#1]
/// A report says nothing about code that was changed after the run started.
fn refuse_outdated(project: &Project, sources: &[Source], traced: &[PathBuf]) -> Result<()> {
    // documents that change while the work is tracked, not what is tested
    let documents = ["specs", ".specify", ".claude"].map(|dir| project.root().join(dir));
    // the reports themselves can be among the traced files
    let is_output = |file: &Path| {
        sources.iter().any(|source| {
            let directory = source.tests.output_directory();
            file == source.results || directory.is_some_and(|dir| file.starts_with(dir))
        })
    };
    let traced: Vec<_> = traced.iter().filter(|file| !is_output(file)).collect();
    for source in sources {
        for file in traced.iter().copied().chain(source.tests.inputs()) {
            if documents.iter().any(|dir| file.starts_with(dir)) {
                continue;
            }
            // Cargo.lock need not exist
            let Ok(modified) = std::fs::metadata(file).and_then(|data| data.modified()) else {
                continue;
            };
            if Timestamp::try_from(modified).is_ok_and(|modified| modified > source.run.started)
                && !publish::is_html_report(file)
            {
                return Err(Error::usage(format!(
                    "the test results in {} are older than {}; run the tests again",
                    source.results.display(),
                    file.display()
                )));
            }
        }
    }
    Ok(())
}

// [impl:verify/fr-001#1]
fn check_tag(tag: TestTag, project: &Project, cwd: &Path, sources: &[Source]) -> TagReport {
    let file = cwd.join(&tag.file);
    let (tests, reason) = match select(&file, tag.line, sources) {
        Ok(selected) => {
            let tests = results(&selected, project);
            let reason = tests
                .is_empty()
                .then(|| "there is no test at the tag".into());
            (tests, reason)
        }
        Err(reason) => (Vec::new(), Some(reason)),
    };
    TagReport {
        verified: reason.is_none() && tests.iter().all(TestReport::passed),
        tag,
        tests,
        reason,
        ownership: None,
    }
}

type Selected<'a> = (&'a Source, Vec<Selection>);

// [impl:runners/fr-007#1]
/// The tests behind a tag, with each report that is about them, or the reason
/// why there are none.
fn select<'a>(
    file: &Path,
    line: usize,
    sources: &'a [Source],
) -> std::result::Result<Vec<Selected<'a>>, String> {
    let mut elsewhere = Vec::new();
    let mut found = Vec::new();
    for source in sources {
        match source.tests.select(file, line) {
            Ok(selections) => found.push((source, Ok(selections))),
            Err(Unresolved::Here(reason)) => found.push((source, Err(reason))),
            Err(Unresolved::Elsewhere(reason)) => elsewhere.push(reason),
        }
    }
    // Several runners can understand a file. Those that ran it count, and if
    // none did, those that find a test in it.
    let suite = Suite::File(real(file));
    let ran = |source: &Source| source.run.cases.iter().any(|case| case.suite == suite);
    if found.iter().any(|(source, _)| ran(source)) {
        found.retain(|(source, _)| ran(source));
    } else if found.iter().any(|(_, selections)| selections.is_ok()) {
        found.retain(|(_, selections)| selections.is_ok());
    }
    if found.is_empty() {
        elsewhere.dedup();
        return Err(elsewhere.join("; "));
    }
    found
        .into_iter()
        .map(|(source, selections)| Ok((source, selections?)))
        .collect()
}

/// Every execution of the selected tests, and the tests without one.
fn results(selected: &[Selected], project: &Project) -> Vec<TestReport> {
    let mut tests = Vec::new();
    let mut missing = HashSet::new();
    for (source, selections) in selected {
        let name = |path: &[String]| path.join(source.runner.separator());
        for selection in selections {
            let suite = match &selection.suite {
                Suite::Name(name) => name.clone(),
                Suite::File(file) => {
                    let root = real(project.root());
                    let file = file.strip_prefix(root).unwrap_or(file);
                    file.display().to_string()
                }
            };
            let cases = source.cases(&selection.suite, &selection.names);
            tests.extend(cases.map(|case| TestReport {
                suite: suite.clone(),
                name: name(&case.path),
                context: case.context.clone(),
                status: case.status,
            }));
            for test in &selection.tests {
                // another report can have the rest, such as that of a shard
                let found: HashSet<_> = selected
                    .iter()
                    .flat_map(|(source, _)| source.cases(&selection.suite, &test.names))
                    .map(|case| &case.path)
                    .collect();
                let found = found.len();
                if found >= test.cases || !missing.insert((&selection.suite, &test.path)) {
                    continue;
                }
                let name = name(&test.path);
                tests.push(TestReport {
                    suite: suite.clone(),
                    name: match found {
                        0 => name,
                        _ => format!("{name} ({} of {} cases)", test.cases - found, test.cases),
                    },
                    context: None,
                    status: Status::NotRun,
                });
            }
        }
    }
    tests
}

impl SourceReport {
    fn new(source: &Source) -> Self {
        Self {
            runner: source.runner.name(),
            results: source.results.clone(),
            root: source.root.clone(),
            started: source.run.started.to_string(),
        }
    }
}

impl VerifyReport {
    // [impl:codeowners/fr-007#1]
    /// Add the owners of each unverified tag, whose file is relative to `cwd`.
    pub fn with_owners(mut self, cwd: &Path, owners: Option<&Codeowners>) -> Self {
        for report in self.tags.iter_mut().filter(|tag| !tag.verified) {
            report.ownership = owners.and_then(|owners| owners.of(cwd, &report.tag.file));
        }
        self.codeowners = owners.map(|owners| owners.source.clone());
        self
    }
}

impl TestReport {
    fn passed(&self) -> bool {
        matches!(self.status, Status::Passed | Status::Flaky)
    }

    fn status(&self) -> &'static str {
        match self.status {
            Status::Passed => "passed",
            Status::Flaky => "flaky, passed when repeated",
            Status::Failed => "failed",
            Status::Skipped => "skipped",
            Status::NotRun => "did not run",
        }
    }

    /// Suite, name and context.
    fn title(&self) -> String {
        let context = self.context.as_ref();
        let context = context.map_or(String::new(), |context| format!(" [{context}]"));
        format!("{} {}{context}", self.suite, self.name)
    }

    fn line(&self) -> String {
        format!("    • {}: {}", self.title(), self.status())
    }
}

impl Report for VerifyReport {
    fn text(&self) -> String {
        let mut lines = Vec::new();
        for report in &self.tags {
            let shown: Vec<String> = report
                .tests
                .iter()
                .filter(|test| test.status != Status::Passed)
                .map(TestReport::line)
                .collect();
            if report.verified && shown.is_empty() {
                continue;
            }
            let tag = &report.tag;
            let mark = if report.verified { "⚠" } else { "✘" };
            lines.push(format!("{mark} {}  {}:{}", tag.id, tag.file, tag.line));
            for id in &tag.wanted_by {
                lines.push(format!("    needed by {id}"));
            }
            if let Some(reason) = &report.reason {
                lines.push(format!("    • {reason}"));
            }
            lines.extend(shown);
            lines.push(String::new());
        }
        let Summary {
            tags,
            verified,
            trace_defects,
        } = self.summary;
        lines.push("Summary".to_string());
        lines.push(format!("  test tags   {tags}"));
        lines.push(format!("  verified    {verified}"));
        lines.push(format!("  unverified  {}", tags - verified));
        if trace_defects > 0 {
            lines.push(format!(
                "  trace       {trace_defects} defects; run `specknit trace` to see them"
            ));
        }
        lines.push(String::new());
        lines.push(if self.ok { "ok" } else { "not ok" }.to_string());
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        if self.ok {
            Outcome::Clean
        } else {
            Outcome::Defects
        }
    }
}

impl Publish for VerifyReport {
    const COMMAND: &'static str = "verify";
    const TEMPLATE: &'static str = include_str!("../assets/reports/verify.html");

    fn outcome(&self) -> Outcome {
        Report::outcome(self)
    }

    fn counts(&self) -> Vec<(&'static str, usize)> {
        let tests = self.tags.iter().flat_map(|tag| &tag.tests);
        vec![
            ("test tags", self.summary.tags),
            ("verified", self.summary.verified),
            ("unverified", self.summary.tags - self.summary.verified),
            (
                "flaky tests",
                tests.filter(|test| test.status == Status::Flaky).count(),
            ),
            ("trace defects", self.summary.trace_defects),
        ]
    }

    fn entries(&self) -> Vec<String> {
        let trace = (self.summary.trace_defects > 0)
            .then(|| "The trace has defects. Run `specknit trace` to see them.".to_string());
        let unverified = self.tags.iter().filter(|tag| !tag.verified);
        trace
            .into_iter()
            .chain(unverified.map(TagReport::entry))
            .collect()
    }
}

impl TagReport {
    /// The tag and why it is not verified, for the run summary.
    fn entry(&self) -> String {
        let tag = &self.tag;
        let wanted_by = match tag.wanted_by.as_slice() {
            [] => String::new(),
            ids => {
                let ids = ids.iter().map(|id| publish::code(id)).collect();
                format!(", needed by {}", publish::enumerate(ids))
            }
        };
        let tests = self.tests.iter().filter(|test| !test.passed());
        let tests = tests.map(|test| {
            let name = publish::code(&test.title());
            format!("{name} {}", test.status())
        });
        let reason = self.reason.iter().map(|reason| publish::prose(reason));
        format!(
            "{} at {}{wanted_by}: {}",
            publish::code(&tag.id),
            publish::place(&tag.file, Some(tag.line)),
            publish::enumerate(reason.chain(tests).collect())
        )
    }
}
