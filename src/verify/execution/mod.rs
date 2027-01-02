//! Whether each test executed the code that is linked to its requirement.
//!
//! The coverage of a whole suite cannot tell: one test may run the code that
//! another one is said to check. So the evidence is kept for each attempt of a
//! test. Collecting it is not up to specknit, see `scripts/evidence/`.
//!
//! `function` finds the code behind a tag, `evidence` reads what an attempt
//! executed, `files` says which files that is needed for, and `report` holds the result. The verdict of [`super::verify`]
//! only depends on it if there is a minimum.

mod evidence;
mod files;
mod function;
mod percent;
mod report;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::report::{Attempt, TagReport, TestReport};
use crate::error::Result;
use crate::project::Project;
use crate::runners::real;
use crate::snapshot::Snapshot;
use crate::trace::{Link, Requirement, Requirements};
use evidence::{Coverage, Evidence, Known};
use function::Function;

pub use files::coverage_files;
pub use percent::Percent;
pub use report::{Execution, Hit, Pair, Target};

/// What the user asks for.
#[derive(Debug, Clone)]
pub struct Settings {
    /// The directory with the evidence.
    pub path: PathBuf,
    /// Fail with a smaller share of hits.
    pub minimum: Option<Percent>,
}

/// Compare the tests behind `tags`, whose files are relative to `cwd`, with
/// the evidence. An error means that it cannot be used.
pub fn measure(
    snapshot: &Snapshot,
    cwd: &Path,
    tags: &[TagReport],
    settings: Settings,
) -> Result<Execution> {
    let project = &snapshot.project;
    let found = pairs(project, cwd, tags, snapshot.requirements()?);

    let mut code = HashMap::new();
    for (requirement, _) in &found {
        for link in targets(requirement) {
            code.entry(key(link))
                .or_insert_with(|| Code::find(snapshot, link));
        }
    }
    let files = code.values().map(|code| code.file.clone()).collect();
    let mut evidence = Evidence::open(&settings.path, files)?;
    let mut read: HashMap<&Attempt, Known<Coverage>> = HashMap::new();

    // A test can back several requirements. Keep its export only until the
    // last pair that needs it, without changing pair or diagnostic order.
    let mut last = HashMap::new();
    let mut unread = Vec::new();
    for (index, (_, linked)) in found.iter().enumerate() {
        if let Ok(attempt) = linked.attempt()
            && last.insert(attempt, index).is_none()
        {
            unread.push(attempt);
        }
    }
    // Few at a time, as an export can take megabytes.
    let mut unread = unread.chunks(evidence::threads() * 4);

    let mut pairs = Vec::new();
    for (index, (requirement, linked)) in found.iter().enumerate() {
        let attempt = linked.attempt();
        if let Ok(attempt) = attempt
            && !read.contains_key(attempt)
            // Both have the order of the pairs, so the attempt is the first of the next ones.
            && let Some(attempts) = unread.next()
        {
            read.extend(attempts.iter().copied().zip(evidence.of(attempts)?));
        }
        let finished = attempt.as_ref().ok().copied().filter(|a| last[a] == index);
        let coverage = attempt.and_then(|attempt| read[attempt].as_ref().map_err(String::clone));
        let targets = targets(requirement).map(|link| {
            let code = &code[&key(link)];
            let (result, reason) = code.result(coverage.as_ref().ok().copied());
            Target {
                id: link.id.clone(),
                file: shown(project, cwd, &link.file),
                line: link.line,
                function: code.function.as_ref().ok().map(|f| f.name.clone()),
                result,
                reason,
            }
        });
        let targets: Vec<_> = targets.collect();
        let mut reason = coverage.err();
        if targets.is_empty() {
            reason.get_or_insert_with(|| "no code is linked to the requirement".into());
        }
        if let Some(attempt) = finished {
            read.remove(attempt);
        }
        let test = linked.reports.first();
        pairs.push(Pair {
            requirement: requirement.id.clone(),
            tag: linked.tag.tag.id.clone(),
            suite: test.map(|test| test.suite.clone()),
            name: test.map(|test| test.name.clone()),
            status: test.map(|test| test.status),
            result: combined(&targets),
            reason,
            targets,
        });
    }
    Ok(Execution::new(settings.path, settings.minimum, pairs))
}

/// A test as a tag links it.
struct Linked<'a> {
    tag: &'a TagReport,
    /// Its executions. Empty if no test belongs to the tag.
    reports: Vec<&'a TestReport>,
}

impl<'a> Linked<'a> {
    /// The attempt that verifies the requirement.
    fn attempt(&self) -> std::result::Result<&'a Attempt, String> {
        match self.reports.as_slice() {
            [] => Err(self.tag.reason.clone().unwrap_or_default()),
            [test] if !test.passed() => Err("only a passing attempt counts".into()),
            [test] => test
                .attempt
                .as_ref()
                .ok_or_else(|| "the test results do not tell attempts apart".into()),
            _ => Err("the test results have more than one execution of the test".into()),
        }
    }
}

// [impl:execution/fr-004-pairs#1]
/// Each requirement with each Rust test that is linked to it, once. A tag
/// without a test counts too, so that it does not improve the share.
fn pairs<'a>(
    project: &Project,
    cwd: &Path,
    tags: &'a [TagReport],
    requirements: &'a Requirements,
) -> Vec<(&'a Requirement, Linked<'a>)> {
    let is_rust = |tag: &TagReport| Path::new(&tag.tag.file).extension() == Some("rs".as_ref());
    let mut pairs: Vec<(&Requirement, Linked)> = Vec::new();
    let mut known = HashMap::new();
    for (index, tag) in tags.iter().enumerate().filter(|(_, tag)| is_rust(tag)) {
        let file = real(&cwd.join(&tag.tag.file));
        for requirement in requirements_of(project, requirements, tag, &file) {
            if tag.tests.is_empty() {
                let reports = Vec::new();
                pairs.push((requirement, Linked { tag, reports }));
            }
            for test in &tag.tests {
                let key = (&requirement.id, &test.suite, &test.name);
                let (first, pair) = *known.entry(key).or_insert_with(|| {
                    let reports = Vec::new();
                    pairs.push((requirement, Linked { tag, reports }));
                    (index, pairs.len() - 1)
                });
                // another tag has the same executions again
                if first == index {
                    pairs[pair].1.reports.push(test);
                }
            }
        }
    }
    let order: HashMap<_, _> = requirements
        .items
        .iter()
        .map(|item| &item.id)
        .zip(0..)
        .collect();
    let order: &HashMap<&String, usize> = &order;
    pairs.sort_by_key(|(requirement, _)| order[&requirement.id]);
    pairs
}

/// The requirements that need the test in their current revision. Items of
/// another kind, such as a design, only count if they serve none.
fn requirements_of<'a>(
    project: &Project,
    requirements: &'a Requirements,
    tag: &TagReport,
    file: &Path,
) -> Vec<&'a Requirement> {
    let is_linked = |link: &Link| {
        !link.outdated
            && link.id == tag.tag.id
            && link.line == tag.tag.line
            && real(&project.root().join(&link.file)) == file
    };
    let items = requirements.items.iter();
    let mut items: Vec<_> = items
        .filter(|item| item.links.iter().any(is_linked))
        .collect();
    let is_requirement = |item: &&Requirement| item.id.starts_with("req:");
    if items.iter().any(is_requirement) {
        items.retain(is_requirement);
    }
    items
}

fn targets(requirement: &Requirement) -> impl Iterator<Item = &Link> {
    let links = requirement.links.iter();
    links.filter(|link| link.id.starts_with("impl:"))
}

/// Tells targets apart. The same tag can be outdated for one requirement and
/// not for another.
fn key(link: &Link) -> (&str, usize, bool) {
    (&link.file, link.line, link.outdated)
}

/// What is behind the tag of a target.
struct Code {
    /// From [`real`].
    file: PathBuf,
    /// Or the reason why it cannot be measured.
    function: std::result::Result<Function, String>,
}

impl Code {
    fn find(snapshot: &Snapshot, link: &Link) -> Self {
        let file = snapshot.project.root().join(&link.file);
        let function = if link.outdated {
            Err("the tag is for another revision of the requirement".into())
        } else if file.extension() != Some("rs".as_ref()) {
            Err("only functions in Rust can be measured".into())
        } else {
            let source = snapshot.sources.file(&file);
            function::at(&source, link.line)
        };
        Self {
            file: real(&file),
            function,
        }
    }

    // [impl:execution/fr-004#1]
    /// Whether the function was executed, and why that is unknown.
    fn result(&self, coverage: Option<&Coverage>) -> (Hit, Option<String>) {
        let function = match &self.function {
            Ok(function) => function,
            Err(reason) => return (Hit::Unknown, Some(reason.clone())),
        };
        let Some(coverage) = coverage else {
            return (Hit::Unknown, None);
        };
        let regions = coverage.regions(&self.file).iter();
        let regions = regions.filter(|(position, _)| function.contains(*position));
        let executed = regions.map(|(_, count)| *count).max();
        match executed {
            Some(1..) => (Hit::Hit, None),
            Some(0) if function.is_const => (
                Hit::Unknown,
                Some("a const fn can run at compile time, which is not recorded".into()),
            ),
            Some(0) => (Hit::Miss, None),
            None => (
                Hit::Unknown,
                Some("the function is not in the programs that were measured".into()),
            ),
        }
    }
}

fn combined(targets: &[Target]) -> Hit {
    let is = |hit: Hit| move |target: &Target| target.result == hit;
    if targets.iter().any(is(Hit::Hit)) {
        Hit::Hit
    } else if !targets.is_empty() && targets.iter().all(is(Hit::Miss)) {
        Hit::Miss
    } else {
        Hit::Unknown
    }
}

/// A path from the root of the project, as seen from `cwd`.
fn shown(project: &Project, cwd: &Path, file: &str) -> String {
    let path = project.root().join(file);
    crate::trace::shown(cwd, &path)
}
