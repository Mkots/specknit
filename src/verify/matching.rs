//! From the place of a tag to the results of its tests.

use std::collections::HashSet;
use std::path::Path;

use super::report::TestReport;
use super::source::Source;
use crate::project::Project;
use crate::runners::{Selection, Status, Suite, Unresolved, real};

type Selected<'a> = (&'a Source, Vec<Selection>);

// [impl:runners/fr-007#1]
/// The tests behind a tag, with each report that is about them, or the reason
/// why there are none.
pub fn select<'a>(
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
pub fn results(selected: &[Selected], project: &Project) -> Vec<TestReport> {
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
