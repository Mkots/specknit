//! Which old tests to run on the new code, and what they need from the base.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

use serde::Serialize;

use super::VERSION;
use crate::bindings::Relation;
use crate::error::Result;
use crate::git;
use crate::impact::{self, JointCode, JointFinding, What};
use crate::inputs::{Files, Kind};
use crate::output::Report;
use crate::review::Compared;
use crate::snapshot::Snapshot;
use crate::sources::javascript::language;
use crate::trace::Link;

/// The package of a runner that is none of ours.
const PLAYWRIGHT: &str = "@playwright/test";

// [impl:replay/fr-001#1]
#[derive(Debug, Serialize)]
pub struct Plan {
    pub version: u32,
    pub state: State,
    /// The revision as somebody named it.
    pub revision: String,
    /// The commit of the old tests and the old code.
    pub base: String,
    /// The commit of the new ones.
    pub head: String,
    pub pairs: Vec<Pair>,
    /// The files with the tests of the pairs, the same on both sides.
    pub tests: Vec<String>,
    /// What to bring back from the base for the old tests on the new code.
    pub restore: Vec<Restored>,
    /// Pairs for which no run can say anything.
    pub left_out: Vec<LeftOut>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Run the three combinations.
    Ready,
    /// There is no pair to run.
    Nothing,
}

/// A requirement and a test that changed together with the code.
#[derive(Debug, Clone, Serialize)]
pub struct Pair {
    pub requirement: String,
    pub test: String,
    /// What `specknit impact` says about it.
    pub code: JointCode,
    pub file: String,
    /// The part of the plan's `restore` that this test relies on.
    pub restore: Vec<String>,
    /// Why there can be more that the old test needs.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// Whether the requirement says something else now, in a new revision.
    #[serde(skip)]
    pub is_revised: bool,
    /// The lines of the tag, in the base and now.
    #[serde(skip)]
    pub lines: [usize; 2],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Restored {
    pub file: String,
    /// What Git calls its content in the base.
    pub id: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LeftOut {
    /// `None` if it is about a document.
    pub requirement: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test: Option<String>,
    pub reason: String,
}

/// What both sides of the comparison have.
struct Planner<'a> {
    compared: &'a Compared,
    before: &'a Files,
    now: &'a Files,
    snapshot: &'a Snapshot<'a>,
    /// The content in the base of each file that is another one now.
    old: BTreeMap<String, String>,
}

impl Plan {
    pub fn new(snapshot: &Snapshot, compared: &Compared) -> Result<Self> {
        let comparison = &compared.review.comparison;
        let head = git::head(&snapshot.project)?;
        let sides = git::sides(&snapshot.project, &comparison.merge_base, &head)?;
        let old = sides.into_iter().filter_map(|(file, [old, _])| {
            // the mode and the ID
            let id = old?.split(' ').nth(1)?.to_string();
            Some((file, id))
        });
        let planner = Planner {
            compared,
            before: compared.before.files()?,
            now: snapshot.files()?,
            snapshot,
            old: old.collect(),
        };
        let mut pairs: Vec<(Pair, BTreeSet<String>)> = Vec::new();
        let mut left_out = Vec::new();
        for found in &impact::joint(snapshot, compared)?.findings {
            match planner.pair(found)? {
                Some(Ok(pair)) => pairs.push(pair),
                Some(Err(reason)) => left_out.push(LeftOut {
                    requirement: found.requirement.clone(),
                    test: found.test.clone(),
                    reason,
                }),
                None => {}
            }
        }
        // All old tests share one checkout, so the files of one can be code for
        // another.
        let all: BTreeSet<String> = pairs
            .iter()
            .flat_map(|(pair, _)| pair.restore.iter().cloned())
            .collect();
        pairs.retain(|(pair, code)| {
            let Some(file) = code.intersection(&all).next() else {
                return true;
            };
            left_out.push(LeftOut {
                requirement: Some(pair.requirement.clone()),
                test: Some(pair.test.clone()),
                reason: format!("another old test needs {file}, which is a part of this code"),
            });
            false
        });
        let pairs: Vec<Pair> = pairs.into_iter().map(|(pair, _)| pair).collect();
        let tests: BTreeSet<&String> = pairs.iter().map(|pair| &pair.file).collect();
        let restore: BTreeSet<&String> = pairs.iter().flat_map(|pair| &pair.restore).collect();
        let restore = restore.into_iter().map(|file| Restored {
            file: file.clone(),
            id: planner.old[file].clone(),
        });
        Ok(Self {
            version: VERSION,
            state: match pairs.is_empty() {
                true => State::Nothing,
                false => State::Ready,
            },
            revision: comparison.base.clone(),
            base: comparison.merge_base.clone(),
            head,
            tests: tests.into_iter().cloned().collect(),
            restore: restore.collect(),
            pairs,
            left_out,
        })
    }
}

/// A pair with all files of its code, or why it cannot be run.
type Planned = std::result::Result<(Pair, BTreeSet<String>), String>;

impl Planner<'_> {
    // [impl:replay/fr-002#1]
    /// `None` if the finding is not about a test that changed.
    fn pair(&self, found: &JointFinding) -> Result<Option<Planned>> {
        let is_gone = |found: &JointFinding| {
            let mut parts = found.test_changes.iter();
            parts.any(|part| part.what == What::RemovedTag)
        };
        Ok(match found.code {
            JointCode::ScenarioRemoved => None,
            JointCode::TagRemoved => is_gone(found).then(|| {
                Err("the test lost its tag, so there is no new one to compare with".to_string())
            }),
            JointCode::Unknown => Some(Err(match found.notes.is_empty() {
                true => found.reason.clone(),
                false => format!("{}: {}", found.reason, found.notes.join("; ")),
            })),
            JointCode::Changed | JointCode::TextChanged | JointCode::NewRevision => {
                let about = (&found.requirement, &found.tags);
                let (Some(requirement), Some([before, now])) = about else {
                    return Ok(None);
                };
                Some(self.runnable(found, requirement, before, now)?)
            }
        })
    }

    fn runnable(
        &self,
        found: &JointFinding,
        requirement: &str,
        before: &Link,
        now: &Link,
    ) -> Result<Planned> {
        let file = &now.file;
        if before.file != *file {
            let reason = format!("the test moved from {} to {file}", before.file);
            return Ok(Err(reason));
        }
        if language(Path::new(file)).is_none() {
            return Ok(Err(format!("{file} has no tests of Vitest")));
        }
        let first = match self.before.test_at(file, before.line) {
            Ok((_, first)) => first,
            Err(reason) => return Ok(Err(format!("the old test is uncertain: {reason}"))),
        };
        let inputs = self.before.of_test_with_imports(file, first);
        let mut packages = inputs.list.iter().filter(|input| input.file.is_none());
        if packages.any(|input| input.name.as_deref() == Some(PLAYWRIGHT)) {
            return Ok(Err(format!("{file} has no tests of Vitest")));
        }

        let (own, code) = self.code_of(requirement)?;
        // What changed in the test is there as well, because the base has no
        // pictures here.
        let helpers = inputs.list.iter().filter(|input| input.kind != Kind::Code);
        let helpers = helpers.filter_map(|input| input.file.as_ref());
        let parts = found.test_changes.iter().map(|part| &part.file);
        let restore: BTreeSet<&String> = helpers
            .chain(parts)
            .chain([file])
            .filter(|file| self.old.contains_key(*file))
            .collect();
        for file in &restore {
            let is_code = self.now.is_code(file) || self.before.is_code(file);
            if is_code || own.contains(*file) {
                let reason = format!("{file} belongs to the code and to the test");
                return Ok(Err(reason));
            }
            if code.contains(*file) {
                let reason = format!("the code uses {file} as well as the test");
                return Ok(Err(reason));
            }
        }
        if restore.is_empty() {
            let reason = "the old test has no file that is another one now";
            return Ok(Err(reason.to_string()));
        }
        // With a name that is gone, a failure would say nothing about behaviour.
        for import in &inputs.imports {
            let Some(name) = &import.original else {
                continue;
            };
            let is_old = import.file == *file || restore.contains(&import.file);
            if !is_old || import.written.is_empty() || restore.contains(&import.from) {
                continue;
            }
            let has = |side: &Files| side.offers(&import.file, &import.written, name);
            if has(self.before) == Some(true) && has(self.now) == Some(false) {
                return Ok(Err(format!(
                    "the old test does not fit the new code: {}:{} imports `{name}` from \"{}\", \
                     which does not have it any more",
                    import.file, import.line, import.written
                )));
            }
        }
        let pair = Pair {
            requirement: requirement.to_string(),
            test: now.id.clone(),
            code: found.code,
            file: file.clone(),
            restore: restore.into_iter().cloned().collect(),
            notes: inputs.doubts.iter().map(|doubt| doubt.text()).collect(),
            is_revised: found.code == JointCode::NewRevision && !found.needs_review,
            lines: [before.line, now.line],
        };
        Ok(Ok((pair, code)))
    }

    /// The files that are linked to a requirement as its code, and these with
    /// everything that they lead to.
    fn code_of(&self, requirement: &str) -> Result<(BTreeSet<String>, BTreeSet<String>)> {
        let requirements = self.snapshot.requirements()?;
        let mut own = BTreeSet::new();
        if let Some(item) = requirements.find(requirement) {
            let links = item.links.iter().filter(|link| !link.is_test());
            own.extend(links.map(|link| link.file.clone()));
            let bound = self.compared.review.bound.get(&item.key);
            let bound = bound.into_iter().flatten();
            let bound = bound.filter(|bound| bound.relation == Relation::Ownership);
            own.extend(bound.map(|bound| bound.file.clone()));
        }
        let mut all = own.clone();
        let mut open: VecDeque<String> = own.iter().cloned().collect();
        while let Some(file) = open.pop_front() {
            if !self.now.exists(&file) {
                continue;
            }
            for next in self.now.neighbours(&file, false).0 {
                if all.insert(next.clone()) {
                    open.push_back(next);
                }
            }
        }
        Ok((own, all))
    }
}

/// The first characters, as Git shows them.
pub fn short(commit: &str) -> &str {
    commit.get(..12).unwrap_or(commit)
}

impl LeftOut {
    pub fn text(&self) -> String {
        let about = self.requirement.iter().chain(&self.test);
        let about: Vec<&str> = about.map(String::as_str).collect();
        match about.is_empty() {
            true => self.reason.clone(),
            false => format!("{}: {}", about.join("  "), self.reason),
        }
    }
}

impl Report for Plan {
    fn text(&self) -> String {
        let (base, head) = (short(&self.base), short(&self.head));
        let mut lines = Vec::new();
        if self.state == State::Ready {
            lines.push(format!(
                "Run these tests three times, each in a checkout of its own: the old ones on the old \
                 code ({base}), the new ones on the new code ({head}), and the old ones on the new code"
            ));
            lines.extend(self.tests.iter().map(|file| format!("  {file}")));
            lines.push(String::new());
            lines.push(format!(
                "For the old tests on the new code, take {head} and bring these files back from {base}"
            ));
            let files = self.restore.iter();
            lines.extend(files.map(|restored| format!("  {}", restored.file)));
            lines.push(String::new());
            lines.push("Then `specknit replay evaluate` can say something about".to_string());
            let pairs = self.pairs.iter();
            lines.extend(pairs.map(|pair| format!("  {}  {}", pair.requirement, pair.test)));
        } else {
            lines.push(format!(
                "No test to run again: nothing changed together with its code since {}",
                self.revision
            ));
            if !self.left_out.is_empty() {
                lines[0] = "No old test can be run on the new code".to_string();
            }
        }
        if !self.left_out.is_empty() {
            lines.push(String::new());
            lines.push("Inconclusive without a run".to_string());
            let left_out = self.left_out.iter();
            lines.extend(left_out.map(|left_out| format!("  {}", left_out.text())));
        }
        lines.join("\n")
    }
}
