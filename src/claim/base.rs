//! The main branch of the remote: its settings, and its tasks as they can be
//! claimed.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

use sha2::{Digest, Sha256};

use crate::bindings::Bindings;
use crate::config::{Config, Coordination, Profile};
use crate::context::tasks::Task;
use crate::error::{Error, Result};
use crate::files;
use crate::git::{self, BaseTree};
use crate::ledger::{Inputs, Refusal, Wanted, task_key};
use crate::project::{CONFIG_FILE, Project};
use crate::snapshot::Snapshot;
use crate::sources::named;
use crate::task_graph;
use crate::trace::Direction;

pub struct Base {
    pub commit: String,
    pub settings: Coordination,
    /// Where the project is in its repository, without a slash at the end.
    pub project: String,
    tree: BaseTree,
    snapshot: Snapshot<'static>,
    bindings: OnceCell<Bindings>,
    /// By the names that people use, such as `login/T001`.
    tasks: BTreeMap<String, Planned>,
    /// Why the tasks of a feature cannot be claimed, by its ID group.
    broken: BTreeMap<String, String>,
    /// The content of the files in the commit, by path from the project.
    contents: BTreeMap<String, String>,
}

struct Planned {
    task: Task,
    group: String,
    /// What it waits for, or nothing.
    waits: Option<String>,
}

/// The documents. Sources matter only by their names.
fn is_document(file: &Path) -> bool {
    let is_kind = |kind: &str| file.extension().is_some_and(|found| found == kind);
    is_kind("md") || is_kind("markdown") || is_kind("toml")
}

/// Only the settings, for commands that ask for no task.
pub fn settings(project: &Project, commit: &str) -> Result<Coordination> {
    let text = git::content_in(project, commit, CONFIG_FILE)?;
    let name = format!("{commit}:{CONFIG_FILE}");
    let text = text.map(String::from_utf8).transpose();
    let text = text.map_err(|_| Error::usage(format!("{name} is not UTF-8")))?;
    // It is the same in both profiles.
    let config = Config::of_text(Path::new(&name), text.as_deref(), Profile::Local)?;
    Ok(config.coordination)
}

/// The place of the project in its repository.
pub fn prefix(project: &Project) -> Result<String> {
    let place = git::prefix(project)?;
    Ok(place.trim_end_matches('/').to_string())
}

impl Base {
    pub fn load(project: &Project, commit: &str, branch: &str) -> Result<Self> {
        let settings = settings(project, commit)?;
        let tree = git::tree_of(project, commit, branch, is_document)?;
        let mut base = Self {
            commit: commit.to_string(),
            settings,
            project: prefix(project)?,
            tasks: BTreeMap::new(),
            broken: BTreeMap::new(),
            contents: git::ids_in(project, commit)?,
            snapshot: Snapshot::of(&tree.project),
            bindings: OnceCell::new(),
            tree,
        };
        base.read_plan()
            .map_err(|error| base.tree.describe(error))?;
        Ok(base)
    }

    fn read_plan(&mut self) -> Result<()> {
        let project = self.tree.project.clone();
        for feature in project.features()? {
            let Ok(group) = feature.group else {
                continue;
            };
            let Some(text) = files::read_text_optional(&feature.dir.join("tasks.md"))? else {
                continue;
            };
            self.place_files(&text)?;
            let directory = project.relative(&feature.dir);
            let plan = match task_graph::load(&project, Some(&directory)) {
                Ok(plan) => plan,
                Err(error) => {
                    let error = self.tree.describe(error).to_string();
                    self.broken.insert(group, error);
                    continue;
                }
            };
            let Some(states) = plan.beside(&[], &[]) else {
                let problems = plan.head.messages();
                let problem = problems.map(|(_, message)| message).next();
                self.broken.insert(group, problem.unwrap_or_default());
                continue;
            };
            let waits: BTreeMap<&str, String> = states
                .blocked
                .iter()
                .map(|task| (task.place.id.as_str(), task.why()))
                .collect();
            for task in &plan.tasks {
                let planned = Planned {
                    waits: waits.get(task.id.as_str()).cloned(),
                    task: task.clone(),
                    group: group.clone(),
                };
                self.tasks.insert(format!("{group}/{}", task.id), planned);
            }
        }
        Ok(())
    }

    /// Whether a word in a task is a path depends on the files that exist. Only
    /// their names are needed, so they are empty here.
    fn place_files(&self, text: &str) -> Result<()> {
        let root = self.tree.project.root();
        for word in text.split(|c: char| c.is_whitespace() || "`()\"',;:".contains(c)) {
            let word = word.trim_start_matches("./").trim_end_matches('.');
            let is_plain = |part| matches!(part, Component::Normal(_));
            if word.is_empty() || !Path::new(word).components().all(is_plain) {
                continue;
            }
            let word = word.trim_end_matches('/');
            let inside = format!("{word}/");
            let mut from = self.contents.range(inside.clone()..);
            let first = from.next().filter(|(file, _)| file.starts_with(&inside));
            let file = match self.contents.get_key_value(word) {
                Some((file, _)) => Some(file),
                None => first.map(|(file, _)| file),
            };
            if let Some(file) = file {
                files::create(root, &root.join(file), "")?;
            }
        }
        Ok(())
    }

    /// The task as it can be claimed.
    pub fn wanted(&self, name: &str) -> std::result::Result<Wanted, Refusal> {
        let not_ready = |message: String| Err(Refusal::NotReady { message });
        let Some(planned) = self.tasks.get(name) else {
            let group = name.split_once('/').map_or(name, |(group, _)| group);
            return not_ready(match self.broken.get(group) {
                Some(problem) => format!("the plan of {group} is broken: {problem}"),
                None => {
                    "the main branch has no such task; the name is GROUP/TASK, such as login/T001"
                        .to_string()
                }
            });
        };
        if planned.task.done {
            return not_ready("it is done already".to_string());
        }
        if let Some(waits) = &planned.waits {
            return not_ready(format!("it {waits}"));
        }
        Ok(Wanted {
            key: task_key(&self.project, name),
            paths: self.paths(&planned.task),
        })
    }

    /// Like [`Base::wanted`], for a task that somebody works on already, so that
    /// it was ready once.
    pub fn wanted_again(&self, name: &str) -> std::result::Result<Wanted, Refusal> {
        match self.tasks.get(name) {
            Some(planned) if !planned.task.done => Ok(Wanted {
                key: task_key(&self.project, name),
                paths: self.paths(&planned.task),
            }),
            _ => self.wanted(name),
        }
    }

    /// From the root of the repository. Empty if nobody can tell what the task
    /// changes or what it waits for.
    fn paths(&self, task: &Task) -> Vec<String> {
        if task.files.is_empty() || !task.unread_prerequisites.is_empty() {
            return Vec::new();
        }
        let names = task.files.iter().chain(&task.possible_files);
        let paths = names.map(|name| match self.project.as_str() {
            "" => name.clone(),
            project => format!("{project}/{name}"),
        });
        paths.collect()
    }

    /// The tasks that are finished, by their keys.
    pub fn done(&self) -> BTreeSet<String> {
        let done = self.tasks.iter().filter(|(_, planned)| planned.task.done);
        done.map(|(name, _)| task_key(&self.project, name))
            .collect()
    }

    // [impl:claims/fr-010#1]
    /// What the work on a task relies on.
    pub fn inputs(&self, name: &str) -> Result<Inputs> {
        let inputs = self.read_inputs(name);
        inputs.map_err(|error| self.tree.describe(error))
    }

    fn read_inputs(&self, name: &str) -> Result<Inputs> {
        let planned = &self.tasks[name];
        let requirements = self.snapshot.requirements()?;
        if self.bindings.get().is_none() {
            let _ = self.bindings.set(Bindings::load(&self.tree.project)?);
        }
        let bindings = self.bindings.get().expect("they were loaded");
        let named_ones = planned.task.requirements.iter();
        let origins: Vec<usize> = named_ones
            .filter_map(|reference| requirements.graph.position(&reference.key))
            .collect();
        let reached = requirements
            .graph
            .traverse(&origins, Direction::Upstream, None);
        let reached = reached.nodes.iter().map(|node| node.index);
        let all: BTreeSet<usize> = origins.iter().copied().chain(reached).collect();
        let mut inputs = Inputs {
            task: digest(&[&planned.task.text]),
            ..Inputs::default()
        };
        let prerequisites = planned.task.prerequisites.iter();
        let qualified = prerequisites.map(|id| match id.contains('/') {
            true => id.clone(),
            false => format!("{}/{id}", planned.group),
        });
        inputs.prerequisites = qualified.collect();
        for item in all
            .iter()
            .filter_map(|&index| requirements.items.get(index))
        {
            let revision = item
                .id
                .rsplit_once('#')
                .map_or("", |(_, revision)| revision);
            let title = item.title.as_deref().unwrap_or_default();
            let text = digest(&[title, &item.statement]);
            let state = format!("{revision} {text}");
            inputs.requirements.insert(item.key.clone(), state);
            for binding in bindings.for_requirement(&item.key) {
                let files = self.contents.iter().filter(|(file, _)| {
                    let mut patterns = binding.files.iter();
                    patterns.any(|(_, pattern, _)| pattern.matches(file))
                });
                let files = files.map(|(file, content)| (file.clone(), content.clone()));
                inputs.files.extend(files);
            }
        }
        // A requirement that does not exist yet is an input too: it may appear.
        for reference in &planned.task.requirements {
            let entry = inputs.requirements.entry(reference.key.clone());
            entry.or_insert_with(|| "missing".to_string());
        }
        Ok(inputs)
    }
}

fn digest(texts: &[&str]) -> String {
    let mut hasher = Sha256::new();
    for text in texts {
        // Line breaks and indentation carry no meaning.
        let words: Vec<&str> = text.split_whitespace().collect();
        hasher.update(words.join(" "));
        hasher.update([0]);
    }
    named(hasher)
}
