//! Whether a result is still about everything that its test relies on.
//!
//! `freshness` holds the traced files against a whole report. Test data, a
//! snapshot or a helper need not be traced, and only the tests that rely on one
//! are outdated by its change. All commands ask here, so that none takes a test
//! for passed that another one calls outdated.

use std::collections::{BTreeMap, BTreeSet};

use super::freshness::Ran;
use crate::error::Result;
use crate::inputs::{Doubt, Inputs};
use crate::project::Project;
use crate::snapshot::Snapshot;
use crate::trace::TestTag;

/// Where a tag is, from the root of the project.
type Place = (String, usize);

fn place(tag: &TestTag) -> Place {
    (tag.file.clone(), tag.line)
}

/// A report that counts, and the run that it is about.
pub struct Run<'a> {
    /// From the root of the project.
    pub results: String,
    pub ran: &'a mut Ran,
}

/// What tests rely on, by the place of their tags.
pub struct Relying(BTreeMap<Place, Inputs>);

impl Relying {
    // [impl:verify/fr-015#1]
    pub fn of<'t>(snapshot: &Snapshot, tags: impl Iterator<Item = &'t TestTag>) -> Result<Self> {
        let files = snapshot.files()?;
        let declarations = snapshot.declarations()?;
        let mut found = BTreeMap::new();
        for tag in tags {
            found.entry(place(tag)).or_insert_with(|| {
                let path = snapshot.project.root().join(&tag.file);
                // What a test relies on does not depend on its name, which only
                // a run knows for `test.each` and in a loop.
                let start = declarations.at(&path, tag.line);
                let start = start.map(|declaration| declaration.first_line);
                let start = start.or_else(|reason| {
                    let found = files.test_at(&tag.file, tag.line);
                    found.map(|(_, first_line)| first_line).map_err(|_| reason)
                });
                match start {
                    Ok(line) => files.of_test(&tag.file, line),
                    Err(reason) => Inputs {
                        list: Vec::new(),
                        doubts: vec![Doubt {
                            file: tag.file.clone(),
                            line: tag.line,
                            message: format!("its source is not certain, because {reason}"),
                        }],
                        ..Inputs::default()
                    },
                }
            });
        }
        Ok(Self(found))
    }

    /// Why it is not known what a test relies on, each reason once.
    pub fn doubts(&self, tag: &TestTag) -> Vec<String> {
        let doubts = self.0.get(&place(tag));
        let doubts = doubts.into_iter().flat_map(|inputs| &inputs.doubts);
        let doubts: BTreeSet<String> = doubts.map(Doubt::text).collect();
        doubts.into_iter().collect()
    }

    // [impl:gate/fr-010#1]
    /// Why the results of passed tests do not count, by the place of the tag:
    /// something that the test relies on is another one than in the run. Each
    /// tag comes with the reports that have its results.
    pub fn outdated<'t>(
        &self,
        project: &Project,
        runs: &mut [Run],
        passed: impl Iterator<Item = (&'t TestTag, &'t BTreeSet<String>)>,
    ) -> Result<Outdated> {
        let passed = passed.map(|(tag, results)| {
            let inputs = self.0.get(&place(tag)).into_iter();
            let files = inputs.flat_map(|inputs| inputs.list.iter().flat_map(|input| &input.file));
            let files: BTreeSet<&String> = files.collect();
            (place(tag), results, files)
        });
        let passed: Vec<_> = passed.collect();
        // They all read through the same memory.
        if let Some(run) = runs.iter().find(|run| run.ran.is_known()) {
            let all: BTreeSet<&String> = passed
                .iter()
                .flat_map(|(.., files)| files)
                .copied()
                .collect();
            let all: Vec<_> = all.iter().map(|file| project.root().join(file)).collect();
            run.ran
                .read(project, all.iter().map(|file| file.as_path()))?;
        }
        let mut by_results: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (index, run) in runs.iter().enumerate() {
            by_results.entry(&run.results).or_default().push(index);
        }
        let about = passed.iter().map(|(_, results, _)| {
            let found = results
                .iter()
                .filter_map(|path| by_results.get(path.as_str()));
            found.flatten().copied().collect()
        });
        let about: Vec<BTreeSet<usize>> = about.collect();

        let mut known: Vec<BTreeMap<&String, Option<String>>> = vec![BTreeMap::new(); runs.len()];
        let mut found = BTreeMap::new();
        for ((place, _, files), about) in passed.iter().zip(about) {
            for index in about {
                let (Run { results, ran }, known) = (&mut runs[index], &mut known[index]);
                for &file in files {
                    if !known.contains_key(file) {
                        let changed = ran.change(project, &project.root().join(file), false)?;
                        let reason = changed.map(|changed| changed.message(results, file));
                        known.insert(file, reason);
                    }
                    if let Some(reason) = &known[file] {
                        found.entry(place.clone()).or_insert_with(|| reason.clone());
                    }
                }
            }
        }
        Ok(Outdated(found))
    }
}

/// Why the result of a test does not count.
pub struct Outdated(BTreeMap<Place, String>);

impl Outdated {
    pub fn reason(&self, tag: &TestTag) -> Option<&String> {
        self.0.get(&place(tag))
    }
}
