//! The tasks of several features in one list, with one order.
//!
//! The plan of one feature is the same list with only its own tasks, and with
//! those of the features that its prerequisites lead to.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use serde::Serialize;

use super::order::Order;
use super::problems::{self, Finding, Kind};
use crate::context::tasks::{self, Task};
use crate::error::Result;
use crate::feature::{self, FeatureReport};
use crate::files;
use crate::project::Project;
use crate::project::features::FeatureGroup;
use crate::scaffold::templates;
use crate::snapshot::Snapshot;

/// A feature in the list.
#[derive(Debug, Clone, Serialize)]
pub struct Part {
    /// Name of the directory.
    pub feature: String,
    /// `None` if the name of the directory gives none.
    pub group: Option<String>,
    pub feature_directory: String,
    pub tasks_file: String,
    /// Whether there is a `tasks.md`.
    pub planned: bool,
    /// Without problems. Otherwise none of its tasks is scheduled.
    pub ok: bool,
    /// How many tasks are open.
    pub open: usize,
    #[serde(skip)]
    pub tasks: Range<usize>,
}

/// The `tasks.md` of a feature.
pub struct Source {
    pub status: FeatureReport,
    pub text: String,
}

pub struct Joint {
    pub parts: Vec<Part>,
    /// The tasks of each part are next to each other.
    pub tasks: Vec<Task>,
    pub order: Order,
    /// About all parts, in their order.
    pub problems: Vec<Finding>,
    /// About the features that the plan is for.
    pub review: Vec<Finding>,
    /// The features that the plan is for: the first one, or all.
    asked: usize,
}

/// The features of a project by their ID group, to find those that a
/// prerequisite names.
struct Groups(BTreeMap<String, Vec<FeatureGroup>>);

impl Groups {
    fn of(project: &Project) -> Result<Self> {
        let mut groups: BTreeMap<String, Vec<FeatureGroup>> = BTreeMap::new();
        for feature in project.features()? {
            if let Ok(group) = &feature.group {
                groups.entry(group.clone()).or_default().push(feature);
            }
        }
        Ok(Self(groups))
    }

    fn read(&self, project: &Project, group: &str) -> Result<Vec<Source>> {
        let mut sources = Vec::new();
        for feature in self.0.get(group).into_iter().flatten() {
            sources.extend(read(project, &project.relative(&feature.dir))?);
        }
        Ok(sources)
    }
}

/// `None` if the feature has no `tasks.md`.
pub fn read(project: &Project, feature_directory: &str) -> Result<Option<Source>> {
    let status = feature::status(project, Some(feature_directory))?;
    let text = files::read_text_optional(&project.root().join(&status.tasks_file))?;
    Ok(text.map(|text| Source { status, text }))
}

/// The ID group in front of a qualified ID.
fn group_of(id: &str) -> Option<&str> {
    id.rsplit_once('/').map(|(group, _)| group)
}

impl Joint {
    /// The plan of one feature. Its own tasks keep their short names. Other
    /// features are read only if a prerequisite leads there.
    pub fn of_feature(project: &Project, source: Source) -> Result<Self> {
        let own = source.status.group.clone();
        let mut list = List::new(project, Some(&own));
        list.add(source);
        let mut groups = Groups(BTreeMap::new());
        let mut seen = BTreeSet::from([own.clone()]);
        let mut next = 0;
        while let Some(task) = list.tasks.get(next) {
            next += 1;
            let named: Vec<String> = task.prerequisites.clone();
            for group in named.iter().filter_map(|id| group_of(id)) {
                if !seen.insert(group.to_string()) {
                    continue;
                }
                if groups.0.is_empty() {
                    groups = Groups::of(project)?;
                }
                for source in groups.read(project, group)? {
                    list.add(source);
                }
            }
        }
        list.finish(&groups, 1)
    }

    // [impl:project-plan/fr-004#1]
    /// The plan of all features, in the order of their directories. All tasks
    /// have qualified names.
    pub fn of_project(project: &Project) -> Result<Self> {
        let mut list = List::new(project, None);
        for feature in project.features()? {
            let directory = project.relative(&feature.dir);
            let tasks_file = format!("{directory}/tasks.md");
            let mut problem = None;
            match &feature.group {
                Ok(_) => {
                    if let Some(source) = read(project, &directory)? {
                        list.add(source);
                        continue;
                    }
                }
                Err(error) if project.root().join(&tasks_file).is_file() => {
                    problem = Some(error.to_string());
                }
                Err(_) => {}
            }
            let name = feature.dir.file_name().unwrap_or_default();
            list.parts.push(Part {
                feature: name.to_string_lossy().into_owned(),
                group: feature.group.ok(),
                feature_directory: directory,
                planned: problem.is_some(),
                ok: problem.is_none(),
                open: 0,
                tasks: list.tasks.len()..list.tasks.len(),
                tasks_file: tasks_file.clone(),
            });
            list.texts.push(String::new());
            if let Some(message) = problem {
                let finding = Finding::of_file(Kind::NoGroup, Some(&tasks_file), message);
                list.problems.push(finding);
            }
        }
        let asked = list.parts.len();
        list.finish(&Groups::of(project)?, asked)
    }

    /// How many tasks, from the first one on, belong to the features that the
    /// plan is for.
    pub fn own(&self) -> usize {
        let last = self.parts[..self.asked].last();
        last.map_or(0, |part| part.tasks.end)
    }

    /// Take the tasks with these IDs as done.
    pub fn finish(&mut self, ids: &[&str]) {
        let tasks = self.tasks.iter_mut();
        for task in tasks.filter(|task| ids.contains(&task.id.as_str())) {
            task.done = true;
        }
        for part in &mut self.parts {
            let tasks = self.tasks[part.tasks.clone()].iter();
            part.open = tasks.filter(|task| !task.done).count();
        }
        // A task that looked open can be what such a finding was about.
        let review = std::mem::take(&mut self.review).into_iter();
        let review = review.filter_map(|finding| {
            let index = match finding.tasks.first() {
                Some(place) if finding.kind == Kind::InconsistentCompletion => self.find(&place.id),
                _ => None,
            };
            match index {
                Some(index) => problems::inconsistent_completion(&self.tasks, index, &self.order),
                None => Some(finding),
            }
        });
        self.review = review.collect();
    }

    pub fn done(&self) -> Vec<bool> {
        self.tasks.iter().map(|task| task.done).collect()
    }

    /// The tasks that do not start, because nobody asked about them or their
    /// feature has a broken plan.
    pub fn aside(&self) -> Vec<bool> {
        let mut aside = vec![true; self.tasks.len()];
        for part in self.parts[..self.asked].iter().filter(|part| part.ok) {
            aside[part.tasks.clone()].fill(false);
        }
        aside
    }
}

/// A plan that is being put together.
struct List<'a> {
    project: &'a Project,
    /// The ID group whose tasks keep their short names.
    short: Option<&'a str>,
    parts: Vec<Part>,
    /// The document of each part.
    texts: Vec<String>,
    tasks: Vec<Task>,
    problems: Vec<Finding>,
}

impl<'a> List<'a> {
    fn new(project: &'a Project, short: Option<&'a str>) -> Self {
        Self {
            project,
            short,
            parts: Vec::new(),
            texts: Vec::new(),
            tasks: Vec::new(),
            problems: Vec::new(),
        }
    }

    fn add(&mut self, source: Source) {
        let Source { status, text } = source;
        let mut tasks = tasks::parse(&text, &status.group, self.project.root());
        let qualified = self.short != Some(&status.group);
        for task in &mut tasks {
            if qualified {
                task.qualify(&status.group);
                task.tasks_file = Some(status.tasks_file.clone());
            }
            // the feature with the short names
            if let Some(short) = self.short.filter(|_| qualified) {
                for id in &mut task.prerequisites {
                    if group_of(id) == Some(short) {
                        id.drain(..=short.len());
                    }
                }
            }
        }
        if tasks.is_empty() {
            let file = qualified.then_some(&status.tasks_file);
            self.problems.push(problems::no_tasks(file));
        }
        let first = self.tasks.len();
        self.tasks.extend(tasks);
        self.parts.push(Part {
            feature: status.feature,
            group: Some(status.group),
            feature_directory: status.feature_directory,
            tasks_file: status.tasks_file,
            planned: true,
            ok: true,
            open: self.tasks[first..].iter().filter(|task| !task.done).count(),
            tasks: first..self.tasks.len(),
        });
        self.texts.push(text);
    }

    // [impl:project-plan/fr-003#1]
    // [impl:project-plan/fr-010#1]
    fn finish(self, groups: &Groups, asked: usize) -> Result<Joint> {
        let Self {
            project,
            short,
            mut parts,
            texts,
            tasks,
            mut problems,
        } = self;
        let order = Order::new(&tasks);
        let numbers: BTreeMap<String, usize> = parts
            .iter()
            .map(|part| part.tasks_file.clone())
            .zip(0..)
            .collect();
        // only the first part has short names, which come without a file
        let part_of = |file: Option<&String>| file.map_or(0, |file| numbers[file]);

        let samples = Samples::new(project, &parts, short)?;
        let missing = |id: &str| {
            let Some(group) = group_of(id) else {
                return "which does not exist".to_string();
            };
            let planned = parts
                .iter()
                .any(|part| part.planned && part.group.as_deref() == Some(group));
            if planned {
                "which does not exist".to_string()
            } else if groups.0.contains_key(group) {
                format!("but the feature {group} has no tasks.md")
            } else {
                format!("but there is no feature with the ID group {group}")
            }
        };
        let is_sample = |task: &Task| samples.contain(part_of(task.tasks_file.as_ref()), task);
        problems.extend(problems::problems(&tasks, &order, is_sample, missing));
        // a cycle breaks each feature that it goes through
        let mut broken: BTreeSet<usize> = BTreeSet::new();
        for finding in &problems {
            broken.insert(part_of(finding.tasks_file.as_ref()));
            let places = finding.tasks.iter();
            broken.extend(places.map(|place| part_of(place.tasks_file.as_ref())));
        }
        // of cycles that have a task in common, only one is among the problems
        let on_cycles = order.on_cycles();
        for (number, part) in parts.iter().enumerate() {
            let index = part.tasks.clone().find(|&index| on_cycles[index]);
            if let Some(index) = index.filter(|_| !broken.contains(&number)) {
                problems.extend(problems::cycle_through(&tasks, &order, index));
                broken.insert(number);
            }
        }
        for number in broken {
            parts[number].ok = false;
        }
        problems.sort_by_key(|finding| (part_of(finding.tasks_file.as_ref()), finding.line));

        let snapshot = Snapshot::of(project);
        let requirements = snapshot.requirements()?;
        let mut review = Vec::new();
        for (number, part) in parts[..asked].iter().enumerate() {
            let own = part.tasks.clone();
            let mut findings =
                problems::review(&texts[number], &tasks, own.clone(), &order, requirements);
            if short.is_none() {
                // completed features keep the references of their time
                let is_done = |line: usize| {
                    let found = tasks[own.clone()].binary_search_by_key(&line, |task| task.line);
                    found.is_ok_and(|index| tasks[own.start + index].done)
                };
                findings.retain(|finding| {
                    let is_history = matches!(
                        finding.kind,
                        Kind::RequirementReference | Kind::PrerequisiteInWords
                    );
                    !(is_history && finding.line.is_some_and(is_done))
                });
            }
            for finding in &mut findings {
                finding.tasks_file = short.is_none().then(|| part.tasks_file.clone());
            }
            for index in own.filter(|&index| part.ok && !tasks[index].done) {
                let named = order
                    .prerequisites(index)
                    .iter()
                    .map(|&other| &tasks[other]);
                let broken = named
                    .filter(|other| !other.done && !parts[part_of(other.tasks_file.as_ref())].ok);
                findings.extend(broken.map(|other| problems::broken_feature(&tasks[index], other)));
            }
            findings.sort_by_key(|finding| finding.line);
            review.extend(findings);
        }
        Ok(Joint {
            parts,
            tasks,
            order,
            problems,
            review,
            asked,
        })
    }
}

/// What the template for tasks has, to find tasks that nobody wrote.
struct Samples {
    /// For each part.
    templates: Vec<(String, Vec<Task>)>,
}

impl Samples {
    fn new(project: &Project, parts: &[Part], short: Option<&str>) -> Result<Self> {
        let template = templates::resolve(project, templates::TASKS)?;
        let of_part = |part: &Part| {
            let group = part.group.as_deref().or(short).unwrap_or_default();
            let template = templates::render(&template, &[("<group>", group)]);
            let samples = tasks::parse(&template, group, project.root());
            (template, samples)
        };
        Ok(Self {
            templates: parts.iter().map(of_part).collect(),
        })
    }

    fn contain(&self, part: usize, task: &Task) -> bool {
        let (template, samples) = &self.templates[part];
        templates::has_placeholders(template, &task.text)
            && samples.iter().any(|sample| sample.text == task.text)
    }
}
