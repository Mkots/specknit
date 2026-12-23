//! Options that take precedence over the settings of the project.

use std::path::Path;

use super::args::{PublishArgs, VerifyArgs};
use crate::config::Config;
use crate::error::{Error, Outcome, Result};
use crate::output::Printed;
use crate::project::Project;
use crate::publish::{Destinations, Publish, publish};
use crate::verify::{self, execution};

impl PublishArgs {
    /// Run a command with its settings and publish what it returns. If the
    /// settings are broken, that is the result.
    pub fn publish<R: Publish>(
        &self,
        cwd: &Path,
        config: Result<Config>,
        command: impl FnOnce(&Config) -> Result<Printed<R>>,
    ) -> Result<Outcome> {
        // [impl:config/fr-005#1]
        let configured = config
            .as_ref()
            .is_ok_and(|config| config.reports.github_actions.enabled);
        let github_actions = self.github_actions || (configured && !self.no_github_actions);
        let html = self.html_report.as_deref();
        let env = |name: &str| std::env::var_os(name);
        publish(
            &Destinations::new(cwd, html, github_actions, env),
            config.and_then(|config| command(&config)),
        )
    }
}

impl VerifyArgs {
    // [impl:runners/fr-001#1]
    /// The report that the options name, or else the configured ones.
    pub fn inputs(&self, project: &Project, cwd: &Path, config: &Config) -> Vec<verify::Input> {
        let configured = &config.verify.reports;
        let named = self.runner.is_some() || self.results.is_some() || self.root.is_some();
        if named || configured.is_empty() {
            let root = self.root.as_ref().map(|path| cwd.join(path));
            return vec![verify::Input {
                runner: self.runner.clone(),
                results: self.results.as_ref().map(|path| cwd.join(path)),
                root: root.unwrap_or_else(|| project.root().to_path_buf()),
            }];
        }
        configured_inputs(project, config)
    }

    // [impl:execution/fr-001#1]
    /// Where the evidence is, if the options or the settings ask for it.
    pub fn evidence(
        &self,
        project: &Project,
        cwd: &Path,
        config: &Config,
    ) -> Result<Option<execution::Settings>> {
        let configured = config.verify.evidence.as_ref();
        let path = configured.and_then(|evidence| evidence.path.as_ref());
        let path = match &self.evidence {
            Some(path) => Some(cwd.join(path)),
            None => path.map(|path| project.root().join(path)),
        };
        let minimum = configured.and_then(|evidence| evidence.min_hit_percent);
        let minimum = self.min_hit_percent.or(minimum);
        match path {
            Some(path) => Ok(Some(execution::Settings { path, minimum })),
            None if minimum.is_some() => Err(Error::usage(
                "--min-hit-percent needs evidence: name its directory with --evidence",
            )),
            None => Ok(None),
        }
    }
}

/// The reports in `specknit.toml`. Without any, the default report counts if
/// the project is a Cargo project.
pub fn configured_inputs(project: &Project, config: &Config) -> Vec<verify::Input> {
    let root = project.root();
    let configured = &config.verify.reports;
    if configured.is_empty() && root.join("Cargo.toml").is_file() {
        return vec![verify::Input {
            runner: None,
            results: None,
            root: root.to_path_buf(),
        }];
    }
    let inputs = configured.iter().map(|report| verify::Input {
        runner: Some(report.runner.clone()),
        results: report.results.as_ref().map(|path| root.join(path)),
        root: match &report.root {
            Some(path) => root.join(path),
            None => root.to_path_buf(),
        },
    });
    inputs.collect()
}
