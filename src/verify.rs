//! `specknit verify`: the trace, backed by the results of a test run.
//!
//! flashtrace proves that a test exists for a requirement. This command adds
//! that the test passed. It reads the report of a run and starts none itself.

use std::path::{Path, PathBuf};

use jiff::Timestamp;
use serde::Serialize;

use crate::codeowners::{self, Codeowners, Ownership};
use crate::error::{Error, Outcome, Result};
use crate::junit::{self, Status, TestRun};
use crate::output::Report;
use crate::project::Project;
use crate::publish::{self, Publish};
use crate::rust_tests::{self, RustTests};
use crate::trace::{self, TestTag};

#[derive(Debug, Serialize)]
pub struct VerifyReport {
    pub ok: bool,
    pub results: PathBuf,
    pub tags: Vec<TagReport>,
    pub summary: Summary,
    /// Set when owners were looked up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub codeowners: Option<codeowners::Source>,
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
    pub status: Status,
}

/// Check the project against `results`, by default where nextest writes them.
pub fn verify(project: &Project, cwd: &Path, results: Option<&Path>) -> Result<VerifyReport> {
    let evidence = trace::evidence(project, cwd)?;
    let rust = RustTests::load(project.root())?;
    let results = match results {
        Some(path) => cwd.join(path),
        None => rust.default_report(),
    };
    let run = junit::read(&results, rust_tests::HINT)?;
    // the report itself can be among the traced files
    let traced = evidence.files.iter();
    let traced = traced.filter(|file| !file.starts_with(&rust.target_directory));
    refuse_outdated(project, &run, traced.chain(&rust.sources))?;

    let tags: Vec<TagReport> = evidence
        .test_tags
        .into_iter()
        .map(|tag| check_tag(tag, cwd, &rust, &run))
        .collect();
    let summary = Summary {
        tags: tags.len(),
        verified: tags.iter().filter(|tag| tag.verified).count(),
        trace_defects: evidence.defects,
    };
    Ok(VerifyReport {
        // [impl:verify/fr-002#1]
        ok: summary.verified == summary.tags && summary.trace_defects == 0,
        results,
        tags,
        summary,
        codeowners: None,
    })
}

// [impl:verify/fr-006#1]
/// A report says nothing about code that was changed after the run started.
fn refuse_outdated<'a>(
    project: &Project,
    run: &TestRun,
    files: impl Iterator<Item = &'a PathBuf>,
) -> Result<()> {
    // documents that change while the work is tracked, not what is tested
    let documents = ["specs", ".specify", ".claude"].map(|dir| project.root().join(dir));
    for file in files {
        if documents.iter().any(|dir| file.starts_with(dir)) {
            continue;
        }
        // Cargo.lock need not exist
        let Ok(modified) = std::fs::metadata(file).and_then(|data| data.modified()) else {
            continue;
        };
        if Timestamp::try_from(modified).is_ok_and(|modified| modified > run.started)
            && !publish::is_html_report(file)
        {
            return Err(Error::usage(format!(
                "the test results are older than {}; run the tests again",
                file.display()
            )));
        }
    }
    Ok(())
}

// [impl:verify/fr-001#1]
fn check_tag(tag: TestTag, cwd: &Path, rust: &RustTests, run: &TestRun) -> TagReport {
    let selections = match rust.select(&cwd.join(&tag.file), tag.line) {
        Ok(selections) => selections,
        Err(reason) => {
            return TagReport {
                tag,
                verified: false,
                tests: Vec::new(),
                reason: Some(reason),
                ownership: None,
            };
        }
    };
    let mut tests = Vec::new();
    for selection in selections {
        let results: Vec<_> = run
            .results
            .iter()
            .filter(|r| r.suite == selection.binary && selection.contains(&r.name))
            .collect();
        let missing = selection.tests.iter().filter_map(|test| {
            let found = results.iter().filter(|r| test.produces(&r.name)).count();
            let name = match found {
                0 => test.path.clone(),
                _ if found < test.cases => {
                    format!(
                        "{} ({} of {} cases)",
                        test.path,
                        test.cases - found,
                        test.cases
                    )
                }
                _ => return None,
            };
            Some((name, Status::NotRun))
        });
        let found = results.iter().map(|r| (r.name.clone(), r.status));
        tests.extend(found.chain(missing).map(|(name, status)| TestReport {
            suite: selection.binary.clone(),
            name,
            status,
        }));
    }
    let reason = tests
        .is_empty()
        .then(|| "there is no test at the tag".to_string());
    TagReport {
        verified: reason.is_none() && tests.iter().all(TestReport::passed),
        tag,
        tests,
        reason,
        ownership: None,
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

    fn line(&self) -> String {
        format!("    • {} {}: {}", self.suite, self.name, self.status())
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
            let name = publish::code(&format!("{} {}", test.suite, test.name));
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
