//! Command line: argument definitions, dispatch, exit codes.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};

use crate::codeowners::Codeowners;
use crate::config::{Config, Profile};
use crate::error::{Error, Outcome, Result};
use crate::output::{Report, emit};
use crate::project::Project;
use crate::publish::{Destinations, Publish, publish};
use crate::runners::{RUNNERS, Registry};
use crate::{check, feature, init, lint, trace, verify};

#[derive(Debug, Parser)]
#[command(
    name = "specknit",
    version,
    about = "Spec-driven development with requirements traceable by flashtrace",
    after_help = "Exit codes: 0 clean, 1 defects found, 2 usage error"
)]
pub struct Cli {
    /// Profile of specknit.toml to use
    #[arg(long, global = true, value_enum, default_value_t)]
    profile: Profile,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Scaffold .specify/ and the agent skills
    Init(InitArgs),
    /// Report required tools and project health
    Check(JsonArgs),
    /// Create a feature or show the active one
    #[command(subcommand)]
    Feature(FeatureCommand),
    /// Work with the active feature's plan.md
    #[command(subcommand)]
    Plan(SetupCommand),
    /// Work with the active feature's tasks.md
    #[command(subcommand)]
    Tasks(SetupCommand),
    /// Catch what flashtrace skips silently
    Lint(LintArgs),
    /// Run flashtrace over the whole project
    Trace(TraceArgs),
    /// Check that the tagged tests passed in the last test run
    Verify(VerifyArgs),
}

#[derive(Debug, Args)]
struct JsonArgs {
    /// Print JSON instead of text
    #[arg(long)]
    json: bool,
}

#[derive(Debug, Args)]
struct PublishArgs {
    /// Append to the run summary and the step outputs of GitHub Actions
    /// ($GITHUB_STEP_SUMMARY, $GITHUB_OUTPUT)
    #[arg(long)]
    github_actions: bool,
    /// Do not report to GitHub Actions, even if specknit.toml enables it
    #[arg(long, conflicts_with = "github_actions")]
    no_github_actions: bool,
    /// Also write the full report as a standalone HTML file
    #[arg(long, value_name = "FILE")]
    html_report: Option<PathBuf>,
}

impl PublishArgs {
    /// Run a command with its settings and publish what it returns. If the
    /// settings are broken, that is the result.
    fn publish<R: Publish>(
        &self,
        cwd: &Path,
        config: Result<Config>,
        command: impl FnOnce(&Config) -> Result<R>,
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

#[derive(Debug, Args)]
struct LintArgs {
    #[command(flatten)]
    json: JsonArgs,
    #[command(flatten)]
    publish: PublishArgs,
}

#[derive(Debug, Args)]
struct InitArgs {
    /// Project directory, created if missing
    #[arg(default_value = ".")]
    dir: PathBuf,
    /// Agent to install skills for
    #[arg(long, default_value = "claude")]
    agent: String,
    /// Overwrite files that were edited by hand
    #[arg(long)]
    force: bool,
}

#[derive(Debug, Subcommand)]
enum FeatureCommand {
    /// Allocate the number, directory and ID group, and create spec.md
    New(FeatureNewArgs),
    /// Show the active feature, its artifacts and the next step
    Status(JsonArgs),
}

#[derive(Debug, Args)]
struct FeatureNewArgs {
    /// What the feature is, in plain words
    #[arg(required = true)]
    description: Vec<String>,
    /// Use this short name instead of deriving one from the description
    #[arg(long, value_name = "NAME")]
    short_name: Option<String>,
    /// Print JSON instead of text
    #[arg(long)]
    json: bool,
}

#[derive(Debug, Subcommand)]
enum SetupCommand {
    /// Check prerequisites and create the file from its template
    Setup(JsonArgs),
}

#[derive(Debug, Args)]
struct TraceArgs {
    /// Show one feature only (group, directory name or path); the whole
    /// project is still analyzed
    #[arg(long, value_name = "FEATURE")]
    feature: Option<String>,
    /// List every item with its trace edges, not only the defective ones
    #[arg(short, long, conflicts_with = "json")]
    verbose: bool,
    /// Print flashtrace's JSON report
    #[arg(long)]
    json: bool,
    #[command(flatten)]
    publish: PublishArgs,
}

#[derive(Debug, Args)]
struct VerifyArgs {
    /// Test runner that wrote the report: nextest, vitest or playwright
    /// [default: nextest]
    #[arg(long, value_name = "NAME")]
    runner: Option<String>,
    /// Report of the test run, instead of those in specknit.toml
    /// [default for nextest: target/nextest/default/junit.xml]
    #[arg(long, value_name = "FILE")]
    results: Option<PathBuf>,
    /// Workspace that the report is about [default: the root of the project]
    #[arg(long, value_name = "DIR")]
    root: Option<PathBuf>,
    /// Print JSON instead of text
    #[arg(long)]
    json: bool,
    #[command(flatten)]
    publish: PublishArgs,
}

impl VerifyArgs {
    // [impl:runners/fr-001#1]
    /// The report that the options name, or else the configured ones.
    fn inputs(&self, project: &Project, cwd: &Path, config: &Config) -> Vec<verify::Input> {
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
        let inputs = configured.iter().map(|report| verify::Input {
            runner: Some(report.runner.clone()),
            results: report
                .results
                .as_ref()
                .map(|path| project.root().join(path)),
            root: match &report.root {
                Some(path) => project.root().join(path),
                None => project.root().to_path_buf(),
            },
        });
        inputs.collect()
    }
}

/// Run the command of this process.
pub fn run() -> ExitCode {
    let result = std::env::current_dir()
        .map_err(Error::io("resolve", Path::new(".")))
        .and_then(|cwd| run_with(std::env::args_os(), &cwd, RUNNERS));
    match result {
        Ok(outcome) => outcome.into(),
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(2)
        }
    }
}

/// Parse the arguments, of which the first is the name of the program, and run
/// the command. clap itself exits with `2` on a usage error.
pub fn run_with(
    args: impl IntoIterator<Item = OsString>,
    cwd: &Path,
    runners: &Registry,
) -> Result<Outcome> {
    let Cli { profile, command } = Cli::parse_from(args);
    match command {
        Command::Init(args) => {
            let options = init::Options {
                agent: args.agent,
                force: args.force,
            };
            Ok(emit(&init::init(&cwd.join(args.dir), &options)?, false))
        }
        Command::Check(args) => {
            let project = Project::find_or_at(cwd);
            let config = Config::load(&project, profile, runners)?;
            Ok(emit(&check::check(&project, config)?, args.json))
        }
        Command::Feature(FeatureCommand::New(args)) => {
            let project = Project::require(cwd)?;
            let description = args.description.join(" ");
            let report = feature::new(&project, &description, args.short_name.as_deref())?;
            Ok(emit(&report, args.json))
        }
        Command::Feature(FeatureCommand::Status(args)) => {
            let project = Project::require(cwd)?;
            Ok(emit(&feature::status(&project)?, args.json))
        }
        Command::Plan(SetupCommand::Setup(args)) => {
            let project = Project::require(cwd)?;
            Ok(emit(&feature::plan_setup(&project)?, args.json))
        }
        Command::Tasks(SetupCommand::Setup(args)) => {
            let project = Project::require(cwd)?;
            Ok(emit(&feature::tasks_setup(&project)?, args.json))
        }
        Command::Lint(args) => {
            let project = Project::find_or_at(cwd);
            let config = Config::load(&project, profile, runners);
            args.publish.publish(cwd, config, |config| {
                let owners = codeowners(&project, config);
                let result = lint::lint(&project, config.lint.fail_on);
                let result = result.map(|report| report.with_owners(&project, owners.as_ref()));
                printed(result, args.json.json)
            })
        }
        Command::Trace(args) => {
            let project = Project::find_or_at(cwd);
            let options = trace::Options {
                feature: args.feature,
                verbose: args.verbose,
                json: args.json,
            };
            let config = Config::load(&project, profile, runners);
            args.publish.publish(cwd, config, |config| {
                let owners = codeowners(&project, config);
                trace::run(&project, cwd, &options, owners.as_ref())
            })
        }
        Command::Verify(args) => {
            let project = Project::find_or_at(cwd);
            let config = Config::load(&project, profile, runners);
            args.publish.publish(cwd, config, |config| {
                let owners = codeowners(&project, config);
                let inputs = args.inputs(&project, cwd, config);
                let result = verify::verify(&project, cwd, runners, &inputs);
                let result = result.map(|report| report.with_owners(cwd, owners.as_ref()));
                printed(result, args.json)
            })
        }
    }
}

// [impl:codeowners/fr-006#1]
/// Read `CODEOWNERS` if the project wants it, and name what is wrong with it.
fn codeowners(project: &Project, config: &Config) -> Option<Codeowners> {
    let owners = Codeowners::load(project, &config.reports.codeowners)?;
    for warning in owners.source.warnings() {
        eprintln!("warning: {warning}");
    }
    Some(owners)
}

/// Print the report, if there is one, and pass it on.
fn printed<R: Report>(result: Result<R>, json: bool) -> Result<R> {
    result.inspect(|report| {
        emit(report, json);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn the_command_definition_is_consistent() {
        Cli::command().debug_assert();
    }
}
