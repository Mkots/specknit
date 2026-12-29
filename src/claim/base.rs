//! The main branch of the remote: its settings, and its tasks as they can be
//! claimed.

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};
use std::rc::Rc;

use sha2::{Digest, Sha256};

use crate::bindings::Bindings;
use crate::config::Coordination;
use crate::context::tasks::Task;
use crate::error::Result;
use crate::files;
use crate::git::{self, BaseTree};
use crate::ledger::{Changed, Held, Inputs, Refusal, Renewal, Wanted, task_key};
use crate::policy_diff;
use crate::project::{CONFIG_FILE, Project};
use crate::snapshot::Snapshot;
use crate::sources::named;
use crate::task_graph::{self, ProjectPlan};
use crate::trace::Direction;

use super::reading::{policy_digest, settings_of};

pub struct Base {
    pub commit: String,
    pub settings: Coordination,
    /// A digest of all settings.
    pub policy: String,
    /// Everything in `specknit.toml`.
    pub text: Option<Vec<u8>>,
    /// Where the project is in its repository, without a slash at the end.
    pub project: String,
    tree: BaseTree,
    snapshot: Snapshot<'static>,
    bindings: OnceCell<Bindings>,
    /// By the names that people use, such as `login/T001`.
    tasks: BTreeMap<String, Planned>,
    /// The names of the tasks that are done, whatever else their plan says.
    finished: BTreeSet<String>,
    plan: Option<ProjectPlan>,
    /// Why the tasks of a feature cannot be claimed, by its ID group.
    broken: BTreeMap<String, String>,
    /// The content of the files in the commit, by path from the project.
    contents: BTreeMap<String, String>,
    /// The ID group of each `tasks.md`.
    pub groups: BTreeMap<String, String>,
    clone: Project,
    /// What people call the commit.
    pub branch: String,
    /// Commits that claims were made on, as far as somebody asked.
    older: RefCell<BTreeMap<String, Option<Rc<Base>>>>,
}

struct Planned {
    task: Task,
    /// What it waits for, or nothing.
    waits: Option<String>,
}

/// The documents. Sources matter only by their names.
fn is_document(file: &Path) -> bool {
    let is_kind = |kind: &str| file.extension().is_some_and(|found| found == kind);
    is_kind("md") || is_kind("markdown") || is_kind("toml")
}

/// The place of the project in its repository.
pub fn prefix(project: &Project) -> Result<String> {
    let place = git::prefix(project)?;
    Ok(place.trim_end_matches('/').to_string())
}

impl Base {
    pub fn load(project: &Project, commit: &str, branch: &str) -> Result<Self> {
        let text = git::content_in(project, commit, CONFIG_FILE)?;
        let settings = settings_of(commit, text.as_deref())?;
        let tree = git::tree_of(project, commit, branch, is_document)?;
        let mut base = Self {
            commit: commit.to_string(),
            settings,
            policy: policy_digest(text.as_deref()),
            text,
            plan: None,
            project: prefix(project)?,
            tasks: BTreeMap::new(),
            finished: BTreeSet::new(),
            broken: BTreeMap::new(),
            contents: git::ids_in(project, commit)?,
            snapshot: Snapshot::of(&tree.project),
            bindings: OnceCell::new(),
            tree,
            groups: BTreeMap::new(),
            clone: project.clone(),
            branch: branch.to_string(),
            older: RefCell::default(),
        };
        base.read_plan()
            .map_err(|error| base.tree.describe(error))?;
        Ok(base)
    }

    fn read_plan(&mut self) -> Result<()> {
        let project = self.tree.project.clone();
        let mut has_tasks = false;
        for feature in project.features()? {
            let file = feature.dir.join("tasks.md");
            if let Some(text) = files::read_text_optional(&file)? {
                if let Ok(group) = &feature.group {
                    self.groups.insert(project.relative(&file), group.clone());
                }
                self.place_files(&text)?;
                has_tasks = true;
            }
        }
        if !has_tasks {
            return Ok(());
        }
        self.plan = Some(task_graph::load_all(&project)?);
        self.read_tasks();
        Ok(())
    }

    // [impl:integration/fr-009-plan#1]
    /// Tasks whose work was integrated are done, whatever their box says.
    pub fn settle(&mut self, finished: &BTreeSet<String>) {
        let done = self.done();
        let new = finished.iter().filter(|key| !done.contains(*key));
        let new: Vec<&str> = new.filter_map(|key| self.own_task(key)).collect();
        if let Some(plan) = self.plan.as_mut().filter(|_| !new.is_empty()) {
            plan.finish(&new);
            self.read_tasks();
        }
    }

    /// The name of a task in this project.
    pub fn own_task<'a>(&self, key: &'a str) -> Option<&'a str> {
        match self.project.as_str() {
            "" => (!key.contains(':')).then_some(key),
            project => key.strip_prefix(project)?.strip_prefix(':'),
        }
    }

    fn read_tasks(&mut self) {
        let Some(plan) = &self.plan else {
            return;
        };
        self.tasks.clear();
        for planned in plan.planned() {
            let task = Planned {
                task: planned.task.clone(),
                waits: planned.waits,
            };
            self.tasks.insert(planned.task.id.clone(), task);
        }
        self.finished = plan.finished().into_iter().map(str::to_string).collect();
        let broken = plan.broken();
        self.broken = broken
            .map(|(group, problem)| (group.to_string(), problem))
            .collect();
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

    /// A path from the root of the repository as one of the project, if it is there.
    pub fn in_project<'a>(&self, path: &'a str) -> Option<&'a str> {
        match self.project.as_str() {
            "" => Some(path),
            project => path.strip_prefix(project)?.strip_prefix('/'),
        }
    }

    /// What a claim gets when its owner accepts the main branch as it is.
    pub fn renewal(&self, held: &Held) -> Result<Renewal> {
        let name = &held.claim.task;
        Ok(Renewal {
            id: held.claim.id.clone(),
            paths: self.paths(&self.tasks[name].task),
            inputs: self.inputs(name)?,
        })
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
        let done = self.finished.iter();
        done.map(|name| task_key(&self.project, name)).collect()
    }

    // [impl:claims/fr-012#1]
    /// What the work on a task relies on.
    pub fn inputs(&self, name: &str) -> Result<Inputs> {
        let inputs = self.read_inputs(name);
        inputs.map_err(|error| self.tree.describe(error))
    }

    fn bindings(&self) -> Result<&Bindings> {
        if self.bindings.get().is_none() {
            let _ = self.bindings.set(Bindings::load(&self.tree.project)?);
        }
        Ok(self.bindings.get().expect("they were loaded"))
    }

    /// The requirements that the task names, in the graph.
    fn origins(&self, task: &Task) -> Result<Vec<usize>> {
        let graph = &self.snapshot.requirements()?.graph;
        let named_ones = task.requirements.iter();
        let origins = named_ones.filter_map(|reference| graph.position(&reference.key));
        Ok(origins.collect())
    }

    fn read_inputs(&self, name: &str) -> Result<Inputs> {
        let planned = &self.tasks[name];
        let requirements = self.snapshot.requirements()?;
        let bindings = self.bindings()?;
        let origins = self.origins(&planned.task)?;
        let reached = requirements
            .graph
            .traverse(&origins, Direction::Upstream, None);
        let reached = reached.nodes.iter().map(|node| node.index);
        let all: BTreeSet<usize> = origins.iter().copied().chain(reached).collect();
        let mut inputs = Inputs {
            task: digest(&[&planned.task.text]),
            prerequisites: planned.task.prerequisites.clone(),
            ..Inputs::default()
        };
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

// What became of the inputs of a claim.
impl Base {
    /// The task that a claim is about and its inputs now, or why nobody can tell.
    pub fn now(&self, held: &Held) -> Result<Now> {
        let name = &held.claim.task;
        if held.project != self.project {
            let project = held.project.clone();
            let refusal = Refusal::OtherProject { project };
            return Ok(Now::Unknown(refusal.text()));
        }
        // That counts even if the rest of the plan is broken.
        if self.finished.contains(name) {
            return Ok(Now::Done);
        }
        if let Some(planned) = self.tasks.get(name) {
            return Ok(Now::Open {
                inputs: self.inputs(name)?,
                paths: self.paths(&planned.task),
            });
        }
        let group = name.split_once('/').map_or("", |(group, _)| group);
        Ok(match self.broken.get(group) {
            Some(problem) => Now::Unknown(format!("the plan of {group} is broken: {problem}")),
            None => Now::Gone,
        })
    }

    // [impl:stale-claims/fr-002#1]
    /// The names from the task to an input that changed. What the main branch no
    /// longer leads to is looked up in the commit that the claim was made on. Empty
    /// if that is gone, too.
    pub fn way(&self, held: &Held, changed: &Changed) -> Result<Vec<String>> {
        let name = &held.claim.task;
        if !matches!(changed, Changed::Requirement { .. } | Changed::File { .. }) {
            return Ok(vec![name.clone()]);
        }
        if let Some(way) = self.way_here(name, changed)? {
            return Ok(way);
        }
        let known = self.older.borrow().get(&held.base).cloned();
        let older = known.unwrap_or_else(|| {
            // It is only for an explanation, so an old commit may be missing.
            let base = Self::load(&self.clone, &held.base, &self.branch);
            let base = base.ok().map(Rc::new);
            self.older
                .borrow_mut()
                .insert(held.base.clone(), base.clone());
            base
        });
        let way = older.and_then(|base| base.way_here(name, changed).ok().flatten());
        Ok(way.unwrap_or_default())
    }

    fn way_here(&self, name: &str, changed: &Changed) -> Result<Option<Vec<String>>> {
        let Some(planned) = self.tasks.get(name) else {
            return Ok(None);
        };
        let graph = &self.snapshot.requirements()?.graph;
        let origins = self.origins(&planned.task)?;
        let way_to = |key: &str| {
            let way = graph.way(&origins, key)?;
            let ids = way.iter().map(|&index| graph.node(index).id.clone());
            Some(std::iter::once(name.to_string()).chain(ids).collect())
        };
        let way: Option<Vec<String>> = match changed {
            Changed::Requirement { id, .. } => way_to(id).or_else(|| {
                let mut named = planned.task.requirements.iter();
                let is_named = named.any(|reference| reference.key == *id);
                is_named.then(|| vec![name.to_string(), id.clone()])
            }),
            Changed::File { file, .. } => {
                let ways = self.bindings()?.of_file(file).filter_map(&way_to);
                let shortest = ways.min_by_key(Vec::len);
                shortest.map(|mut way| {
                    way.push(file.clone());
                    way
                })
            }
            _ => None,
        };
        Ok(way)
    }

    // [impl:stale-claims/fr-005#1]
    /// The settings that are different since the claim was made or renewed.
    pub fn changed_settings(&self, held: &Held) -> Result<Vec<policy_diff::Change>> {
        if held.base == self.commit {
            return Ok(Vec::new());
        }
        policy_diff::settings_of(&self.clone, &held.base, &self.commit)
    }
}

/// A task as the main branch has it now.
pub enum Now {
    Open { inputs: Inputs, paths: Vec<String> },
    Done,
    Gone,
    Unknown(String),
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
