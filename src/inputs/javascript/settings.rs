//! What a runner loads because of its configuration.

use std::collections::{HashSet, VecDeque};
use std::rc::Rc;

use super::super::files::{ancestors, below, name_of, parent};
use super::resolve::{Found, Target};
use super::{Content, Doubt, Files, Module, Node, Step, declare};
use crate::sources::javascript::options::Options;

const EXTENSIONS: [&str; 6] = ["ts", "mts", "cts", "js", "mjs", "cjs"];
/// Which runner a file with tests is for.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::inputs) enum Runner {
    Vitest,
    Playwright,
}

// [impl:review-inputs/fr-010#1]
impl Files {
    /// The configuration for the tests in a file.
    pub(super) fn add_settings(&self, file: &str, module: &Module, step: &mut Step) {
        let runner = match self.is_for_playwright(file, module) {
            true => Runner::Playwright,
            false => Runner::Vitest,
        };
        let configs = self.configs(parent(file), runner);
        let configs = configs.iter().cloned().map(Node::Whole);
        step.next.extend(configs);
    }

    /// What a file names, if it is a configuration.
    pub(super) fn add_options(&self, file: &str, step: &mut Step) {
        let source = self.source(file);
        let Ok(script) = source.script() else {
            return;
        };
        self.add_loaded(file, &script.options, step);
        let is_playwright = name_of(file).starts_with("playwright.config.");
        if is_playwright && script.options.has_dependencies {
            self.add_setup_projects(file, step);
        }
    }

    /// Whether `test` comes from Playwright, also through fixtures. The nearest
    /// runner counts.
    fn is_for_playwright(&self, file: &str, module: &Module) -> bool {
        let sources = |file: &str, module: &Module| -> Vec<Target> {
            let sources = module.sources();
            let targets = sources.map(|(specifier, _, _)| self.resolve(file, specifier));
            targets.collect()
        };
        let mut seen: HashSet<String> = HashSet::from([file.to_string()]);
        let mut open = VecDeque::from(sources(file, module));
        while let Some(target) = open.pop_front() {
            match target {
                Target::Package(name) if name == "@playwright/test" => return true,
                Target::Package(name) if name == "vitest" => return false,
                Target::File(target) if !self.is_code(&target) && seen.insert(target.clone()) => {
                    if let Content::JavaScript(module) = &*self.content(&target) {
                        open.extend(sources(&target, module));
                    }
                }
                _ => {}
            }
        }
        false
    }

    /// The nearest configuration, and one above it that lists projects. All tests
    /// of a directory have the same, so they are searched once.
    fn configs(&self, dir: &str, runner: Runner) -> Rc<[String]> {
        let key = (dir.to_string(), runner);
        if let Some(found) = self.configs.borrow().get(&key) {
            return found.clone();
        }
        let found: Rc<[String]> = self.find_configs(dir, runner).into();
        self.configs.borrow_mut().insert(key, found.clone());
        found
    }

    fn find_configs(&self, dir: &str, runner: Runner) -> Vec<String> {
        let names: &[&str] = match runner {
            // Vitest reads that of Vite only without one of its own
            Runner::Vitest => &["vitest.config", "vite.config"],
            Runner::Playwright => &["playwright.config"],
        };
        let mut found: Vec<String> = Vec::new();
        for dir in ancestors(dir) {
            let mut files = names
                .iter()
                .flat_map(|name| EXTENSIONS.map(|end| below(dir, &format!("{name}.{end}"))));
            let Some(config) = files.find(|file| self.exists(file)) else {
                continue;
            };
            let has_projects = || {
                let source = self.source(&config);
                let text = source.text().unwrap_or_default();
                text.contains("projects") || text.contains("workspace")
            };
            if found.is_empty() || (runner == Runner::Vitest && has_projects()) {
                found.push(config);
            }
        }
        if runner == Runner::Vitest {
            let workspaces = ancestors(dir).flat_map(|dir| {
                EXTENSIONS.map(|end| below(dir, &format!("vitest.workspace.{end}")))
            });
            found.extend(workspaces.filter(|file| self.exists(file)));
        }
        found
    }

    fn add_loaded(&self, config: &str, options: &Options, step: &mut Step) {
        let dir = parent(config);
        for loaded in &options.loaded {
            let path = loaded.path.as_ref();
            let target = path.and_then(|path| {
                let base = self.join(dir, path)?;
                self.find(&base)
                    .unwrap_or_default()
                    .or_else(|| match self.resolve(config, path) {
                        Target::File(file) => Some(file),
                        _ => None,
                    })
            });
            let is_package =
                |path: &String| matches!(self.resolve(config, path), Target::Package(_));
            match target {
                Some(target) => step.next.push(Node::Whole(target)),
                None if loaded.is_nothing || path.is_some_and(is_package) => {}
                None => step.doubts.push(Doubt {
                    file: config.to_string(),
                    line: loaded.line,
                    message: format!(
                        "`{}` does not say which file is loaded; {}",
                        loaded.name,
                        declare(config)
                    ),
                }),
            }
        }
    }

    /// Playwright runs projects before others that depend on them. Which files
    /// they have is up to patterns, so the usual name decides.
    fn add_setup_projects(&self, config: &str, step: &mut Step) {
        let dir = parent(config);
        let listed = self.listed().iter();
        let setups = listed.filter(|file| {
            let inside = dir.is_empty() || file.starts_with(&format!("{dir}/"));
            inside && (name_of(file).contains(".setup.") || name_of(file).contains(".teardown."))
        });
        step.next
            .extend(setups.map(|file| Node::Whole(file.clone())));
    }

    /// The file behind an alias in the configuration of Vite.
    pub(super) fn alias(&self, dir: &str, specifier: &str) -> Found {
        let configs = self.configs(dir, Runner::Vitest);
        let Some(config) = configs.first() else {
            return Ok(None);
        };
        let source = self.source(config);
        let Ok(script) = source.script() else {
            return Ok(None);
        };
        let home = parent(config);
        let mut bases = script
            .options
            .aliases
            .iter()
            .filter_map(|(find, replacement)| {
                let rest = specifier.strip_prefix(find.as_str())?;
                if !(rest.is_empty() || rest.starts_with('/') || find.ends_with('/')) {
                    return None;
                }
                let start = self.join(home, replacement.as_ref()?)?;
                let path = format!(
                    "{}/{}",
                    start.trim_end_matches('/'),
                    rest.trim_start_matches('/')
                );
                Some(path.trim_matches('/').to_string())
            });
        bases
            .find_map(|base| self.find(&base).transpose())
            .transpose()
    }
}
