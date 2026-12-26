//! Options that take precedence over the settings of the project.

use std::path::Path;

use super::args::{PublishArgs, VerifyArgs};
use crate::config::{Config, configured_evidence, configured_inputs};
use crate::error::{Error, Outcome, Result};
use crate::output::Printed;
use crate::project::Project;
use crate::publish::{Destinations, Publish, publish};
use crate::runners::Registry;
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
        publish(
            &self.destinations(cwd, config.as_ref().ok()),
            config.and_then(|config| command(&config)),
        )
    }

    // [impl:config/fr-005#1]
    /// Without settings, only the options count.
    pub fn destinations(&self, cwd: &Path, config: Option<&Config>) -> Destinations {
        let configured = config.is_some_and(|config| config.reports.github_actions.enabled);
        let github_actions = self.github_actions || (configured && !self.no_github_actions);
        let html = self.html_report.as_deref();
        let env = |name: &str| std::env::var_os(name);
        Destinations::new(cwd, html, github_actions, env)
    }
}

impl VerifyArgs {
    // [impl:runners/fr-001#1]
    /// The report that the options name, or else the configured ones.
    pub fn inputs(
        &self,
        project: &Project,
        cwd: &Path,
        config: &Config,
        runners: &Registry,
    ) -> Result<Vec<verify::Input>> {
        let named = self.runner.is_some() || self.results.is_some() || self.root.is_some();
        if named {
            let root = self.root.as_ref().map(|path| cwd.join(path));
            return Ok(vec![verify::Input {
                runner: self.runner.clone(),
                results: self.results.as_ref().map(|path| cwd.join(path)),
                root: root.unwrap_or_else(|| project.root().to_path_buf()),
                require_fingerprint: config.verify.require_fingerprint,
                retries: config.verify.retries.unwrap_or_default(),
                ..verify::Input::default()
            }]);
        }
        let inputs = configured_inputs(project, config, runners)?;
        if !inputs.is_empty() {
            return Ok(inputs);
        }
        let mut message = "this is no Cargo project, which has a default report".to_string();
        let reporters = runners.iter();
        for (runner, directory) in reporters.filter_map(|r| Some((r, r.directory()?))) {
            message += &format!(", and there is no {directory}/\n{}", runner.hint());
        }
        Err(Error::usage(message))
    }

    // [impl:execution/fr-001#1]
    /// Where the evidence is, if the options or the settings ask for it.
    pub fn evidence(
        &self,
        project: &Project,
        cwd: &Path,
        config: &Config,
    ) -> Result<Option<execution::Settings>> {
        let configured = configured_evidence(project, config);
        let named = self.evidence.as_ref().map(|path| cwd.join(path));
        let minimum = configured.as_ref().and_then(|evidence| evidence.minimum);
        let minimum = self.min_hit_percent.or(minimum);
        match named.or(configured.map(|evidence| evidence.path)) {
            Some(path) => Ok(Some(execution::Settings { path, minimum })),
            None if minimum.is_some() => Err(Error::usage(
                "--min-hit-percent needs evidence: name its directory with --evidence",
            )),
            None => Ok(None),
        }
    }
}
