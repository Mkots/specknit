//! Reports that say themselves where they belong: which of them make a whole.
//!
//! A directory can hold the reports of several sources, each in several shards.
//! They count together only if they are from one run and none is missing.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::source::{Input, Source, read, unusable};
use crate::error::{Error, Result};
use crate::project::Project;
use crate::runners::{Origin, Runner, TestRun, real};

/// A report and its file.
struct Part {
    file: PathBuf,
    text: String,
    run: TestRun,
    origin: Origin,
}

/// All sources that `input` asks for.
pub fn load(
    project: &Project,
    runner: &'static dyn Runner,
    input: &Input,
    directory: &str,
) -> Result<Vec<Source>> {
    let named = input.results.clone();
    let place = named.unwrap_or_else(|| project.root().join(directory));
    let refused = |reason: String| unusable(runner, &place, &reason);
    let mut parts = Vec::new();
    for file in files(&place)? {
        let (text, run) = read(runner, &file, project.root())?;
        let origin = run.origin.clone();
        let origin = origin.ok_or_else(|| refused("a report does not name its source".into()))?;
        parts.push(Part {
            file,
            text,
            run,
            origin,
        });
    }
    if parts.is_empty() {
        return Err(refused("there is no report".into()));
    }
    one_run(parts.iter().map(|part| (part.file.as_path(), &part.run)))?;

    // [impl:reporters/fr-011#1]
    let all = names(&parts);
    if let Some(source) = &input.source {
        parts.retain(|part| part.origin.source == *source);
        if parts.is_empty() {
            let reason = format!("there is no report of the source `{source}`, only of {all}");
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
    let mut sources: BTreeMap<String, Vec<Part>> = BTreeMap::new();
    for part in parts {
        let shards = sources.entry(part.origin.source.clone()).or_default();
        // a copy of a report says nothing new
        if shards.iter().all(|other| other.text != part.text) {
            shards.push(part);
        }
    }
    sources
        .into_values()
        .map(|shards| {
            let whole = join(shards).map_err(refused)?;
            expected(input, &whole).map_err(refused)?;
            Ok(Source {
                runner,
                tests: runner.sources(project.root(), &whole.origin.root)?,
                results: match whole.files.as_slice() {
                    [file] => file.clone(),
                    _ => place.clone(),
                },
                files: whole.files,
                root: whole.origin.root.clone(),
                run: TestRun {
                    origin: Some(whole.origin),
                    ..whole.run
                },
            })
        })
        .collect()
}

/// `place` itself, or the reports below it.
fn files(place: &Path) -> Result<Vec<PathBuf>> {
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

fn names(parts: &[Part]) -> String {
    let mut names: Vec<_> = parts
        .iter()
        .map(|part| format!("`{}`", part.origin.source))
        .collect();
    names.sort();
    names.dedup();
    names.join(", ")
}

/// Refuse reports of different runs, which can be about different code.
pub fn one_run<'a>(mut runs: impl Iterator<Item = (&'a Path, &'a TestRun)>) -> Result<()> {
    let Some((first, run)) = runs.next() else {
        return Ok(());
    };
    match runs.find(|(_, other)| other.id != run.id) {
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
        None => Ok(()),
    }
}

struct Whole {
    files: Vec<PathBuf>,
    run: TestRun,
    origin: Origin,
}

// [impl:reporters/fr-010#1]
/// The shards of one source as one run.
fn join(mut shards: Vec<Part>) -> std::result::Result<Whole, String> {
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

    let mut files = Vec::new();
    let mut whole: Option<(TestRun, Origin)> = None;
    for part in shards {
        files.push(part.file);
        let Some((run, origin)) = &mut whole else {
            whole = Some((part.run, part.origin));
            continue;
        };
        run.started = run.started.min(part.run.started);
        run.cases.extend(part.run.cases);
        run.errors.extend(part.run.errors);
        run.partial = run.partial.take().or(part.run.partial);
        for problem in part.run.problems {
            if !run.problems.contains(&problem) {
                run.problems.push(problem);
            }
        }
        if origin.commit != part.origin.commit {
            origin.commit = None;
        }
    }
    let (run, origin) = whole.expect("a source has a report");
    Ok(Whole { files, run, origin })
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
