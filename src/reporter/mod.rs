//! `specknit reporter`: help for people who write a reporter for another test
//! runner.
//!
//! `validate` looks at reports as `specknit verify` does, but without a
//! project. `conformance` compares what a reporter wrote about prescribed tests
//! with what happened in them, see `cases`.

pub mod cases;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Outcome, Result};
use crate::files;
use crate::output::Report;
use crate::runners::{Specknit, TestRun};
use crate::verify::reports;
use cases::{CASES, Case, Written};

/// The verdict of `specknit reporter validate`.
#[derive(Debug, Serialize)]
pub struct Validation {
    pub ok: bool,
    pub files: Vec<ValidatedFile>,
    /// Why the reports do not belong together, if each is right by itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ValidatedFile {
    pub file: PathBuf,
    /// Why it is no report.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    /// What the format allows and `specknit verify` cannot work with, or only
    /// with less certainty.
    pub notes: Vec<String>,
}

// [impl:conformance/fr-001#1]
/// Check reports, or all of them below directories. An error means that one
/// cannot be read or that there is none.
pub fn validate(places: &[PathBuf]) -> Result<Validation> {
    let mut checked = Vec::new();
    let mut runs = Vec::new();
    for place in places {
        for file in reports_in(place)? {
            let text = text(&file)?;
            let mut result = ValidatedFile {
                file: file.clone(),
                problem: None,
                notes: Vec::new(),
            };
            match Specknit::parse(&text, Path::new("")) {
                Ok(run) => {
                    result.notes = notes(&run);
                    runs.push((file, text, run));
                }
                Err(problem) => result.problem = Some(problem),
            }
            checked.push(result);
        }
    }
    let all_right = checked.iter().all(|file| file.problem.is_none());
    let problem = match all_right {
        true => reports::joined(runs).err(),
        false => None,
    };
    Ok(Validation {
        ok: all_right && problem.is_none(),
        files: checked,
        problem,
    })
}

/// The files of a place that has to have some.
fn reports_in(place: &Path) -> Result<Vec<PathBuf>> {
    let files = reports::files(place)?;
    if files.is_empty() {
        let place = place.display();
        return Err(Error::usage(format!("there is no report in {place}")));
    }
    Ok(files)
}

fn text(file: &Path) -> Result<String> {
    std::fs::read_to_string(file).map_err(Error::io("read", file))
}

// [impl:conformance/fr-002#1]
fn notes(run: &TestRun) -> Vec<String> {
    let mut notes = Vec::new();
    let without = run.cases.iter().filter(|case| case.place.is_none()).count();
    if without > 0 {
        notes.push(format!(
            "{without} of {} tests have no `line` and `column`, so no tag can be linked to them",
            run.cases.len()
        ));
    }
    let untold = run.cases.iter().filter(|case| !case.tells_attempts).count();
    if untold > 0 {
        notes.push(format!(
            "{untold} of {} tests have no `attempts`, so nobody knows whether they were repeated",
            run.cases.len()
        ));
    }
    if run.tested.is_none() {
        notes.push(
            "neither `commit` nor `workingTree` says what was tested, so only the times of files \
             tell whether the report is current"
                .to_string(),
        );
    }
    let problems = run.problems.iter();
    notes.extend(problems.map(|problem| format!("`specknit verify` is not clean: {problem}")));
    notes
}

impl Report for Validation {
    fn text(&self) -> String {
        let mut lines = Vec::new();
        for file in &self.files {
            let mark = if file.problem.is_none() { "✔" } else { "✘" };
            lines.push(format!("{mark} {}", file.file.display()));
            lines.extend(file.problem.iter().map(|problem| format!("    {problem}")));
            lines.extend(file.notes.iter().map(|note| format!("    • {note}")));
        }
        if let Some(problem) = &self.problem {
            lines.push(format!("✘ together  {problem}"));
        }
        lines.push(String::new());
        lines.push(if self.ok { "ok" } else { "not ok" }.to_string());
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}

/// The verdict of `specknit reporter conformance`.
#[derive(Debug, Serialize)]
pub struct Conformance {
    pub ok: bool,
    pub cases: Vec<CaseResult>,
}

#[derive(Debug, Serialize)]
pub struct CaseResult {
    pub name: &'static str,
    /// What the case is about, an ID in specknit's own specs.
    pub requirement: &'static str,
    pub state: CaseState,
    /// What the reports say wrongly, or why the case does not apply.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CaseState {
    Passed,
    Failed,
    Missing,
    NotSupported,
}

/// The file next to the cases.
const EXCEPTIONS: &str = "conformance.toml";

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Exceptions {
    not_supported: BTreeMap<String, String>,
}

// [impl:conformance/fr-003#1]
/// Compare the reports in `dir`, in a directory for each case, with what the
/// cases prescribe. An error means that there is nothing to compare.
pub fn conformance(dir: &Path) -> Result<Conformance> {
    let known = |name: &str| CASES.iter().any(|case| case.name == name);
    let mut found = false;
    for entry in std::fs::read_dir(dir).map_err(Error::io("read", dir))? {
        let entry = entry.map_err(Error::io("read", dir))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !entry.path().is_dir() || name.starts_with('.') {
            continue;
        }
        if !known(&name) {
            return Err(Error::usage(format!(
                "{}: there is no case `{name}`; `specknit reporter conformance --list` has all",
                entry.path().display()
            )));
        }
        found = true;
    }
    if !found {
        return Err(Error::usage(format!(
            "{} has no directory with the reports of a case; `specknit reporter conformance \
             --list` says what to run",
            dir.display()
        )));
    }
    let exceptions = exceptions(dir)?;
    let mut results = Vec::new();
    for case in &CASES {
        let place = dir.join(case.name);
        let reason = exceptions.not_supported.get(case.name);
        let (state, reason) = match (place.is_dir(), reason) {
            (false, Some(reason)) => (CaseState::NotSupported, Some(reason.clone())),
            (false, None) => (CaseState::Missing, Some(format!("run: {}", case.run))),
            (true, _) => match judge(case, &place)? {
                Ok(()) => (CaseState::Passed, None),
                Err(reason) => (CaseState::Failed, Some(reason)),
            },
        };
        results.push(CaseResult {
            name: case.name,
            requirement: case.requirement,
            state,
            reason,
        });
    }
    let is_fine =
        |result: &CaseResult| matches!(result.state, CaseState::Passed | CaseState::NotSupported);
    Ok(Conformance {
        ok: results.iter().all(is_fine),
        cases: results,
    })
}

// [impl:conformance/fr-004#1]
/// What the runner cannot do, as far as a case may be left out.
fn exceptions(dir: &Path) -> Result<Exceptions> {
    let file = dir.join(EXCEPTIONS);
    let refused = |reason: String| Error::usage(format!("{}: {reason}", file.display()));
    let Some(text) = files::read_text_optional(&file)? else {
        return Ok(Exceptions::default());
    };
    let exceptions: Exceptions =
        toml::from_str(&text).map_err(|error| refused(error.message().replace('\n', ", ")))?;
    for (name, reason) in &exceptions.not_supported {
        let case = CASES.iter().find(|case| case.name == name);
        let case = case.ok_or_else(|| refused(format!("there is no case `{name}`")))?;
        if !case.optional {
            return Err(refused(format!(
                "`{name}` cannot be left out: without it, `specknit verify` could be wrong"
            )));
        }
        if reason.trim().is_empty() {
            return Err(refused(format!("`{name}` needs a reason")));
        }
    }
    Ok(exceptions)
}

/// The error of the outer result is one of the file system.
fn judge(case: &Case, place: &Path) -> Result<std::result::Result<(), String>> {
    let mut written = Vec::new();
    for file in reports::files(place)? {
        let text = text(&file)?;
        match Specknit::parse(&text, Path::new("")) {
            Ok(run) => written.push((file, text, run)),
            Err(reason) => return Ok(Err(format!("{}: {reason}", file.display()))),
        }
    }
    if written.is_empty() {
        return Ok(Err("there is no report".to_string()));
    }
    Ok((case.check)(&Written(written)))
}

impl Report for Conformance {
    fn text(&self) -> String {
        let width = CASES.iter().map(|case| case.name.len()).max();
        let width = width.unwrap_or_default();
        let mut lines = Vec::new();
        for case in &self.cases {
            let (mark, word) = match case.state {
                CaseState::Passed => ("✔", ""),
                CaseState::Failed => ("✘", ""),
                CaseState::Missing => ("✘", "missing, "),
                CaseState::NotSupported => ("-", "not supported: "),
            };
            let name = case.name;
            let requirement = case.requirement;
            lines.push(format!("{mark} {name:width$}  {requirement}"));
            let reason = case.reason.iter();
            lines.extend(reason.map(|reason| format!("    {word}{reason}")));
        }
        lines.push(String::new());
        lines.push(if self.ok { "ok" } else { "not ok" }.to_string());
        lines.join("\n")
    }

    fn outcome(&self) -> Outcome {
        Outcome::of(self.ok)
    }
}

/// The cases, for somebody who has to write their tests.
#[derive(Debug, Serialize)]
pub struct CaseList {
    pub cases: &'static [Case],
}

pub fn list() -> CaseList {
    CaseList { cases: &CASES }
}

impl Report for CaseList {
    fn text(&self) -> String {
        let mut lines = Vec::new();
        for case in self.cases {
            let optional = if case.optional { "  (optional)" } else { "" };
            lines.push(format!("{}  {}{optional}", case.name, case.requirement));
            lines.push(format!("    run   {}", case.run));
            lines.push(format!("    says  {}", case.says));
        }
        lines.join("\n")
    }
}
