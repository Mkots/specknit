//! Reading the evidence that `scripts/evidence/` leaves.
//!
//! Each attempt has a directory `RUN/ANY-NAME/` with two files: `attempt` has
//! lines such as `NEXTEST_ATTEMPT=1`, which say whose evidence it is, and
//! `coverage.json` is an export of `llvm-cov`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::function::Position;
use crate::error::{Error, Result};
use crate::files::read_text_optional;
use crate::runners::real;
use crate::verify::Attempt;

pub struct Evidence {
    path: PathBuf,
    /// The files whose coverage is of interest, from [`real`].
    files: HashSet<PathBuf>,
    runs: HashMap<String, Run>,
}

/// Something about an attempt, or the reason why it is unknown.
pub type Known<T> = std::result::Result<T, String>;

/// How many exports are read at the same time.
pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

/// The directories of the attempts.
type Run = HashMap<Attempt, Vec<PathBuf>>;

/// How often the regions of each file were executed, by where they start.
#[derive(Debug, Default)]
pub struct Coverage {
    regions: HashMap<PathBuf, Vec<(Position, u64)>>,
}

impl Coverage {
    pub fn regions(&self, file: &Path) -> &[(Position, u64)] {
        self.regions.get(file).map_or(&[], Vec::as_slice)
    }
}

// [impl:execution/fr-007#1]
fn unusable(path: &Path, reason: impl std::fmt::Display) -> Error {
    Error::usage(format!(
        "unusable execution evidence in {}: {reason}",
        path.display()
    ))
}

impl Evidence {
    pub fn open(path: &Path, files: HashSet<PathBuf>) -> Result<Self> {
        directories(path)?;
        Ok(Self {
            path: path.to_path_buf(),
            files,
            runs: HashMap::new(),
        })
    }

    /// What each of `attempts` executed, or the reason why that is unknown.
    /// The exports of a large suite take gigabytes, so all cores read them. An
    /// error is that of the first attempt that has one.
    pub fn of(&mut self, attempts: &[&Attempt]) -> Result<Vec<Known<Coverage>>> {
        let size = attempts.len().div_ceil(threads()).max(1);
        let parts = attempts.chunks(size);
        let parts = parts.map(|part| part.iter().map(|attempt| self.find(attempt)).collect());
        let parts: Vec<Vec<Result<Known<PathBuf>>>> = parts.collect();
        let evidence = &*self;
        let read = |dir: Result<Known<PathBuf>>| match dir? {
            Ok(dir) => evidence.coverage(&dir),
            Err(reason) => Ok(Err(reason)),
        };
        std::thread::scope(|scope| {
            let parts = parts.into_iter();
            let parts = parts
                .map(|dirs| scope.spawn(move || dirs.into_iter().map(read).collect::<Vec<_>>()));
            // All of them have to start before the first one is waited for.
            let parts: Vec<_> = parts.collect();
            let mut found = Vec::with_capacity(attempts.len());
            for part in parts {
                match part.join() {
                    Ok(part) => found.extend(part),
                    Err(panic) => std::panic::resume_unwind(panic),
                }
            }
            found.into_iter().collect()
        })
    }

    // [impl:execution/fr-003#1]
    /// The directory of this attempt, or the reason why there is none.
    fn find(&mut self, attempt: &Attempt) -> Result<Known<PathBuf>> {
        let Some(id) = &attempt.run else {
            return Ok(Err("the test results do not name their run".into()));
        };
        if !self.runs.contains_key(id) {
            let run = read_run(&self.path, id)?;
            self.runs.insert(id.clone(), run);
        }
        let run = &self.runs[id];
        if run.is_empty() {
            return Ok(Err(if directories(&self.path)?.is_empty() {
                "there is no evidence".into()
            } else {
                format!("the evidence is of another run than the test results, {id}")
            }));
        }
        Ok(match run.get(attempt).map(Vec::as_slice) {
            Some([dir]) => Ok(dir.clone()),
            Some(_) => Err("there is more than one evidence for the attempt".into()),
            None => {
                let number = attempt.number;
                Err(format!(
                    "there is no evidence for the passing attempt, number {number}"
                ))
            }
        })
    }

    fn coverage(&self, dir: &Path) -> Result<Known<Coverage>> {
        let file = dir.join("coverage.json");
        let Some(text) = read_text_optional(&file)? else {
            return Ok(Err("no coverage was recorded for the attempt".into()));
        };
        self.read(&text)
            .map(Ok)
            .map_err(|reason| unusable(&file, reason))
    }

    fn read(&self, text: &str) -> std::result::Result<Coverage, String> {
        let export: Export = serde_json::from_str(text).map_err(|error| error.to_string())?;
        if export.kind != "llvm.coverage.json.export" {
            return Err(format!(
                "expected an export of llvm-cov, found {}",
                export.kind
            ));
        }
        let mut coverage = Coverage::default();
        for file in export.data.into_iter().flat_map(|data| data.files) {
            let path = real(&file.filename);
            if !self.files.contains(&path) {
                continue;
            }
            let regions = file.segments.into_iter();
            let regions = regions.filter(|s| s.has_count && s.is_entry && !s.is_gap);
            let regions = regions.map(|s| ((s.line, s.column), s.count));
            coverage.regions.entry(path).or_default().extend(regions);
        }
        Ok(coverage)
    }
}

/// The directories in `path`, in a fixed order.
fn directories(path: &Path) -> Result<Vec<PathBuf>> {
    let failed = |error: std::io::Error| unusable(path, error);
    let mut found = Vec::new();
    for entry in std::fs::read_dir(path).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        if entry.file_type().map_err(failed)?.is_dir() {
            found.push(entry.path());
        }
    }
    found.sort();
    Ok(found)
}

/// No attempts if there is no such run.
fn read_run(evidence: &Path, id: &str) -> Result<Run> {
    // the ID comes from a report and is only looked up, never used as a path
    let mut runs = directories(evidence)?.into_iter();
    let Some(dir) = runs.find(|dir| dir.file_name().is_some_and(|name| name == id)) else {
        return Ok(Run::new());
    };
    let mut run = Run::new();
    for dir in directories(&dir)? {
        let file = dir.join("attempt");
        let text = std::fs::read_to_string(&file).map_err(|error| unusable(&file, error))?;
        // a stress run repeats attempts, and the test results do not say which
        if let Some(attempt) = identity(&text).map_err(|reason| unusable(&file, reason))? {
            run.entry(attempt).or_default().push(dir);
        }
    }
    Ok(run)
}

/// Whose evidence it is. `None` in a stress run.
fn identity(text: &str) -> std::result::Result<Option<Attempt>, String> {
    let lines = text.lines().filter_map(|line| line.split_once('='));
    let values: HashMap<_, _> = lines.collect();
    let value = |name: &str| {
        let value = values.get(name).filter(|value| !value.is_empty());
        value
            .map(ToString::to_string)
            .ok_or_else(|| format!("{name} is missing"))
    };
    if value("NEXTEST_STRESS_CURRENT")? != "none" {
        return Ok(None);
    }
    let number = value("NEXTEST_ATTEMPT")?;
    Ok(Some(Attempt {
        run: Some(value("NEXTEST_RUN_ID")?),
        binary: value("NEXTEST_BINARY_ID")?,
        test: value("NEXTEST_TEST_NAME")?,
        number: number
            .parse()
            .map_err(|_| format!("bad attempt `{number}`"))?,
    }))
}

#[derive(Deserialize)]
struct Export {
    #[serde(rename = "type")]
    kind: String,
    data: Vec<ExportData>,
}

#[derive(Deserialize)]
struct ExportData {
    files: Vec<ExportFile>,
}

#[derive(Deserialize)]
struct ExportFile {
    filename: PathBuf,
    segments: Vec<Segment>,
}

/// An array in the JSON, so the order of the fields matters.
#[derive(Deserialize)]
struct Segment {
    line: usize,
    column: usize,
    count: u64,
    has_count: bool,
    is_entry: bool,
    is_gap: bool,
}
