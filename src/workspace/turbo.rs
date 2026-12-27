//! The tasks that Turborepo knows, as far as a command needs them.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use super::{Package, Workspace};
use crate::error::{Error, Result};
use crate::files;
use crate::project::Project;

const NAMES: [&str; 2] = ["turbo.json", "turbo.jsonc"];

// [impl:run-plan/fr-003-turbo#1]
/// The configuration of the root and of the packages.
#[derive(Debug)]
pub struct Turbo {
    root: Tasks,
    /// By directory, for those that have one.
    packages: BTreeMap<String, Tasks>,
}

type Tasks = BTreeMap<String, Task>;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Task {
    cache: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Configuration {
    tasks: Tasks,
    /// What Turborepo 1 called them.
    pipeline: Tasks,
}

impl Turbo {
    /// `None` if the workspace does not use it.
    pub fn load(project: &Project, workspace: &Workspace) -> Result<Option<Self>> {
        if !workspace.turborepo {
            return Ok(None);
        }
        let mut packages = BTreeMap::new();
        for package in &workspace.packages {
            if let Some(tasks) = tasks(&project.root().join(&package.dir))? {
                packages.insert(package.dir.clone(), tasks);
            }
        }
        Ok(Some(Self {
            root: tasks(project.root())?.unwrap_or_default(),
            packages,
        }))
    }

    /// The configurations of a task, the most special one first. A package
    /// inherits what its own does not say.
    fn of<'a>(&'a self, package: Option<&'a Package>, task: &str) -> Vec<&'a Task> {
        let Some(package) = package else {
            // A task of the root needs its full name.
            return self.root.get(&format!("//#{task}")).into_iter().collect();
        };
        let own = self.packages.get(&package.dir);
        let own = own.and_then(|tasks| tasks.get(task));
        let named = self.root.get(&format!("{}#{task}", package.name));
        let shared = self.root.get(task);
        own.into_iter().chain(named).chain(shared).collect()
    }

    /// Whether it can run the script of a package, or that of the root.
    pub fn has(&self, package: Option<&Package>, task: &str) -> bool {
        !self.of(package, task).is_empty()
    }

    /// Whether it can answer with an old result instead of a run.
    pub fn is_cached(&self, package: Option<&Package>, task: &str) -> bool {
        let of = self.of(package, task);
        of.iter().find_map(|task| task.cache).unwrap_or(true)
    }
}

fn tasks(dir: &Path) -> Result<Option<Tasks>> {
    for name in NAMES {
        let path = dir.join(name);
        let Some(text) = files::read_text_optional(&path)? else {
            continue;
        };
        let found: Configuration = serde_json::from_str(&files::without_comments(&text))
            .map_err(|error| Error::usage(format!("{}: {error}", path.display())))?;
        let mut tasks = found.pipeline;
        tasks.extend(found.tasks);
        return Ok(Some(tasks));
    }
    Ok(None)
}
