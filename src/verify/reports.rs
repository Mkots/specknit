//! Reports that say themselves where they belong: which of them make a whole.
//!
//! A directory can hold the reports of several sources, each in several shards.
//! They count together only if they are from one run and none is missing.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::source::{Cases, Input, Source, unusable};
use serde::Deserialize;

use crate::error::{Error, Result};
use crate::project::Project;
use crate::runners::{Origin, Runner, TestRun, Tested, real};
use crate::snapshot::Snapshot;
use crate::sources::observe;

/// A report and its file.
struct Part {
    file: PathBuf,
    /// In bytes.
    size: usize,
    run: Rc<TestRun>,
    origin: Origin,
}

impl Part {
    /// Whether both files have the same bytes. This is rarely asked, so nobody
    /// keeps the text for it.
    fn is_copy_of(&self, other: &Self) -> bool {
        let bytes = |part: &Self| std::fs::read(&part.file).ok();
        self.size == other.size && bytes(self).is_some_and(|text| Some(text) == bytes(other))
    }
}

/// The start of a report: enough to know which tests it can have.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Header {
    root: String,
    source_id: String,
}

/// What is in the file of a report.
enum Found {
    Part(Part),
    /// It is about nothing that is wanted. Only its source is known.
    Other(String),
    /// The file, and why it cannot be used.
    Unusable(PathBuf, String),
}

// [impl:scale/fr-006#1]
/// Every report that was read so far, because several inputs can be about the
/// same directory.
pub struct Reports {
    /// Of the project.
    root: PathBuf,
    /// The only files whose tests matter, see [`real`].
    wanted: Option<Vec<PathBuf>>,
    /// By runner and by what an input names.
    places: BTreeMap<(&'static str, PathBuf), Vec<Rc<Found>>>,
    files: BTreeMap<(&'static str, PathBuf), Rc<Found>>,
}

impl Reports {
    pub fn new(project: &Project, wanted: Option<Vec<PathBuf>>) -> Self {
        Self {
            root: project.root().to_path_buf(),
            wanted,
            places: BTreeMap::new(),
            files: BTreeMap::new(),
        }
    }

    /// Whether a report about the directory `root` matters.
    pub fn is_about(&self, root: &Path) -> bool {
        let wanted = self.wanted.as_ref();
        wanted.is_none_or(|files| files.iter().any(|file| file.starts_with(root)))
    }

    /// The reports at `place`, up to the first that cannot be used.
    fn at(&mut self, runner: &'static dyn Runner, place: &Path) -> Result<Vec<Rc<Found>>> {
        let key = (runner.name(), place.to_path_buf());
        if !self.places.contains_key(&key) {
            let mut found = Vec::new();
            for file in files(place)? {
                let report = self.read(runner, file);
                let is_unusable = matches!(*report, Found::Unusable(..));
                found.push(report);
                if is_unusable {
                    break;
                }
            }
            self.places.insert(key.clone(), found);
        }
        Ok(self.places[&key].clone())
    }

    fn read(&mut self, runner: &'static dyn Runner, file: PathBuf) -> Rc<Found> {
        let key = (runner.name(), file);
        if let Some(found) = self.files.get(&key) {
            return found.clone();
        }
        let found = Rc::new(self.load(runner, &key.1));
        self.files.insert(key, found.clone());
        found
    }

    fn load(&self, runner: &'static dyn Runner, file: &Path) -> Found {
        let root = self.root.as_path();
        let refused = |reason: String| Found::Unusable(file.to_path_buf(), reason);
        let text = match std::fs::read_to_string(file) {
            Ok(text) => text,
            Err(error) => return refused(error.to_string()),
        };
        observe::parsed("report", file);
        // [impl:affected/fr-008#1]
        // A report that cannot be read can be about anything.
        if self.wanted.is_some()
            && let Ok(header) = serde_json::from_str::<Header>(&text)
            && !self.is_about(&real(&root.join(&header.root)))
        {
            return Found::Other(header.source_id);
        }
        match runner.read(&text, root) {
            Ok(run) => match run.origin.clone() {
                Some(origin) => Found::Part(Part {
                    file: file.to_path_buf(),
                    size: text.len(),
                    run: Rc::new(run),
                    origin,
                }),
                None => refused("a report does not name its source".to_string()),
            },
            Err(reason) => refused(reason),
        }
    }
}

/// All sources that `input` asks for, without those that have none of the files
/// that are wanted.
pub fn load(
    snapshot: &Snapshot,
    runner: &'static dyn Runner,
    input: &Input,
    directory: &str,
) -> Result<Vec<Source>> {
    let project = &snapshot.project;
    let named = input.results.clone();
    let place = named.unwrap_or_else(|| project.root().join(directory));
    let refused = |reason: String| unusable(runner, &place, &reason);
    let found = snapshot.reports.borrow_mut().at(runner, &place)?;
    let is_limited = snapshot.reports.borrow().wanted.is_some();
    let mut parts: Vec<&Part> = Vec::new();
    // The sources of those that are left out.
    let mut others: BTreeSet<&String> = BTreeSet::new();
    for report in &found {
        match &**report {
            Found::Part(part) => parts.push(part),
            Found::Other(source) => {
                others.insert(source);
            }
            Found::Unusable(file, reason) => return Err(unusable(runner, file, reason)),
        }
    }
    if parts.is_empty() {
        // The tests that miss a result say so themselves.
        if others.is_empty() {
            return Err(refused("there is no report".into()));
        }
        if input.source.is_none() && input.root == project.root() {
            return Ok(Vec::new());
        }
    }
    one_run(parts.iter().map(|part| (part.file.as_path(), &*part.run)))?;

    // [impl:reporters/fr-011#1]
    if let Some(source) = &input.source {
        let all = parts.clone();
        parts.retain(|part| part.origin.source == *source);
        if parts.is_empty() && others.contains(source) {
            return Ok(Vec::new());
        }
        if parts.is_empty() {
            let all = all.iter().map(|part| &part.origin.source);
            let all = names(all.chain(others));
            // Only a report or the settings can say where its tests are.
            let hint = match is_limited && input.root == project.root() {
                true => {
                    "; add its `root` to the entry in specknit.toml if it is about another package"
                }
                false => "",
            };
            let reason =
                format!("there is no report of the source `{source}`, only of {all}{hint}");
            return Err(refused(reason));
        }
    }
    let root = real(&input.root);
    if root != real(project.root()) {
        parts.retain(|part| part.origin.root.starts_with(&root));
        if parts.is_empty() {
            let reason = format!("no report is about the workspace {}", input.root.display());
            return Err(refused(reason));
        }
    }
    by_source(parts)
        .into_values()
        .map(|shards| {
            let whole = join(shards).map_err(refused)?;
            expected(input, &whole).map_err(refused)?;
            Ok(Source {
                runner,
                tests: snapshot.tests(runner, &whole.origin.root)?,
                results: match whole.files.as_slice() {
                    [file] => file.clone(),
                    _ => place.clone(),
                },
                files: whole.files,
                root: whole.origin.root,
                cases: Cases::of(&whole.run),
                run: whole.run,
                projects: input.projects.clone(),
                coverage: input.coverage,
                matrix: input.matrix.clone(),
                require_fingerprint: input.require_fingerprint,
                retries: input.retries,
            })
        })
        .collect()
}

/// The parts of each source. A copy of a report says nothing new.
fn by_source<'a>(parts: impl IntoIterator<Item = &'a Part>) -> BTreeMap<&'a str, Vec<&'a Part>> {
    let mut sources: BTreeMap<&str, Vec<&Part>> = BTreeMap::new();
    for part in parts {
        let shards = sources.entry(&part.origin.source).or_default();
        if !shards.iter().any(|other| part.is_copy_of(other)) {
            shards.push(part);
        }
    }
    sources
}

/// The runs of reports that are read already, joined like those of a project.
/// An error says why they do not belong together.
pub(crate) fn joined(
    reports: Vec<(PathBuf, String, TestRun)>,
) -> std::result::Result<Vec<TestRun>, String> {
    let runs = reports.iter().map(|(file, _, run)| (file.as_path(), run));
    one_run(runs).map_err(|error| error.to_string())?;
    let parts = reports.into_iter().filter_map(|(file, text, run)| {
        let origin = run.origin.clone()?;
        Some(Part {
            file,
            size: text.len(),
            run: Rc::new(run),
            origin,
        })
    });
    let parts: Vec<Part> = parts.collect();
    by_source(&parts)
        .into_values()
        .map(|parts| {
            let whole = join(parts)?;
            Ok(Rc::unwrap_or_clone(whole.run))
        })
        .collect()
}

/// `place` itself, or the reports below it.
pub(crate) fn files(place: &Path) -> Result<Vec<PathBuf>> {
    if !place.is_dir() {
        return Ok(vec![place.to_path_buf()]);
    }
    let mut found = Vec::new();
    let mut open = vec![place.to_path_buf()];
    while let Some(dir) = open.pop() {
        for entry in std::fs::read_dir(&dir).map_err(Error::io("read", &dir))? {
            let entry = entry.map_err(Error::io("read", &dir))?;
            // a file that a reporter has not finished starts with a dot
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let path = entry.path();
            let kind = entry.file_type().map_err(Error::io("read", &path))?;
            if kind.is_dir() {
                open.push(path);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "json")
            {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

fn names<'a>(sources: impl Iterator<Item = &'a String>) -> String {
    let names: BTreeSet<String> = sources.map(|name| format!("`{name}`")).collect();
    names.into_iter().collect::<Vec<_>>().join(", ")
}

/// Refuse sources whose reports are not of one run. Reports that name their
/// source all count together, and the others for each workspace: programs that
/// know nothing of each other cannot share the ID of a run.
pub fn belong_together(sources: &[Source]) -> Result<()> {
    let with_origin = sources.iter().filter(|source| source.run.origin.is_some());
    one_run(with_origin.map(|source| (source.results.as_path(), &*source.run)))?;
    one_run_of_each(sources)
}

// [impl:runners/fr-011#1]
/// Two runs of parts look like a whole one, and each part can be about other
/// code.
fn one_run_of_each(sources: &[Source]) -> Result<()> {
    let mut wholes: BTreeMap<(&str, &Path), &Source> = BTreeMap::new();
    for source in sources.iter().filter(|source| source.run.origin.is_none()) {
        let Some(whole) = source.tests.whole() else {
            continue;
        };
        let first = *wholes
            .entry((source.runner.name(), whole))
            .or_insert(source);
        let is_same_run = first.run.id.is_some() && first.run.id == source.run.id;
        if is_same_run || real(&first.results) == real(&source.results) {
            continue;
        }
        let run = |source: &Source| match &source.run.id {
            Some(id) => format!("from the run `{id}`"),
            None => "from a run without an ID".to_string(),
        };
        return Err(Error::usage(format!(
            "{} is {}, and {} is {}, but both are about the workspace {}; run all of its tests in \
             one run of {}, and name only that report",
            first.results.display(),
            run(first),
            source.results.display(),
            run(source),
            whole.display(),
            source.runner.name()
        )));
    }
    Ok(())
}

/// Refuse reports of different runs, which can be about different code.
fn one_run<'a>(runs: impl Iterator<Item = (&'a Path, &'a TestRun)> + Clone) -> Result<()> {
    let mut others = runs.clone();
    let Some((first, run)) = others.next() else {
        return Ok(());
    };
    match others.find(|(_, other)| other.id != run.id) {
        Some((other, found)) => {
            let id = |run: &TestRun| run.id.clone().unwrap_or_default();
            Err(Error::usage(format!(
                "{} is from the run `{}`, and {} from the run `{}`; remove the reports of the \
                 older run, or give all commands of a run the same SPECKNIT_RUN_ID",
                first.display(),
                id(run),
                other.display(),
                id(found)
            )))
        }
        None if run.id.as_deref() == Some(LOCAL) => Ok(()),
        None => one_commit(runs),
    }
}

/// The ID that the reporters use outside of CI. It joins the last report of
/// each source, whenever that was, so their commits may differ.
const LOCAL: &str = "local";

// [impl:reporters/fr-019#1]
/// Refuse a run that names two commits, as with an ID that was used again. A
/// report without a commit is no contradiction: a job may change files before
/// its tests. The age of each source is checked on its own.
fn one_commit<'a>(runs: impl Iterator<Item = (&'a Path, &'a TestRun)>) -> Result<()> {
    let commit = |run: &TestRun| Some(run.tested.as_ref()?.commit.clone());
    let mut named = runs.filter(|(_, run)| run.tested.is_some());
    let Some((first, run)) = named.next() else {
        return Ok(());
    };
    match named.find(|(_, other)| commit(other) != commit(run)) {
        Some((file, other)) => Err(Error::usage(format!(
            "one run tested different code: {} is {}, and {} is {}; run the tests again at the \
             same commit, or give each run a SPECKNIT_RUN_ID of its own",
            first.display(),
            tested(run),
            file.display(),
            tested(other)
        ))),
        None => Ok(()),
    }
}

/// What a report says about the code it is about.
fn tested(run: &TestRun) -> String {
    match &run.tested {
        Some(Tested {
            commit,
            files: None,
        }) => format!("from the commit {commit}"),
        Some(Tested {
            commit,
            files: Some(files),
        }) => {
            let count = files.len();
            format!("from the commit {commit} with changes to {count} files")
        }
        None => "from an unknown working tree with changes".to_string(),
    }
}

struct Whole {
    files: Vec<PathBuf>,
    run: Rc<TestRun>,
    origin: Origin,
}

// [impl:reporters/fr-010#2]
/// The shards of one source as one run.
fn join(mut shards: Vec<&Part>) -> std::result::Result<Whole, String> {
    shards.sort_by_key(|part| part.origin.shard);
    let source = shards[0].origin.source.clone();
    let total = shards[0].origin.shards;
    for pair in shards.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let both = format!("{} and {}", a.file.display(), b.file.display());
        if a.origin.shards != b.origin.shards {
            return Err(format!(
                "{both} divide the source `{source}` differently ({} and {} shards); keep either \
                 the shards or a report of all",
                a.origin.shards, b.origin.shards
            ));
        }
        if a.origin.shard == b.origin.shard {
            return Err(format!(
                "{both} differ, but are both about shard {} of {total} of the source `{source}`; \
                 each configuration needs a `sourceId` of its own",
                a.origin.shard
            ));
        }
        if a.origin.root != b.origin.root || a.origin.producer != b.origin.producer {
            return Err(format!(
                "{both} have the source `{source}`, but another workspace or runner"
            ));
        }
        if a.run.tested != b.run.tested {
            return Err(format!(
                "the shards of the source `{source}` tested different code: {} is {}, and {} is \
                 {}; run all shards again at the same commit",
                a.file.display(),
                tested(&a.run),
                b.file.display(),
                tested(&b.run)
            ));
        }
    }
    let missing: Vec<String> = (1..=total)
        .filter(|index| shards.iter().all(|part| part.origin.shard != *index))
        .map(|index| index.to_string())
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "the source `{source}` has {total} shards, and there is no report of shard {}",
            missing.join(", ")
        ));
    }

    let files = shards.iter().map(|part| part.file.clone()).collect();
    // The first one also says where all of them are from.
    let origin = shards[0].origin.clone();
    let mut whole = shards[0].run.clone();
    for part in &shards[1..] {
        let (run, part) = (Rc::make_mut(&mut whole), &part.run);
        run.started = run.started.min(part.started);
        run.cases.extend_from_slice(&part.cases);
        run.errors.extend_from_slice(&part.errors);
        run.partial = run.partial.take().or_else(|| part.partial.clone());
        for problem in &part.problems {
            if !run.problems.contains(problem) {
                run.problems.push(problem.clone());
            }
        }
    }
    Ok(Whole {
        files,
        run: whole,
        origin,
    })
}

/// Whether the source has what the settings say.
fn expected(input: &Input, whole: &Whole) -> std::result::Result<(), String> {
    let Whole { run, origin, .. } = whole;
    let source = &origin.source;
    if let Some(shards) = input.shards
        && shards != origin.shards
    {
        return Err(format!(
            "the source `{source}` has {} shards, but `shards` is {shards}",
            origin.shards
        ));
    }
    let missing = input.projects.iter();
    let missing: Vec<_> = missing
        .filter(|name| {
            run.cases
                .iter()
                .all(|case| case.context.as_ref() != Some(*name))
        })
        .map(|name| format!("`{name}`"))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(format!(
        "the source `{source}` has no test in the expected projects {}",
        missing.join(", ")
    ))
}
