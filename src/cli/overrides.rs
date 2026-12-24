//! Options that take precedence over the settings of the project.

use std::path::Path;

use super::args::{PublishArgs, VerifyArgs};
use crate::config::Config;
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

/// The reports in `specknit.toml`, or else those that are where the runners
/// write by default.
pub fn configured_inputs(
    project: &Project,
    config: &Config,
    runners: &Registry,
) -> Result<Vec<verify::Input>> {
    let root = project.root();
    let configured = &config.verify.reports;
    if configured.is_empty() {
        return discovered(project, runners);
    }
    let inputs = configured.iter().map(|report| verify::Input {
        runner: Some(report.runner.clone()),
        results: report.results.as_ref().map(|path| root.join(path)),
        root: match &report.root {
            Some(path) => root.join(path),
            None => root.to_path_buf(),
        },
        source: report.source.clone(),
        projects: report.projects.clone(),
        shards: report.shards,
    });
    Ok(inputs.collect())
}

// [impl:reporters/fr-012#1]
/// Empty if there is neither a report nor a Cargo project.
fn discovered(project: &Project, runners: &Registry) -> Result<Vec<verify::Input>> {
    let root = project.root();
    let reported = reported(project, runners);
    let directory = reported.expected_results(project, runners);
    let has_reports = directory
        .as_ref()
        .is_some_and(|directory| root.join(directory).is_dir());
    match (root.join("Cargo.toml").is_file(), has_reports) {
        (true, true) => Err(Error::usage(format!(
            "there are reports in {}, and the default report of nextest belongs to this Cargo \
             project; name what counts in [[verify.reports]] of specknit.toml",
            directory.unwrap_or_default()
        ))),
        (true, false) => Ok(vec![verify::Input {
            root: root.to_path_buf(),
            ..verify::Input::default()
        }]),
        (false, true) => Ok(vec![reported]),
        (false, false) => Ok(Vec::new()),
    }
}

/// The reports of the runner that has a directory for them.
fn reported(project: &Project, runners: &Registry) -> verify::Input {
    let runner = runners.iter().find(|runner| runner.directory().is_some());
    verify::Input {
        runner: runner.map(|runner| runner.name().to_string()),
        root: project.root().to_path_buf(),
        ..verify::Input::default()
    }
}
