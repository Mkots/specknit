//! Options that take precedence over the settings of the project.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::args::{PublishArgs, VerifyArgs};
use crate::config::{Config, configured_evidence, configured_inputs};
use crate::error::{Error, Outcome, Result};
use crate::output::Printed;
use crate::project::Project;
use crate::publish::{Destinations, Publish, publish};
use crate::runners::{self, Registry, real};
use crate::sources::Sources;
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
    // [impl:runners/fr-001#2]
    /// The configured reports, or the one of them that the options choose. Only
    /// without any in the settings, the options stand for themselves.
    pub fn inputs(
        &self,
        project: &Project,
        cwd: &Path,
        config: &Config,
        runners: &Registry,
    ) -> Result<Vec<verify::Input>> {
        if let Some(name) = &self.runner
            && runners::find(runners, name).is_none()
        {
            return Err(Error::usage(runners::unknown(runners, name)));
        }
        let Self {
            runner,
            source,
            results,
            root,
            ..
        } = self;
        let is_named = runner.is_some() || source.is_some() || results.is_some() || root.is_some();
        if is_named {
            let named = Named {
                runner: runner.as_deref(),
                source: source.as_deref(),
                results: results.as_ref().map(|path| cwd.join(path)),
                root: root.as_ref().map(|path| cwd.join(path)),
            };
            let input = match config.verify.reports.is_empty() {
                true => named.alone(project, config, runners)?,
                false => {
                    let configured = configured_inputs(project, config, runners)?;
                    named.choose(project, configured, runners)?
                }
            };
            return Ok(vec![input]);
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

/// What the options say about the report to read.
struct Named<'a> {
    runner: Option<&'a str>,
    source: Option<&'a str>,
    results: Option<PathBuf>,
    root: Option<PathBuf>,
}

impl Named<'_> {
    /// For a project whose settings name no report.
    fn alone(
        self,
        project: &Project,
        config: &Config,
        runners: &Registry,
    ) -> Result<verify::Input> {
        let input = verify::Input {
            runner: self.runner.map(str::to_string),
            results: self.results,
            root: self.root.unwrap_or_else(|| project.root().to_path_buf()),
            source: self.source.map(str::to_string),
            require_fingerprint: config.verify.require_fingerprint,
            retries: config.verify.retries.unwrap_or_default(),
            ..verify::Input::default()
        };
        let runner = input.runner(runners)?;
        if input.source.is_some() && runner.directory().is_none() {
            return Err(Error::usage(format!(
                "reports of `{}` do not name a source, so --source cannot be checked",
                runner.name()
            )));
        }
        Ok(input)
    }

    /// The configured report that fits, with everything that the settings
    /// demand of it. Only its place can be another one.
    fn choose(
        self,
        project: &Project,
        configured: Vec<verify::Input>,
        runners: &Registry,
    ) -> Result<verify::Input> {
        let describe = |inputs: &[verify::Input]| -> String {
            let lines = inputs.iter().map(|input| describe(project, input));
            lines.collect()
        };
        let all = describe(&configured);
        let root = self.root.as_deref().map(real);
        let is_meant = |input: &verify::Input| {
            self.runner
                .is_none_or(|name| input.runner.as_deref() == Some(name))
                && self
                    .source
                    .is_none_or(|name| input.source.as_deref() == Some(name))
                && root.as_ref().is_none_or(|root| real(&input.root) == *root)
        };
        let mut fitting: Vec<_> = configured.into_iter().filter(is_meant).collect();
        if let Some(results) = &self.results
            && fitting.len() > 1
        {
            let results = real(results);
            let is_there = |input: &verify::Input| {
                place(project, input, runners).is_some_and(|place| real(&place) == results)
            };
            let there: Vec<bool> = fitting.iter().map(is_there).collect();
            if there.contains(&true) {
                let mut there = there.into_iter();
                fitting.retain(|_| there.next().unwrap_or_default());
            }
        }
        match fitting.as_mut_slice() {
            [] => Err(Error::usage(format!(
                "no report in `verify.reports` of specknit.toml fits the options:{all}\nName one of \
                 them, or add yours to the settings"
            ))),
            [input] => {
                if self.results.is_some() {
                    input.results = self.results;
                }
                Ok(std::mem::take(input))
            }
            several => Err(Error::usage(format!(
                "several reports in `verify.reports` of specknit.toml fit the options:{}\nName one \
                 of them with --source, --root, --runner or its --results, or leave the options out \
                 to check all",
                describe(several)
            ))),
        }
    }
}

/// Where a configured report is, also if only its runner knows that.
fn place(project: &Project, input: &verify::Input, runners: &Registry) -> Option<PathBuf> {
    if let Some(place) = input.expected_results(project, runners) {
        return Some(project.root().join(place));
    }
    let runner = input.runner(runners).ok()?;
    let files = Rc::new(Sources::default());
    let tests = runner.sources(&files, project.root(), &input.root).ok()?;
    tests.default_report()
}

/// A line about a configured report, as the settings have it.
fn describe(project: &Project, input: &verify::Input) -> String {
    let mut line = format!(
        "\n  runner `{}`",
        input.runner.as_deref().unwrap_or_default()
    );
    if let Some(source) = &input.source {
        line += &format!(", source `{source}`");
    }
    if let Some(results) = &input.results {
        line += &format!(", results `{}`", project.relative(results));
    }
    if input.root != project.root() {
        line += &format!(", root `{}`", project.relative(&input.root));
    }
    line
}
