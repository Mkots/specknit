//! Which files the coverage of each test is needed for.
//!
//! An export of `llvm-cov` has every file of the program, so one for each test
//! adds up to gigabytes. [`super::measure`] only looks at the code that is
//! linked to the requirements of a test. Whoever collects the evidence can ask
//! for that first.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::Serialize;

use super::{pairs, targets};
use crate::error::{Error, Result};
use crate::output::Report;
use crate::runners::real;
use crate::snapshot::Snapshot;
use crate::verify::{Inspection, TagReport};

/// The attempts of a run that verify a requirement.
#[derive(Debug, Serialize)]
pub struct CoverageFiles {
    run: String,
    attempts: Vec<AttemptFiles>,
}

/// An attempt in the terms of nextest, and the files with its code.
#[derive(Debug, Serialize)]
struct AttemptFiles {
    binary: String,
    test: String,
    attempt: usize,
    /// Absolute. Empty if the requirements have no code in Rust.
    files: BTreeSet<PathBuf>,
}

// [impl:execution/fr-008#1]
/// The files for the attempts of `run`. Other reports of the project may still
/// be missing. An error means that no usable report has such an attempt.
pub fn coverage_files(snapshot: &Snapshot, run: &str) -> Result<CoverageFiles> {
    let root = snapshot.project.root();
    let inspection = Inspection::load(snapshot)?;
    let reasons = inspection.reports.iter().filter_map(|report| {
        let name = report.results.as_ref().unwrap_or(&report.root);
        let reason = report.reason.as_ref()?;
        Some(format!("\n{name}: {reason}"))
    });
    let reasons: String = reasons.collect();

    let tags = inspection.tags.into_iter().map(|found| TagReport {
        tag: found.tag,
        verified: false,
        tests: found.tests,
        reason: found.reason,
        not_applicable: found.not_applicable,
        unknown_inputs: found.doubts,
        ownership: None,
    });
    let tags: Vec<TagReport> = tags.collect();
    let mut attempts: BTreeMap<_, BTreeSet<PathBuf>> = BTreeMap::new();
    for (requirement, linked) in pairs(&snapshot.project, root, &tags, snapshot.requirements()?) {
        let Ok(attempt) = linked.attempt() else {
            continue;
        };
        if attempt.run.as_deref() != Some(run) {
            continue;
        }
        let files = attempts
            .entry((&attempt.binary, &attempt.test, attempt.number))
            .or_default();
        let links = targets(requirement).filter(|link| !link.outdated);
        let links = links.map(|link| root.join(&link.file));
        files.extend(
            links
                .filter(|file| file.extension() == Some("rs".as_ref()))
                .map(|file| real(&file)),
        );
    }
    if attempts.is_empty() {
        return Err(Error::usage(format!(
            "no usable report has a passed test of the run {run} that verifies a requirement{reasons}"
        )));
    }
    let mut lines = attempts.values().flatten();
    if let Some(file) = lines.find(|file| file.to_string_lossy().contains(['\t', '\n'])) {
        return Err(Error::usage(format!(
            "a path with a tab or a line break cannot be listed: {}",
            file.display()
        )));
    }
    let attempts = attempts.into_iter();
    let attempts = attempts.map(|((binary, test, attempt), files)| AttemptFiles {
        binary: binary.clone(),
        test: test.clone(),
        attempt,
        files,
    });
    Ok(CoverageFiles {
        run: run.to_string(),
        attempts: attempts.collect(),
    })
}

impl Report for CoverageFiles {
    /// For shell scripts: binary, test, attempt and file, with tabs between
    /// them. An attempt without files has one line with an empty file.
    fn text(&self) -> String {
        let mut lines = Vec::new();
        for found in &self.attempts {
            let (binary, test, attempt) = (&found.binary, &found.test, found.attempt);
            let mut add = |file: &str| lines.push(format!("{binary}\t{test}\t{attempt}\t{file}"));
            if found.files.is_empty() {
                add("");
            }
            for file in &found.files {
                add(&file.to_string_lossy());
            }
        }
        lines.join("\n")
    }
}
