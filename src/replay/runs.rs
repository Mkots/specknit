//! The reports of the three combinations, and whether they are about the files
//! of the plan.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use serde_json::Value;

use super::plan::{Pair, Plan, short};
use crate::error::{Error, Result};
use crate::runners::{
    Selection, Specknit, Status, Suite, TestCase, TestRun, TestSources, Tested, Unresolved,
};
use crate::snapshot::Snapshot;
use crate::verify::reports;

/// The version of the tests, and then that of the code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Combination {
    OldOld,
    NewNew,
    OldNew,
}

/// Whose reports list each test of a file, also those that a filter left out.
const LISTS_ALL: &str = "vitest";

/// How a test ended, and the cases that it had.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    pub passed: bool,
    /// Sorted. Generated cases can share a title, so each of them counts.
    pub cases: Vec<(Vec<String>, Option<String>)>,
}

/// Everything that ran in one combination.
pub struct Runs {
    combination: Combination,
    runs: Vec<TestRun>,
    /// Where its tests are.
    root: PathBuf,
    tests: Rc<dyn TestSources>,
}

impl Combination {
    /// Its directory.
    pub fn name(self) -> &'static str {
        match self {
            Self::OldOld => "old-old",
            Self::NewNew => "new-new",
            Self::OldNew => "old-new",
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Self::OldOld => "the old test on the old code",
            Self::NewNew => "the new test on the new code",
            Self::OldNew => "the old test on the new code",
        }
    }
}

impl Runs {
    // [impl:replay/fr-003#1]
    /// The reports below `results`. `snapshot` is the side whose tests ran. An
    /// error says why they are no answer to the plan.
    pub fn load(
        snapshot: &Snapshot,
        combination: Combination,
        results: &Path,
        plan: &Plan,
    ) -> Result<Self> {
        let dir = results.join(combination.name());
        let refused = |reason: String| {
            let (place, words) = (dir.display(), combination.words());
            Error::usage(format!("no usable results of {words} in {place}: {reason}"))
        };
        if !dir.is_dir() {
            return Err(refused("there is no such directory".to_string()));
        }
        let root = snapshot.project.root().to_path_buf();
        let mut parts = Vec::new();
        for file in reports::files(&dir)? {
            let text = std::fs::read_to_string(&file).map_err(Error::io("read", &file))?;
            let name = file.strip_prefix(&dir).unwrap_or(&file).display();
            let refused = |reason: String| refused(format!("{name}: {reason}"));
            let run = Specknit::parse(&text, &root).map_err(refused)?;
            let value: Value = serde_json::from_str(&text).map_err(Error::Json)?;
            if value["complete"] != true {
                let reason = "the run did not come to its end";
                return Err(refused(reason.to_string()));
            }
            check_content(&run, combination, plan).map_err(refused)?;
            parts.push((file.clone(), text, run));
        }
        if parts.is_empty() {
            return Err(refused("there is no report".to_string()));
        }
        Ok(Self {
            combination,
            runs: reports::joined(parts).map_err(refused)?,
            tests: snapshot.tests(&Specknit, &root)?,
            root,
        })
    }

    /// How the test of a pair ended, or why that proves nothing.
    pub fn ended(&self, pair: &Pair) -> std::result::Result<Ended, String> {
        let line = match self.combination {
            Combination::NewNew => pair.lines[1],
            Combination::OldOld | Combination::OldNew => pair.lines[0],
        };
        let selected = self.tests.select(&self.root.join(&pair.file), line);
        let selected = selected.map_err(|unresolved| match unresolved {
            Unresolved::Here(reason) | Unresolved::Elsewhere(reason) => reason,
        })?;
        let mut cases = Vec::new();
        for selection in &selected {
            cases.extend(self.cases(selection, &pair.file)?);
        }
        judge(&cases)
    }

    // [impl:replay/fr-005#1]
    /// The cases of a declaration, if nothing is missing.
    fn cases(
        &self,
        selection: &Selection,
        file: &str,
    ) -> std::result::Result<Vec<&TestCase>, String> {
        let mut found = Vec::new();
        let mut is_there = false;
        for run in &self.runs {
            let in_file = || {
                run.cases
                    .iter()
                    .filter(|case| case.suite == selection.suite)
            };
            let concerns = |error: &&crate::runners::RunError| match &error.file {
                Some(file) => selection.suite == Suite::File(file.clone()),
                None => in_file().next().is_some(),
            };
            if let Some(error) = run.errors.iter().find(concerns) {
                let message = error.message.lines().next().unwrap_or_default();
                return Err(format!("there was an error outside of a test: {message}"));
            }
            if in_file().next().is_none() {
                continue;
            }
            is_there = true;
            let partial = run.partial.as_ref();
            if let Some(problem) = run.problems.iter().find(|it| Some(*it) != partial) {
                return Err(problem.clone());
            }
            let lists_all = run
                .origin
                .as_ref()
                .is_some_and(|it| it.producer == LISTS_ALL);
            if let Some(partial) = partial.filter(|_| selection.open && !lists_all) {
                return Err(format!(
                    "only a run of all tests knows its cases, and {partial}"
                ));
            }
            if in_file().all(|case| case.place.is_none()) {
                return Err(format!(
                    "the report has no positions of the tests in {file}; set \
                     `includeTaskLocation` in the configuration of Vitest"
                ));
            }
            found.extend(in_file().filter(|case| selection.names.contain(case)));
        }
        if !is_there {
            return Err(format!("no report has a test of {file}"));
        }
        for test in &selection.tests {
            let count = found.iter().filter(|case| test.names.contain(case)).count();
            if count < test.cases {
                return Err(format!("\"{}\" has no result", test.path.join(" > ")));
            }
        }
        match found.is_empty() {
            true => Err("it has no result".to_string()),
            false => Ok(found),
        }
    }
}

fn judge(cases: &[&TestCase]) -> std::result::Result<Ended, String> {
    let mut passed = true;
    for case in cases {
        let doubt = match case.status {
            Status::Passed => continue,
            Status::Failed => {
                passed = false;
                continue;
            }
            Status::Flaky => "passed only when it was repeated",
            Status::ExpectedFailure => "is declared to fail",
            Status::Skipped => "was skipped",
            Status::NotRun => "did not run",
        };
        return Err(format!("\"{}\" {doubt}", case.path.join(" > ")));
    }
    let cases = cases
        .iter()
        .map(|case| (case.path.clone(), case.context.clone()));
    let mut cases: Vec<_> = cases.collect();
    cases.sort();
    Ok(Ended { passed, cases })
}

/// Whether a run had exactly the files that the plan asks for.
fn check_content(
    run: &TestRun,
    combination: Combination,
    plan: &Plan,
) -> std::result::Result<(), String> {
    let (commit, restored) = match combination {
        Combination::OldOld => (&plan.base, None),
        Combination::NewNew => (&plan.head, None),
        Combination::OldNew => (&plan.head, Some(&plan.restore)),
    };
    let Some(tested) = &run.tested else {
        return Err("the report does not say which files were tested".to_string());
    };
    let Tested { commit: of, files } = tested;
    if of != commit {
        let (of, commit) = (short(of), short(commit));
        return Err(format!("it is about the commit {of} instead of {commit}"));
    }
    let wanted = restored.into_iter().flatten();
    let wanted = wanted.map(|restored| (&restored.file, Some(&restored.id)));
    let wanted: BTreeMap<&String, Option<&String>> = wanted.collect();
    let found = files.iter().flatten();
    let found: BTreeMap<&String, Option<&String>> =
        found.map(|(file, id)| (file, id.as_ref())).collect();
    if let Some(file) = wanted.keys().find(|file| !found.contains_key(*file)) {
        return Err(format!("{file} was not brought back from the base"));
    }
    let mut files = found.iter();
    match files.find(|(file, id)| wanted.get(*file) != Some(*id)) {
        Some((file, _)) if wanted.contains_key(file) => {
            Err(format!("{file} was not the version of the base"))
        }
        Some((file, _)) => Err(format!(
            "{file} was another one than in the commit, and the plan does not say so"
        )),
        None => Ok(()),
    }
}
