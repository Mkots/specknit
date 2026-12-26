//! `specknit edges`: where the edge cases of a feature stand.
//!
//! Finding cases takes judgement and is left to the skill. This joins what was
//! decided in `edges.md` with the scenarios and the trace, by the name of the
//! case and its requirement. Whether the tests pass is shown and not judged.

mod report;
pub(crate) mod table;

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use crate::context::tasks::{self, Task};
use crate::documents::target;
use crate::error::{Error, Result};
use crate::feature::{self, FeatureReport};
use crate::files;
use crate::scaffold::manifest;
use crate::scenarios::{self, Evidence, NamedRequirement, Scenario, Settings};
use crate::snapshot::Snapshot;
use crate::trace::{Requirement, Requirements};

pub use report::{Case, CaseTask, CheckedRequirement, EdgesReport, State};
use table::Entry;

/// What to show.
#[derive(Debug)]
pub enum Selection {
    /// By default the active feature.
    Feature(Option<String>),
    /// An ID, with or without its kind and revision.
    Requirement(String),
}

/// Read the edge cases of a feature or of one requirement.
pub fn edges(
    snapshot: &Snapshot,
    selection: &Selection,
    settings: Settings,
) -> Result<EdgesReport> {
    let (project, requirements) = (&snapshot.project, snapshot.requirements()?);
    // [impl:edges/fr-007#1]
    let (status, only) = match selection {
        Selection::Feature(feature) => (feature::status(project, feature.as_deref())?, None),
        Selection::Requirement(name) => {
            let item = &requirements.items[requirements.named(name)?[0]];
            let path = item.key.strip_prefix("req:");
            let group = path.and_then(|path| path.rsplit_once('/'));
            let (group, _) = group.ok_or_else(|| {
                Error::usage(format!("{} is no requirement of a feature", item.id))
            })?;
            let status = feature::status(project, Some(group))?;
            (status, Some(item.key.as_str()))
        }
    };
    let scenarios = scenarios::of_feature(snapshot, &status, settings)?;
    let scenarios = scenarios.map_or_else(Vec::new, |report| report.scenarios);
    of_feature(snapshot, status, only, scenarios)
}

/// The edge cases of a feature, or of the requirement with the key `only`,
/// with what is loaded already and its
/// scenarios.
pub(crate) fn of_feature(
    snapshot: &Snapshot,
    status: FeatureReport,
    only: Option<&str>,
    scenarios: Vec<Scenario>,
) -> Result<EdgesReport> {
    let (project, requirements) = (&snapshot.project, snapshot.requirements()?);
    let path = |name: &str| format!("{}/{name}", status.feature_directory);
    let read = |file: &str| files::read_text_optional(&project.root().join(file));

    let file = path("edges.md");
    let text = read(&file)?;
    let exists = text.is_some();
    let entries = text.map_or(Ok(Vec::new()), |text| table::parse(&text));
    let entries = entries.map_err(|reason| Error::usage(format!("{file}: {reason}")))?;
    let tasks = read(&status.tasks_file)?.unwrap_or_default();
    let tasks = tasks::parse(&tasks, &status.group, project.root());
    let tasks = tasks.iter().map(|task| (normalized(&task.text), task));
    let context = Context {
        requirements,
        group: &status.group,
        dir: &project.root().join(&status.feature_directory),
        root: project.root(),
        quoting: tasks.filter(|(text, _)| text.contains('"')).collect(),
    };
    let mut cases = context.cases(entries, scenarios);
    let mut positions: HashMap<&str, usize> = HashMap::new();
    for (position, item) in requirements.items.iter().enumerate() {
        positions.entry(&item.id).or_insert(position);
    }
    let position = |case: &Case| {
        let id = case.requirement.as_ref().map(|requirement| &requirement.id);
        let position = id.and_then(|id| positions.get(id.as_str()));
        position.copied().unwrap_or(usize::MAX)
    };
    cases.sort_by_key(position);
    let is_only = |id: &str| only.is_none_or(|only| key(id) == only);
    if only.is_some() {
        cases.retain(|case| case.requirement.as_ref().is_some_and(|r| is_only(&r.id)));
    }
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for requirement in cases.iter().filter_map(|case| case.requirement.as_ref()) {
        *counts.entry(&requirement.id).or_default() += 1;
    }
    let prefix = format!("req:{}/", status.group);
    let own = requirements.items.iter();
    let own = own.filter(|item| item.key.starts_with(&prefix) && is_only(&item.id));
    let own = own.map(|item| CheckedRequirement {
        requirement: NamedRequirement::of(item),
        fingerprint: fingerprint(item),
        cases: counts.get(item.id.as_str()).copied().unwrap_or_default(),
    });
    let own = own.collect();
    let file = exists.then_some(file);
    Ok(EdgesReport::new(status, file, own, cases))
}

fn key(id: &str) -> &str {
    id.split_once('#').map_or(id, |(key, _)| key)
}

// [impl:edges/fr-006#1]
/// Changes when the revision, the title or the text of a requirement does, but
/// not with its line breaks. The needs do not count: an accepted case adds one.
pub(crate) fn fingerprint(item: &Requirement) -> String {
    let revision = item.id.split_once('#').map_or("", |(_, revision)| revision);
    let text = [item.title.as_deref().unwrap_or_default(), &item.statement];
    let words = text.map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "));
    let hash = manifest::hash(words.join("\n").as_bytes());
    format!("{revision}-{}", &hash[..8])
}

/// What two spellings of a name have in common.
fn normalized(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let name = words.join(" ").to_lowercase();
    name.trim_matches(['`', '*', ' ']).to_string()
}

struct Context<'a> {
    requirements: &'a Requirements,
    group: &'a str,
    /// Of the feature.
    dir: &'a Path,
    root: &'a Path,
    /// The tasks with a quotation, and their normalized texts.
    quoting: Vec<(String, &'a Task)>,
}

/// Where each case is in a list, by its name and the ID of its requirement.
#[derive(Default)]
struct Places(HashMap<(String, Option<String>), usize>);

impl Places {
    /// The place of the case, or `next` if it is new.
    fn of(&mut self, name: &str, id: Option<&str>, next: usize) -> usize {
        let case = (normalized(name), id.map(str::to_string));
        *self.0.entry(case).or_insert(next)
    }
}

impl Context<'_> {
    // [impl:edges/fr-004#1]
    fn cases(&self, entries: Vec<Entry>, scenarios: Vec<Scenario>) -> Vec<Case> {
        let mut cases: Vec<Case> = Vec::new();
        let mut places = Places::default();
        for entry in entries {
            let requirement = self.requirement(&entry.requirement);
            let id = requirement.map(|item| item.id.as_str());
            let place = places.of(&entry.name, id, cases.len());
            if let Some(first) = cases.get_mut(place) {
                let line = entry.line;
                first.note(format!("line {line} of edges.md is about the same case"));
                continue;
            }
            cases.push(self.decided(entry, requirement));
        }
        for scenario in scenarios {
            let id = scenario.requirement.as_ref().map(|item| item.id.as_str());
            let is_decided =
                |evidence| !matches!(evidence, Evidence::Undecided | Evidence::NotApplicable);
            // The template has such lines for each kind of outcome.
            if id.is_none() && !is_decided(scenario.evidence) {
                continue;
            }
            let place = places.of(&scenario.name, id, cases.len());
            match cases.get_mut(place) {
                Some(case) if case.scenario.is_some() => case.note(format!(
                    "line {} of scenarios.md is about the same case",
                    scenario.line
                )),
                Some(case) => case.scenario = Some(scenario),
                None => cases.push(Case {
                    name: scenario.name.clone(),
                    requirement: scenario.requirement.clone(),
                    state: State::Missing,
                    scenario: Some(scenario),
                    ..Case::default()
                }),
            }
        }
        for case in &mut cases {
            self.compare_with_scenario(case);
            case.tasks = self.tasks(&case.name);
        }
        cases
    }

    fn requirement(&self, name: &str) -> Option<&Requirement> {
        scenarios::requirement(self.requirements, self.group, name)
    }

    /// A line of `edges.md`, as far as it says something itself.
    fn decided(&self, entry: Entry, requirement: Option<&Requirement>) -> Case {
        let mut lacks = Vec::new();
        if entry.name.is_empty() {
            lacks.push("it has no name".to_string());
        }
        if requirement.is_none() {
            lacks.push(match entry.requirement.as_str() {
                "" => "it names no requirement".to_string(),
                name => format!("the requirement {name} does not exist"),
            });
        }
        let mut needs = |cell: &str, text: &str| {
            if cell.is_empty() {
                lacks.push(text.to_string());
            }
        };
        let state = match entry.decision.as_str() {
            "accepted" => {
                needs(&entry.expected, "it names no expected result");
                needs(&entry.source, "it names no source for the expected result");
                if !entry.source.is_empty() && !self.has_source(&entry.source) {
                    lacks.push(format!("the source {} does not exist", entry.source));
                }
                State::Missing
            }
            "dismissed" => {
                needs(&entry.reason, "it was dismissed without a reason");
                needs(&entry.decided_by, "it does not say who dismissed it");
                State::Dismissed
            }
            "not applicable" => {
                needs(&entry.reason, "it does not say why it does not apply");
                State::NotApplicable
            }
            "open" => State::Unresolved,
            "" => {
                lacks.push("it has no decision".to_string());
                State::Unresolved
            }
            other => {
                lacks.push(format!("the decision \"{other}\" is unknown"));
                State::Unresolved
            }
        };
        let current = requirement.map(fingerprint);
        Case {
            line: Some(entry.line),
            requirement: requirement.map(NamedRequirement::of),
            state: if lacks.is_empty() {
                state
            } else {
                State::Unresolved
            },
            needs_another_look: current.is_some_and(|now| now != entry.checked_against),
            name: entry.name,
            decision: Some(entry.decision),
            expected: entry.expected,
            source: entry.source,
            reason: entry.reason,
            decided_by: entry.decided_by,
            checked_against: entry.checked_against,
            notes: lacks,
            ..Case::default()
        }
    }

    /// Whether the file in the cell exists. An address on the web is not
    /// looked up.
    fn has_source(&self, cell: &str) -> bool {
        let source = target(cell);
        if source.contains("://") {
            return true;
        }
        let path = source.split(['#', ' ']).next().unwrap_or_default();
        let path = path.trim_end_matches([',', ':', ';', '`']);
        !path.is_empty()
            && [self.dir, self.root]
                .iter()
                .any(|dir| dir.join(path).is_file())
    }

    fn compare_with_scenario(&self, case: &mut Case) {
        let Some(scenario) = &case.scenario else {
            if case.state == State::Missing {
                case.note("no scenario has this name and requirement".to_string());
            }
            return;
        };
        let evidence = scenario.evidence;
        let applies = !matches!(evidence, Evidence::NotApplicable | Evidence::Undecided);
        let mut notes = Vec::new();
        case.state = match (case.state, evidence) {
            (State::Missing, _) if applies => {
                notes = self.untested(scenario);
                if scenario.requirement.is_none() {
                    notes.push("the scenario names no requirement that exists".to_string());
                    State::Unresolved
                } else if notes.is_empty() {
                    State::Covered
                } else {
                    State::Missing
                }
            }
            (State::Missing, Evidence::NotApplicable) if case.decision.is_some() => {
                notes.push("it is accepted, but the scenario does not apply".to_string());
                State::Unresolved
            }
            (State::Missing, Evidence::NotApplicable) => State::NotApplicable,
            (State::Missing, _) => {
                notes.push("the scenario is undecided".to_string());
                State::Unresolved
            }
            (state, _) => {
                if applies {
                    let decision = case.decision.as_deref().unwrap_or_default();
                    notes.push(format!("it is \"{decision}\", but the scenario applies"));
                }
                state
            }
        };
        case.notes.append(&mut notes);
    }

    /// Why the tests of a scenario do not cover it, whatever their results.
    fn untested(&self, scenario: &Scenario) -> Vec<String> {
        let requirement = scenario.requirement.as_ref();
        let requirement = requirement.and_then(|item| self.requirements.find(&item.id));
        let Some(requirement) = requirement else {
            return Vec::new();
        };
        if scenario.tests.is_empty() {
            return vec!["the scenario names no test".to_string()];
        }
        let reason = |test: &str| {
            let links = requirement.links.iter();
            let mut links = links.filter(|link| link.is_test() && link.key() == test);
            // of several tags, a current one is enough
            match links.clone().any(|link| !link.outdated) {
                true => None,
                false if links.next().is_some() => {
                    Some(format!("{test} was made for another revision"))
                }
                false => Some(format!("{test} is not linked to {}", requirement.id)),
            }
        };
        let tests: BTreeSet<&str> = scenario.tests.iter().map(|test| test.id.as_str()).collect();
        tests.into_iter().filter_map(reason).collect()
    }

    // [impl:edges/fr-008#1]
    /// The tasks that quote the name of a case.
    fn tasks(&self, name: &str) -> Vec<CaseTask> {
        let name = normalized(name);
        if name.is_empty() {
            return Vec::new();
        }
        let quoted = format!("\"{name}\"");
        let tasks = self.quoting.iter();
        let tasks = tasks.filter(|(text, _)| text.contains(&quoted));
        tasks.map(|(_, task)| CaseTask::of(task)).collect()
    }
}
