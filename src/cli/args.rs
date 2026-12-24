//! What the command line accepts.

use std::path::PathBuf;

use clap::{ArgGroup, Args, Parser, Subcommand};

use crate::config::Profile;
use crate::query::Target;
use crate::verify::execution::Percent;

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
    pub profile: Profile,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Scaffold .specify/ and the agent skills
    Init(InitArgs),
    /// Report required tools and project health
    Check(CheckArgs),
    /// Create a feature or show the active one
    #[command(subcommand)]
    Feature(FeatureCommand),
    /// Work with a feature's plan.md
    #[command(subcommand)]
    Plan(SetupCommand),
    /// Create a feature's tasks.md, or show the order of its tasks
    #[command(subcommand)]
    Tasks(TasksCommand),
    /// Catch what flashtrace skips silently
    Lint(LintArgs),
    /// Run flashtrace over the whole project
    Trace(TraceArgs),
    /// Check that the tagged tests passed in the last test run
    Verify(VerifyArgs),
    /// Sign files that specknit.toml protects, after you reviewed them. Asks for
    /// the password of your Minisign key
    Approve(ApproveArgs),
    /// Collect what an agent needs to work on tasks of a feature, or with
    /// --brief to start on a change
    Context(ContextArgs),
    /// Show which requirements changed since a Git revision, and what is
    /// linked to them
    Review(BaseArgs),
    /// Plan a focused test run for the changes since a Git revision, and show
    /// what is left to check. Runs no tests
    Tests(BaseArgs),
    /// Look up requirements by ID, feature or file, with their code, tests and
    /// links to other requirements
    Query(QueryArgs),
    /// Show what a change of a requirement or a file can affect. Advice, no
    /// verdict
    Impact(ImpactArgs),
    /// Show one row for each requirement, with its design, code, tests and
    /// their results
    Matrix(MatrixArgs),
    /// List source and test files that lead to no requirement
    Untraced(UntracedArgs),
    /// Show where the edge cases of a feature stand: covered by a scenario and
    /// its tests, missing, unresolved, dismissed or not applicable
    Edges(EdgesArgs),
    /// Show the outcomes in a feature's scenarios.md with their evidence
    Scenarios(ScenariosArgs),
}

#[derive(Debug, Args)]
#[command(group = ArgGroup::new("target").required(true))]
#[command(group = ArgGroup::new("direction").multiple(true))]
pub struct QueryArgs {
    /// ID, such as auth/fr-001 or dsn:auth/fr-001, or the name of a feature
    #[arg(value_name = "ID|FEATURE", group = "target")]
    pub name: Option<String>,
    /// Feature to show (group, directory name or path)
    #[arg(long, value_name = "FEATURE", group = "target")]
    pub feature: Option<String>,
    /// Show the requirements that a file is for
    #[arg(long, value_name = "FILE", group = "target")]
    pub file: Option<PathBuf>,
    /// Follow the references to what the requirements rely on
    #[arg(long, group = "direction")]
    pub upstream: bool,
    /// Follow the references back to what relies on the requirements
    #[arg(long, group = "direction")]
    pub downstream: bool,
    /// How many dependencies to follow [default: all]
    #[arg(long, value_name = "N", requires = "direction", value_parser = depth)]
    pub depth: Option<usize>,
    /// Print the result of --upstream or --downstream as a Mermaid flowchart
    #[arg(long, requires = "direction", conflicts_with = "json")]
    pub mermaid: bool,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
}

impl QueryArgs {
    /// clap makes sure that there is exactly one.
    pub fn target(&self) -> Target {
        if let Some(name) = &self.name {
            Target::Name(name.clone())
        } else if let Some(feature) = &self.feature {
            Target::Feature(feature.clone())
        } else {
            Target::File(self.file.clone().unwrap_or_default())
        }
    }
}

#[derive(Debug, Args)]
#[command(group = ArgGroup::new("change").required(true))]
pub struct ImpactArgs {
    /// Requirement that is going to change, such as auth/fr-001; can be
    /// repeated
    #[arg(long = "requirement", value_name = "ID", group = "change")]
    pub requirements: Vec<String>,
    /// File that is going to change; can be repeated
    #[arg(long = "file", value_name = "FILE", group = "change")]
    pub files: Vec<PathBuf>,
    /// Everything that changed in the working tree, uncommitted and untracked
    /// files included, since the merge base of HEAD and this revision
    #[arg(long, value_name = "REVISION", group = "change")]
    pub base: Option<String>,
    /// How many dependencies to follow [default: all]
    #[arg(long, value_name = "N", value_parser = depth)]
    pub depth: Option<usize>,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct MatrixArgs {
    /// Show one feature only (group, directory name or path)
    #[arg(long, value_name = "FEATURE")]
    pub feature: Option<String>,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
    /// Also write the matrix as a standalone HTML file
    #[arg(long, value_name = "FILE")]
    pub html_report: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct UntracedArgs {
    /// Look at this file or directory only; can be repeated
    #[arg(long = "path", value_name = "PATH")]
    pub paths: Vec<PathBuf>,
    /// Report only new files, and files that lost their last link, in the
    /// working tree since the merge base of HEAD and this revision
    #[arg(long, value_name = "REVISION")]
    pub base: Option<String>,
    /// Exit with 1 if there is such a file [default: untraced.strict in
    /// specknit.toml, or else false]
    #[arg(long)]
    pub strict: bool,
    /// Also name the files that flashtrace cannot read
    #[arg(long)]
    pub include_unsupported: bool,
    /// Also name the ignored files and directories, with the reason
    #[arg(long)]
    pub show_ignored: bool,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
    #[command(flatten)]
    pub publish: PublishArgs,
}

/// At least one step.
fn depth(text: &str) -> Result<usize, String> {
    match text.parse() {
        Ok(0) => Err("the smallest depth is 1".to_string()),
        Ok(depth) => Ok(depth),
        Err(error) => Err(format!("{error}")),
    }
}

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct ScenariosArgs {
    #[command(subcommand)]
    pub command: Option<ScenariosCommand>,
    #[command(flatten)]
    pub view: FeatureArgs,
}

#[derive(Debug, Subcommand)]
pub enum ScenariosCommand {
    /// Check prerequisites and create the file from its template
    Setup(FeatureArgs),
    /// Record that you read the tests of a scenario and that they check its
    /// outcome. Shows them and asks on the terminal. For people, not for agents
    Approve(ReviewArgs),
}

#[derive(Debug, Args)]
pub struct ReviewArgs {
    #[command(flatten)]
    pub feature: FeatureArgs,
    /// ID or exact name of the scenario
    #[arg(long, value_name = "NAME")]
    pub scenario: String,
    /// Only show what the review would be about, and record nothing
    #[arg(long)]
    pub preview: bool,
}

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct EdgesArgs {
    #[command(subcommand)]
    pub command: Option<SetupCommand>,
    #[command(flatten)]
    pub view: FeatureArgs,
    /// Show one requirement only, such as withdrawals/fr-001. It also selects
    /// the feature
    #[arg(long, value_name = "ID", conflicts_with = "feature")]
    pub requirement: Option<String>,
}

#[derive(Debug, Args)]
pub struct BaseArgs {
    /// Compare the working tree, uncommitted and untracked files included,
    /// with the merge base of HEAD and this revision
    #[arg(long, value_name = "REVISION", default_value = "origin/main")]
    pub base: String,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct CheckArgs {
    #[command(flatten)]
    pub json: JsonArgs,
    #[command(flatten)]
    pub approvals: TrustedBaseArgs,
}

#[derive(Debug, Args)]
pub struct TrustedBaseArgs {
    /// Also enforce the approvals that specknit.toml of this revision demands,
    /// and fail if they were changed or a protected file was deleted since
    #[arg(long, value_name = "REVISION")]
    pub trusted_base: Option<String>,
}

#[derive(Debug, Args)]
pub struct ApproveArgs {
    /// Files to approve
    #[arg(required = true, value_name = "FILE")]
    pub files: Vec<PathBuf>,
    /// Minisign secret key, which has to be outside of the repository
    /// [default: the key in $MINISIGN_CONFIG_DIR or ~/.minisign]
    #[arg(long, value_name = "FILE")]
    pub secret_key: Option<PathBuf>,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct JsonArgs {
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct PublishArgs {
    /// Append to the run summary and the step outputs of GitHub Actions
    /// ($GITHUB_STEP_SUMMARY, $GITHUB_OUTPUT)
    #[arg(long)]
    pub github_actions: bool,
    /// Do not report to GitHub Actions, even if specknit.toml enables it
    #[arg(long, conflicts_with = "github_actions")]
    pub no_github_actions: bool,
    /// Also write the full report as a standalone HTML file
    #[arg(long, value_name = "FILE")]
    pub html_report: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct LintArgs {
    #[command(flatten)]
    pub json: JsonArgs,
    #[command(flatten)]
    pub publish: PublishArgs,
}

#[derive(Debug, Args)]
pub struct InitArgs {
    /// Project directory, created if missing
    #[arg(default_value = ".")]
    pub dir: PathBuf,
    /// Agent to install skills for
    #[arg(long, default_value = "claude")]
    pub agent: String,
    /// Overwrite files that were edited by hand
    #[arg(long)]
    pub force: bool,
    /// Also put a marked block into CLAUDE.md that imports the constitution and
    /// asks for a fresh brief. Everything around it stays as it is
    #[arg(long)]
    pub claude_md: bool,
    /// Only list what would be created, updated or kept
    #[arg(long)]
    pub dry_run: bool,
    /// Like --dry-run, and compare the installed files with the bundled ones
    #[arg(long)]
    pub diff: bool,
}

#[derive(Debug, Subcommand)]
pub enum FeatureCommand {
    /// Allocate the number, directory and ID group, and create spec.md
    New(FeatureNewArgs),
    /// Show a feature, its artifacts and the next step
    Status(FeatureArgs),
}

#[derive(Debug, Args)]
pub struct FeatureNewArgs {
    /// What the feature is, in plain words
    #[arg(required = true)]
    pub description: Vec<String>,
    /// Use this short name instead of deriving one from the description
    #[arg(long, value_name = "NAME")]
    pub short_name: Option<String>,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Subcommand)]
pub enum SetupCommand {
    /// Check prerequisites and create the file from its template
    Setup(FeatureArgs),
}

#[derive(Debug, Subcommand)]
pub enum TasksCommand {
    /// Check prerequisites and create the file from its template
    Setup(FeatureArgs),
    /// Show which tasks can start together now, and why the others cannot
    Ready(FeatureArgs),
    /// Preview the groups of tasks that run one after the other
    Waves(FeatureArgs),
    /// Show all tasks and what they wait for
    Graph(TaskGraphArgs),
}

#[derive(Debug, Args)]
pub struct TaskGraphArgs {
    #[command(flatten)]
    pub feature: FeatureArgs,
    /// Print the graph as a Mermaid flowchart
    #[arg(long, conflicts_with = "json")]
    pub mermaid: bool,
}

#[derive(Debug, Args)]
pub struct FeatureArgs {
    /// Feature to use (group, directory name or path) [default: the active one]
    #[arg(long, value_name = "FEATURE")]
    pub feature: Option<String>,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct ContextArgs {
    #[command(flatten)]
    pub feature: FeatureArgs,
    /// Task to work on, such as T012; can be repeated [default: all open tasks]
    #[arg(long = "task", value_name = "ID")]
    pub tasks: Vec<String>,
    /// Export what a change is about, what it can affect and what is not
    /// verified, instead of the context of tasks
    #[arg(long, conflicts_with = "tasks")]
    pub brief: bool,
    #[command(flatten)]
    pub options: BriefArgs,
}

#[derive(Debug, Args)]
#[command(next_help_heading = "Options for --brief")]
pub struct BriefArgs {
    /// Requirement that the brief is about, such as auth/fr-001; can be
    /// repeated
    #[arg(long = "requirement", value_name = "ID", requires = "brief", conflicts_with_all = ["feature", "base"])]
    pub requirements: Vec<String>,
    /// Make the brief about everything that changed in the working tree since
    /// the merge base of HEAD and this revision
    #[arg(
        long,
        value_name = "REVISION",
        requires = "brief",
        conflicts_with = "feature"
    )]
    pub base: Option<String>,
    /// How many dependencies to follow [default: all]
    #[arg(long, value_name = "N", requires = "brief", value_parser = depth)]
    pub depth: Option<usize>,
    /// Longest output. What does not fit is counted
    #[arg(long, value_name = "N", requires = "brief", default_value_t = 30_000)]
    pub max_bytes: usize,
    /// Print Markdown, which is the default
    #[arg(long, requires = "brief", conflicts_with = "json")]
    pub markdown: bool,
}

#[derive(Debug, Args)]
pub struct TraceArgs {
    /// Show one feature only (group, directory name or path); the whole
    /// project is still analyzed
    #[arg(long, value_name = "FEATURE")]
    pub feature: Option<String>,
    /// List every item with its trace edges, not only the defective ones
    #[arg(short, long, conflicts_with = "json")]
    pub verbose: bool,
    /// Print flashtrace's JSON report
    #[arg(long)]
    pub json: bool,
    #[command(flatten)]
    pub publish: PublishArgs,
}

#[derive(Debug, Args)]
pub struct VerifyArgs {
    /// Test runner that wrote the report: nextest, vitest or playwright
    /// [default: nextest]
    #[arg(long, value_name = "NAME")]
    pub runner: Option<String>,
    /// Report of the test run, instead of those in specknit.toml
    /// [default for nextest: target/nextest/default/junit.xml]
    #[arg(long, value_name = "FILE")]
    pub results: Option<PathBuf>,
    /// Workspace that the report is about [default: the root of the project]
    #[arg(long, value_name = "DIR")]
    pub root: Option<PathBuf>,
    /// Also show whether each Rust test executed the code that is linked to its
    /// requirement, from the coverage in this directory
    #[arg(long, value_name = "DIR")]
    pub evidence: Option<PathBuf>,
    /// Fail if a smaller share of the pairs of a test and a requirement has a
    /// hit in the evidence [default: gaps are only shown]
    #[arg(long, value_name = "PERCENT")]
    pub min_hit_percent: Option<Percent>,
    #[command(flatten)]
    pub approvals: TrustedBaseArgs,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
    #[command(flatten)]
    pub publish: PublishArgs,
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
