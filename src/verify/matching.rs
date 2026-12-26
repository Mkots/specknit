//! From the place of a tag to the results of its tests.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::projects::{Exceptions, NotApplicable};
use super::report::{Attempt, TestReport};
use super::retries::{RetryPolicy, UNTOLD};
use super::source::Source;
use crate::runners::{RunError, Selection, Status, Suite, TestCase, TestSources, Unresolved, real};
use crate::trace::TestTag;

/// Sources by the directory that all their files are in. They are named by
/// their place in a list.
#[derive(Default)]
pub struct Workspaces {
    by_directory: HashMap<PathBuf, Vec<usize>>,
    /// Those that can know any file.
    others: Vec<usize>,
}

impl Workspaces {
    pub fn of<'a>(sources: impl Iterator<Item = &'a dyn TestSources>) -> Self {
        let mut found = Self::default();
        for (index, source) in sources.enumerate() {
            let places = match source.workspace() {
                Some(root) => found.by_directory.entry(root.to_path_buf()).or_default(),
                None => &mut found.others,
            };
            places.push(index);
        }
        found
    }

    /// The sources that can know `file`, a path from [`real`],
    /// in the order of the list.
    pub fn around(&self, file: &Path) -> Vec<usize> {
        let directories = file.ancestors();
        let known = directories.filter_map(|dir| self.by_directory.get(dir));
        let mut found: Vec<usize> = known.flatten().chain(&self.others).copied().collect();
        found.sort_unstable();
        found
    }
}

/// A source, and what a tag stands for in it.
pub type Selected<'a> = (&'a Source, Vec<Selection>);

/// Sources, and which of them can know a file.
pub struct Sources<'a> {
    all: &'a [Source],
    workspaces: Workspaces,
}

impl<'a> Sources<'a> {
    pub fn new(all: &'a [Source]) -> Self {
        Self {
            all,
            workspaces: Workspaces::of(all.iter().map(|source| &*source.tests)),
        }
    }

    // [impl:runners/fr-007#1]
    /// The tests behind a tag, with each report that is about them, or the
    /// reason why there are none.
    pub fn select(
        &self,
        file: &Path,
        line: usize,
    ) -> std::result::Result<Vec<Selected<'a>>, String> {
        let real_file = real(file);
        let mut found = Vec::new();
        for index in self.workspaces.around(&real_file) {
            let source = &self.all[index];
            match source.tests.select(file, line) {
                Ok(selections) => found.push((source, Ok(selections))),
                Err(Unresolved::Here(reason)) => found.push((source, Err(reason))),
                Err(Unresolved::Elsewhere(_)) => {}
            }
        }
        if found.is_empty() {
            return Err(self.elsewhere(file, line));
        }
        // Several runners can understand a file. Those that ran it count, and if
        // none did, those that find a test in it.
        let suite = Suite::File(real_file);
        let ran = |source: &Source| source.in_suite(&suite).next().is_some();
        if found.iter().any(|(source, _)| ran(source)) {
            found.retain(|(source, _)| ran(source));
        } else if found.iter().any(|(_, selections)| selections.is_ok()) {
            found.retain(|(_, selections)| selections.is_ok());
        }
        found
            .into_iter()
            .map(|(source, selections)| Ok((source, selections?)))
            .collect()
    }

    /// Why no source knows a file.
    fn elsewhere(&self, file: &Path, line: usize) -> String {
        let answers = self
            .all
            .iter()
            .map(|source| source.tests.select(file, line));
        let mut reasons: Vec<String> = answers
            .filter_map(|answer| match answer {
                Err(Unresolved::Elsewhere(reason)) => Some(reason),
                _ => None,
            })
            .collect();
        reasons.dedup();
        reasons.join("; ")
    }
}

// [impl:reporters/fr-006#1]
/// Why the cases of the selected tests do not prove anything, if they do not.
pub fn unproven(selected: &[Selected]) -> Option<String> {
    let mut is_open = false;
    let mut is_found = false;
    for (source, selections) in selected {
        for selection in selections {
            if selection.open
                && let Some(partial) = &source.run.partial
            {
                return Some(format!(
                    "only a complete run knows how many cases the test has, and {partial} ({})",
                    source.results.display()
                ));
            }
            is_open |= selection.open;
            is_found |= source
                .cases(&selection.suite, &selection.names)
                .next()
                .is_some();
            let mut in_file = source.in_suite(&selection.suite).peekable();
            // Rust tests are found by name
            let has_places = source.run.origin.is_none() || in_file.peek().is_none();
            if !has_places && in_file.all(|case| case.place.is_none()) {
                return Some(format!(
                    "the report of {} has no positions of the tests in this file",
                    source.producer()
                ));
            }
        }
    }
    (is_open && !is_found).then(|| {
        "no case in the results has the position of the test at the tag: it did not run, has no \
         rows, or the runner reports another position"
            .to_string()
    })
}

// [impl:reporters/fr-008#1]
// [impl:verify/fr-013#1]
/// Why a passed test can have been repeated without a word about it, if that
/// matters.
pub fn untold(selected: &[Selected]) -> Option<String> {
    for (source, selections) in selected {
        if source.retries.policy != RetryPolicy::Fail {
            continue;
        }
        for selection in selections {
            let mut cases = source.cases(&selection.suite, &selection.names);
            if cases.any(|case| case.status == Status::Passed && !case.tells_attempts) {
                let producer = source.producer();
                return Some(format!("for tests of {producer}, {UNTOLD}"));
            }
        }
    }
    None
}

/// Errors outside of tests that concern the selected ones, as failures.
fn failures(selected: &[Selected], root: &Path) -> Vec<TestReport> {
    let mut found: Vec<TestReport> = Vec::new();
    for (source, selections) in selected {
        for error in &source.run.errors {
            let concerns = |selection: &Selection| match &error.file {
                None => true,
                Some(file) if selection.suite != Suite::File(file.clone()) => false,
                Some(_) if error.suites.is_empty() => true,
                Some(_) => {
                    let mut cases = source.cases(&selection.suite, &selection.names);
                    cases.any(|case| is_below(case, error))
                }
            };
            if !selections.iter().any(concerns) {
                continue;
            }
            let suite = match &error.file {
                Some(file) => shown(file, root),
                None => source.producer().to_string(),
            };
            let titles = error.suites.iter().map(|suite| suite.title.as_str());
            let message = error.message.lines().next().unwrap_or_default();
            let message = format!("error outside of a test: {message}");
            let path = titles.filter(|title| !title.is_empty());
            let path = path.chain([message.as_str()]);
            found.push(TestReport {
                suite,
                name: path.collect::<Vec<_>>().join(source.runner.separator()),
                context: error.context.clone(),
                status: Status::Failed,
                accepts_flaky: true,
                place: None,
                attempt: None,
            });
        }
    }
    found
}

/// Whether the suite of an error is around a case.
fn is_below(case: &TestCase, error: &RunError) -> bool {
    case.suites.starts_with(&error.suites)
        && (error.context.is_none() || error.context == case.context)
}

fn shown(file: &Path, root: &Path) -> String {
    let file = file.strip_prefix(root).unwrap_or(file);
    file.display().to_string()
}

/// What the results say about a tag.
pub struct Results {
    pub tests: Vec<TestReport>,
    /// The projects that were left out, with a reason.
    pub not_applicable: Vec<NotApplicable>,
}

/// Every execution of the selected tests, and the tests without one. Files are
/// shown relative to `root`, which is a path from [`real`].
pub fn results(
    selected: &[Selected],
    root: &Path,
    tag: &TestTag,
    exceptions: &Exceptions,
) -> Results {
    let mut not_applicable: Vec<NotApplicable> = Vec::new();
    let mut tests = Vec::new();
    let mut missing = HashSet::new();
    for (source, selections) in selected {
        let name = |path: &[String]| path.join(source.runner.separator());
        let applicable = exceptions.applicable(source, tag);
        for selection in selections {
            let suite = match &selection.suite {
                Suite::Name(name) => name.clone(),
                Suite::File(file) => shown(file, root),
            };
            let cases = || source.cases(&selection.suite, &selection.names);
            // A test that is skipped where it does not apply is no gap.
            let counts = |case: &&TestCase| {
                let is_context =
                    |item: &NotApplicable| case.context.as_ref() == Some(&item.project);
                case.status != Status::Skipped || !applicable.left_out.iter().any(is_context)
            };
            tests.extend(cases().filter(counts).map(|case| TestReport {
                suite: suite.clone(),
                name: name(&case.path),
                context: case.context.clone(),
                place: case.place,
                status: case.status,
                accepts_flaky: source.retries.policy != RetryPolicy::Fail,
                attempt: case.passing_attempt.map(|number| Attempt {
                    run: source.run.id.clone(),
                    binary: suite.clone(),
                    test: name(&case.path),
                    number,
                }),
            }));
            // [impl:reporters/fr-020#1]
            for project in &applicable.required {
                let is_there = |case: &TestCase| case.context.as_ref() == Some(project);
                // two tests can have the same name
                let test = |case: &TestCase| (case.path.clone(), case.place);
                let mut known: HashSet<_> =
                    cases().filter(|case| is_there(case)).map(test).collect();
                for case in cases() {
                    if known.insert(test(case)) {
                        tests.push(TestReport {
                            suite: suite.clone(),
                            name: name(&case.path),
                            context: Some(project.clone()),
                            place: case.place,
                            status: Status::NotRun,
                            accepts_flaky: true,
                            attempt: None,
                        });
                    }
                }
            }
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
                    place: None,
                    status: Status::NotRun,
                    accepts_flaky: true,
                    attempt: None,
                });
            }
        }
        for item in applicable.left_out {
            if !not_applicable.contains(&item) {
                not_applicable.push(item);
            }
        }
    }
    tests.extend(failures(selected, root));
    Results {
        tests,
        not_applicable,
    }
}
