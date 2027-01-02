//! What the command line accepts.

use std::path::PathBuf;

use clap::{ArgGroup, Args, Parser, Subcommand};

use crate::auto::Reviewer;
use crate::config::Profile;
use crate::memory::Status;
use crate::query::Target;
use crate::scaffold::init::Setup;
use crate::verify::execution::Percent;

#[derive(Debug, Parser)]
#[command(
    name = "specknit",
    version,
    about,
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
    /// Show where the project stands, its problems and the next steps. Start
    /// here
    Status(StatusArgs),
    /// Show everything about one requirement, with the reasons for its state
    Explain(ExplainArgs),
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
    /// Claim tasks for yourself, so that nobody else starts them. Asks a Git
    /// remote, as the only command that uses the network
    #[command(subcommand)]
    Claim(ClaimCommand),
    /// Keep the record of an implementation loop, for the skill /specknit-auto.
    /// Starts no agents
    #[command(subcommand)]
    Auto(AutoCommand),
    /// Show the technologies in .specify/memory/stack.md with the current state
    /// of their evidence
    Stack(StackArgs),
    /// Create and look up records of architecture decisions
    #[command(subcommand)]
    Adr(AdrCommand),
    /// Catch what flashtrace skips silently, and broken records
    Lint(LintArgs),
    /// Run flashtrace over the whole project
    Trace(TraceArgs),
    /// Check that the tagged tests passed in the last test run
    Verify(VerifyArgs),
    /// Write down which files a test run is about to test. For nextest, which
    /// starts it as a setup script
    Fingerprint(FingerprintArgs),
    /// List the files with the code of each Rust test's requirements, so that
    /// scripts/evidence/ exports the coverage of no others
    CoverageFiles(CoverageFilesArgs),
    /// Decide whether the requirements hold: links, results of tests, scenarios,
    /// edge cases and reviews in one verdict. Runs no tests and changes nothing
    Gate(GateArgs),
    /// Sign files that specknit.toml protects, after you reviewed them. Asks for
    /// the password of your Minisign key
    Approve(ApproveArgs),
    /// Collect what an agent needs to work on tasks of a feature, or with
    /// --brief to start on a change
    Context(ContextArgs),
    /// Tell Claude Code which requirements a file has when it reads or edits the
    /// file.
    /// `specknit init --hooks` sets that up
    #[command(subcommand)]
    Hook(HookCommand),
    /// Show which requirements changed since a Git revision, and what is
    /// linked to them, or review the change itself with accept and reject
    Review(ChangeReviewArgs),
    /// Show how a change weakens or strengthens what is checked
    #[command(subcommand)]
    Policy(PolicyCommand),
    /// Find texts that changed without a new revision, and raise or confirm them
    #[command(subcommand)]
    Revision(RevisionCommand),
    /// Plan a focused test run for the changes since a Git revision, and show
    /// what is left to check. Runs no tests
    Tests(BaseArgs),
    /// Run old tests on new code: what to run where code and test changed
    /// together, and what the results say. Runs no tests
    #[command(subcommand)]
    Replay(ReplayCommand),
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
    /// Start in a project whose code is older than its requirements: how much is
    /// covered, and what is recorded as a gap
    Adoption(AdoptionArgs),
    /// Show where the edge cases of a feature stand: covered by a scenario and
    /// its tests, missing, unresolved, dismissed or not applicable
    Edges(EdgesArgs),
    /// Show the outcomes in a feature's scenarios.md with their evidence
    Scenarios(ScenariosArgs),
    /// Show where the requirements of a studied application come from, what is
    /// approved, and what was looked at. For the skill /specknit-extract
    Extract(ExtractArgs),
    /// Check a reporter for another test runner, and what it writes
    #[command(subcommand)]
    Reporter(ReporterCommand),
    /// Freeze reviewed requirements, and show later what became of them
    #[command(subcommand)]
    Baseline(BaselineCommand),
    /// Hand over a specification without its history, or check one. Writes
    /// documents and nothing else
    Export(ExportArgs),
    /// Compare two running systems by the results of tests that ran against
    /// both. Runs no tests
    Parity(ParityArgs),
}

/// A question to the tests of the base.
#[derive(Debug, Subcommand)]
pub enum ReplayCommand {
    /// Show which tests to run, and which files to bring back from the base
    Plan(BaseArgs),
    /// Say what the results mean for each requirement. Advice, no verdict
    Evaluate {
        /// Directory with the reports in `old-old`, `new-new` and `old-new`: the
        /// version of the tests, and then that of the code
        #[arg(long, value_name = "DIR")]
        results: PathBuf,
        #[command(flatten)]
        base: BaseArgs,
    },
}

/// For authors of reporters.
#[derive(Debug, Subcommand)]
pub enum ReporterCommand {
    /// Check that reports are as schemas/README.md says and belong together
    Validate {
        /// Reports, or directories with them
        #[arg(value_name = "PATH", required = true)]
        reports: Vec<PathBuf>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Compare what a reporter wrote about prescribed tests with what happened
    Conformance {
        /// Directory with a directory for each case, which has its reports
        #[arg(value_name = "DIR", required_unless_present = "list")]
        dir: Option<PathBuf>,
        /// Show the cases and what to run for each
        #[arg(long, conflicts_with = "dir")]
        list: bool,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Args)]
pub struct FingerprintArgs {
    /// ID of the run, as its report will have it [default: that of nextest,
    /// from NEXTEST_RUN_ID]
    #[arg(long, value_name = "ID")]
    pub run_id: Option<String>,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct CoverageFilesArgs {
    /// ID of the run of nextest, as in its report
    #[arg(long, value_name = "ID")]
    pub run_id: String,
    /// Print JSON instead of lines of binary, test, attempt and file with tabs
    /// between them
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct StatusArgs {
    /// Count the texts that changed at the same revision since the merge base
    /// of HEAD and this revision [default: origin/main, if it exists]
    #[arg(long, value_name = "REVISION")]
    pub base: Option<String>,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct ExplainArgs {
    /// Requirement, such as auth/fr-001
    #[arg(value_name = "ID")]
    pub id: String,
    /// Compare with the merge base of HEAD and this revision
    /// [default: origin/main, if it exists]
    #[arg(long, value_name = "REVISION")]
    pub base: Option<String>,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
#[command(group = ArgGroup::new("target").required(true))]
#[command(group = ArgGroup::new("direction").multiple(true))]
pub struct QueryArgs {
    /// ID, such as auth/fr-001 or dsn:auth/fr-001, the name of a feature, or a
    /// decision, such as ADR-0001
    #[arg(value_name = "ID|FEATURE|ADR", group = "target")]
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
#[command(args_conflicts_with_subcommands = true)]
pub struct AdoptionArgs {
    #[command(subcommand)]
    pub command: Option<AdoptionCommand>,
    #[command(flatten)]
    pub json: JsonArgs,
}

#[derive(Debug, Subcommand)]
pub enum AdoptionCommand {
    /// Write what is not covered today to .specify/adoption.json, and later take
    /// out what is covered
    Record {
        /// Also record gaps that are new since the last time
        #[arg(long)]
        accept_new: bool,
        #[command(flatten)]
        json: JsonArgs,
    },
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

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct ExtractArgs {
    #[command(subcommand)]
    pub command: Option<ExtractCommand>,
    #[command(flatten)]
    pub view: JsonArgs,
}

#[derive(Debug, Subcommand)]
pub enum ExtractCommand {
    /// Create the ledger and the inventory in .specify/extraction/, unless they
    /// exist
    Setup(JsonArgs),
}

#[derive(Debug, Subcommand)]
pub enum BaselineCommand {
    /// Store the documents of all features under a name, once
    Create(BaselineArgs),
    /// Show which requirements were preserved, modified, added, removed on
    /// purpose or lost since
    Diff(BaselineArgs),
}

#[derive(Debug, Args)]
pub struct BaselineArgs {
    /// Such as original
    #[arg(value_name = "NAME")]
    pub name: String,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true, subcommand_negates_reqs = true)]
pub struct ExportArgs {
    #[command(subcommand)]
    pub command: Option<ExportCommand>,
    /// Export documents only: no code, tests, plans, tasks or history
    #[arg(long, required = true)]
    pub spec_only: bool,
    /// Directory outside of the repository that does not exist or is empty.
    /// Shows all documents and asks on the terminal. For people, not for agents
    #[arg(long, value_name = "DIR", required_unless_present = "preview")]
    pub out: Option<PathBuf>,
    /// Show what would be exported and what stands in the way, and write nothing
    #[arg(long)]
    pub preview: bool,
    /// Baseline in which nothing may be lost [default: the only one]
    #[arg(long, value_name = "NAME")]
    pub baseline: Option<String>,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Subcommand)]
pub enum ExportCommand {
    /// Check exported documents by themselves. Does not evaluate an
    /// implementation
    Check(ExportCheckArgs),
}

#[derive(Debug, Args)]
pub struct ExportCheckArgs {
    /// Directory with the documents
    #[arg(value_name = "DIR", default_value = ".")]
    pub dir: PathBuf,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct ParityArgs {
    /// The baseline that describes the first system
    #[arg(value_name = "BASELINE")]
    pub baseline: String,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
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

#[derive(Debug, Subcommand)]
pub enum PolicyCommand {
    /// Compare the effective settings, the scenarios and the edge cases with
    /// those of a Git revision
    Diff(BaseArgs),
}

#[derive(Debug, Subcommand)]
pub enum RevisionCommand {
    /// List texts that changed since a Git revision while the revision of the
    /// requirement stayed the same. Fails if there is one
    Check(BaseArgs),
    /// Raise the revision of a requirement in its document, and show the code,
    /// tests and references that have to follow. Changes none of them
    Bump(BumpArgs),
    /// Record that a changed text means the same as before. Shows both and asks
    /// on the terminal. For people, not for agents
    Confirm(ConfirmArgs),
}

#[derive(Debug, Args)]
pub struct BumpArgs {
    /// ID of the requirement, such as auth/fr-001
    pub id: String,
    #[command(flatten)]
    pub json: JsonArgs,
}

#[derive(Debug, Args)]
pub struct ConfirmArgs {
    /// ID of the requirement, such as auth/fr-001
    pub id: String,
    /// Only show both texts, and record nothing
    #[arg(long)]
    pub preview: bool,
    #[command(flatten)]
    pub base: BaseArgs,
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
#[command(args_conflicts_with_subcommands = true)]
pub struct StackArgs {
    #[command(subcommand)]
    pub command: Option<StackCommand>,
    #[command(flatten)]
    pub view: JsonArgs,
}

#[derive(Debug, Subcommand)]
pub enum StackCommand {
    /// Create the document from its template, unless it exists
    Setup(JsonArgs),
}

#[derive(Debug, Subcommand)]
pub enum AdrCommand {
    /// Create the next record as a proposal. A person accepts or rejects it by
    /// changing its status
    New(AdrNewArgs),
    /// Show the records with their status
    List(AdrListArgs),
    /// Show one record
    Show(AdrShowArgs),
}

#[derive(Debug, Args)]
pub struct AdrNewArgs {
    /// What is decided, in a few words
    #[arg(required = true)]
    pub title: Vec<String>,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct AdrListArgs {
    /// Show only records with this status
    #[arg(long, value_enum)]
    pub status: Option<Status>,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct AdrShowArgs {
    /// Such as 0001 or ADR-0001
    #[arg(value_name = "NUMBER")]
    pub number: String,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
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
#[command(args_conflicts_with_subcommands = true)]
pub struct ChangeReviewArgs {
    #[command(subcommand)]
    pub command: Option<ChangeReviewCommand>,
    #[command(flatten)]
    pub view: BaseArgs,
}

#[derive(Debug, Subcommand)]
pub enum ChangeReviewCommand {
    /// Sign that you looked at the committed change and accept it. Uses the SSH key
    /// that signs your commits, and asks a person on the terminal
    Accept(AcceptArgs),
    /// Sign that you looked at the committed change and reject it
    Reject(RejectArgs),
    /// Show who made the change, which files need a review, and which verdicts
    /// count. Fails if a demanded review is missing
    Check(ReviewedArgs),
}

#[derive(Debug, Args)]
pub struct ReviewedArgs {
    /// Protected revision whose settings say who may review what
    #[arg(long, value_name = "REVISION", default_value = "origin/main")]
    pub trusted_base: String,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct AcceptArgs {
    /// What others should know about it
    #[arg(long, value_name = "TEXT")]
    pub reason: Option<String>,
    #[command(flatten)]
    pub verdict: VerdictArgs,
}

#[derive(Debug, Args)]
pub struct RejectArgs {
    /// Why, for the authors
    #[arg(long, value_name = "TEXT")]
    pub reason: String,
    #[command(flatten)]
    pub verdict: VerdictArgs,
}

#[derive(Debug, Args)]
pub struct VerdictArgs {
    /// Only show what the review would be about, and sign nothing
    #[arg(long)]
    pub preview: bool,
    #[command(flatten)]
    pub reviewed: ReviewedArgs,
}

#[derive(Debug, Args)]
pub struct GateArgs {
    /// Evaluate only what changes since this revision can affect, such as
    /// origin/main, and everything if that is not certain
    #[arg(long, value_name = "REVISION")]
    pub base: Option<String>,
    /// Find texts of requirements that changed since this revision without a
    /// new revision of their own, and requirements that were removed without a
    /// record. Everything is still evaluated [default: --base]
    #[arg(long, value_name = "REVISION")]
    pub revision_base: Option<String>,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
    #[command(flatten)]
    pub approvals: TrustedBaseArgs,
    #[command(flatten)]
    pub publish: PublishArgs,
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
    #[command(flatten)]
    pub mode: InitModeArgs,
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
    /// Also add a hook to .claude/settings.json that shows Claude Code the
    /// requirements of a file when it reads or edits the file
    #[arg(long)]
    pub hooks: bool,
    /// Only list what would be created, updated or kept
    #[arg(long)]
    pub dry_run: bool,
    /// Like --dry-run, and compare the installed files with the bundled ones
    #[arg(long)]
    pub diff: bool,
}

/// How much of specknit the project uses. Without one, `init` keeps the mode
/// that was chosen before, or installs everything.
#[derive(Debug, Args)]
#[group(multiple = false)]
pub struct InitModeArgs {
    /// Only what links requirements to code and tests
    #[arg(long, help_heading = "Modes")]
    pub minimal: bool,
    /// Also what the tests and the gate need, with the policy "standard"
    #[arg(long, help_heading = "Modes")]
    pub standard: bool,
    /// Everything, with the policy "strict": edge cases and reviews, too
    #[arg(long, help_heading = "Modes")]
    pub strict: bool,
    /// For a project whose code was there before its requirements
    #[arg(long, help_heading = "Modes")]
    pub existing: bool,
}

impl InitModeArgs {
    // [impl:init-modes/fr-001#1]
    pub fn setup(&self) -> Option<Setup> {
        let modes = [
            (self.minimal, Setup::Minimal),
            (self.standard, Setup::Standard),
            (self.strict, Setup::Strict),
            (self.existing, Setup::Existing),
        ];
        let mut chosen = modes.into_iter().filter(|(is_chosen, _)| *is_chosen);
        chosen.next().map(|(_, setup)| setup)
    }
}

#[derive(Debug, Subcommand)]
pub enum HookCommand {
    /// Answer the event `PreToolUse` of Claude Code, which is on the standard
    /// input
    PreToolUse(JsonArgs),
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
    Ready(ScheduleArgs),
    /// Preview the groups of tasks that run one after the other
    Waves(ScheduleArgs),
    /// Show all tasks and what they wait for
    Graph(TaskGraphArgs),
}

#[derive(Debug, Subcommand)]
pub enum ClaimCommand {
    /// Claim tasks that are ready on the main branch of the remote
    Take(ClaimTakeArgs),
    /// Give claims back
    Release(ClaimReleaseArgs),
    /// Claim a task that somebody has, whose claim ends with it
    Takeover(ClaimTakeoverArgs),
    /// Accept what changed on the main branch since the claim, after you read it
    Renew(ClaimRenewArgs),
    /// Add files to a claim that the task needs and does not name
    Widen(ClaimWidenArgs),
    /// Show who works on which task, and which claims are stale
    List(ClaimListArgs),
    /// Compare a change with the claims of who made it
    Check(ClaimCheckArgs),
    /// Hand the commit of HEAD over to somebody who checks and integrates it
    Submit(ClaimSubmitArgs),
    /// Take work back that was handed over
    Withdraw(ClaimWithdrawArgs),
    /// Judge the commit of HEAD with the gate, and move the main branch to it
    /// together with the verdict
    Finish(ClaimFinishArgs),
    /// Try which level of enforcement the remote really has
    Doctor(ClaimDoctorArgs),
    /// Find what got to the main branch without a verdict
    Audit(ClaimAuditArgs),
    /// Refuse pushes to a bare repository that come without a verdict. For its hooks
    /// `pre-receive` and `reference-transaction`
    Hook(ClaimHookArgs),
}

#[derive(Debug, Args)]
pub struct ClaimSubmitArgs {
    /// The IDs of the claims, not of the tasks
    #[arg(required = true, value_name = "CLAIM")]
    pub claims: Vec<String>,
    #[command(flatten)]
    pub change: ClaimChangeArgs,
}

#[derive(Debug, Args)]
pub struct ClaimWithdrawArgs {
    /// The IDs of the claims, not of the tasks
    #[arg(required = true, value_name = "CLAIM")]
    pub claims: Vec<String>,
    /// Why, for others to see. Required if the claims are not yours
    #[arg(long)]
    pub reason: Option<String>,
    #[command(flatten)]
    pub change: ClaimChangeArgs,
}

#[derive(Debug, Args)]
pub struct ClaimFinishArgs {
    /// The IDs of the claims, not of the tasks
    #[arg(
        value_name = "CLAIM",
        required_unless_present = "without_claim",
        conflicts_with = "without_claim"
    )]
    pub claims: Vec<String>,
    /// Integrate a change that is about no task, such as a new specification, and say
    /// why
    #[arg(long, value_name = "REASON")]
    pub without_claim: Option<String>,
    /// The main branch has HEAD already, because somebody merged it in another way.
    /// Add only the verdict
    #[arg(long)]
    pub merged: bool,
    /// With --merged: the commit before the work [default: the first parent of HEAD]
    #[arg(long, value_name = "COMMIT", requires = "merged")]
    pub from: Option<String>,
    #[command(flatten)]
    pub change: ClaimChangeArgs,
}

#[derive(Debug, Args)]
pub struct ClaimDoctorArgs {
    #[command(flatten)]
    pub remote: ClaimRemoteArgs,
}

#[derive(Debug, Args)]
pub struct ClaimAuditArgs {
    /// Look only at what came after this commit [default: the one on which the first
    /// task was claimed]
    #[arg(long, value_name = "COMMIT")]
    pub since: Option<String>,
    #[command(flatten)]
    pub remote: ClaimRemoteArgs,
}

#[derive(Debug, Args)]
pub struct ClaimHookArgs {
    /// The name of the hook, `pre-receive` or `reference-transaction`
    pub name: String,
    /// What Git passes to `reference-transaction`
    pub state: Option<String>,
    /// The branch to guard [default: the one that the repository names]
    #[arg(long, value_name = "NAME")]
    pub branch: Option<String>,
    /// Where `specknit.toml` is in the repository [default: its root]
    #[arg(long, value_name = "DIR", default_value = "")]
    pub project: String,
}

#[derive(Debug, Args)]
pub struct ClaimTakeArgs {
    /// Tasks as GROUP/TASK, such as login/T001
    #[arg(required = true, value_name = "TASK")]
    pub tasks: Vec<String>,
    /// Claim nothing if one of the tasks cannot be claimed
    #[arg(long)]
    pub all_or_nothing: bool,
    #[command(flatten)]
    pub change: ClaimChangeArgs,
}

#[derive(Debug, Args)]
pub struct ClaimReleaseArgs {
    /// The IDs of the claims, not of the tasks
    #[arg(required = true, value_name = "CLAIM")]
    pub claims: Vec<String>,
    #[command(flatten)]
    pub change: ClaimChangeArgs,
}

#[derive(Debug, Args)]
pub struct ClaimTakeoverArgs {
    /// The task as GROUP/TASK, such as login/T001
    pub task: String,
    /// Why, for the one who had it
    #[arg(long)]
    pub reason: String,
    #[command(flatten)]
    pub change: ClaimChangeArgs,
}

#[derive(Debug, Args)]
pub struct ClaimRenewArgs {
    /// The IDs of the claims, not of the tasks
    #[arg(required = true, value_name = "CLAIM")]
    pub claims: Vec<String>,
    #[command(flatten)]
    pub change: ClaimChangeArgs,
}

#[derive(Debug, Args)]
pub struct ClaimWidenArgs {
    /// The ID of the claim, not of the task
    pub claim: String,
    /// A file or directory from the root of the repository. Can be repeated
    #[arg(long = "path", required = true, value_name = "PATH")]
    pub paths: Vec<String>,
    /// Why the task needs it, for others to see
    #[arg(long)]
    pub reason: String,
    #[command(flatten)]
    pub change: ClaimChangeArgs,
}

#[derive(Debug, Args)]
pub struct ClaimCheckArgs {
    /// The IDs of the claims that the change is for. Without them, the command cannot
    /// notice that your claim was taken over by another agent of yours [default: your
    /// claims that the change is about]
    #[arg(value_name = "CLAIM")]
    pub claims: Vec<String>,
    /// Check what is committed, and take the owner from the commits. For CI
    #[arg(long)]
    pub commits: bool,
    #[command(flatten)]
    pub remote: ClaimRemoteArgs,
}

/// Of the commands that write to the ledger.
#[derive(Debug, Args)]
pub struct ClaimChangeArgs {
    #[command(flatten)]
    pub remote: ClaimRemoteArgs,
    /// A name for this request. If the answer was lost, repeat the command with
    /// the same one [default: a new one]
    #[arg(long, value_name = "ID")]
    pub request: Option<String>,
    /// The program that works for you, for others to see
    #[arg(long, value_name = "NAME")]
    pub worker: Option<String>,
    /// Its session, for others to see
    #[arg(long, value_name = "NAME")]
    pub session: Option<String>,
    /// How long to try again while others are faster
    #[arg(long, value_name = "SECONDS", default_value_t = 60)]
    pub wait: u64,
}

#[derive(Debug, Args)]
pub struct ClaimRemoteArgs {
    /// The Git remote with the ledger
    #[arg(long, value_name = "NAME", default_value = "origin")]
    pub remote: String,
    /// The main branch of the remote [default: the one that the remote names]
    #[arg(long, value_name = "NAME", visible_alias = "base")]
    pub branch: Option<String>,
    /// Print JSON instead of text
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct ClaimListArgs {
    /// Also show claims that ended
    #[arg(long)]
    pub all: bool,
    #[command(flatten)]
    pub remote: ClaimRemoteArgs,
}

#[derive(Debug, Subcommand)]
pub enum AutoCommand {
    /// Check that the feature is ready, and begin a run
    Start(AutoStartArgs),
    /// Go on with a run in a new session, which replaces the former one
    Resume(AutoResumeArgs),
    /// Show the next step and everything that happened. Changes nothing
    Status(FeatureArgs),
    /// Start an attempt at tasks that `status` offers
    Begin(AutoBeginArgs),
    /// Show what a running task has changed. Changes nothing
    Inspect(AutoInspectArgs),
    /// Let a running task change a file that it does not name
    Widen(AutoWidenArgs),
    /// Declare that the user changed a file during the run
    Keep(AutoKeepArgs),
    /// Accept a task after its checks and its review, and check its box
    Pass(AutoPassArgs),
    /// Record a failed or rejected attempt
    Fail(AutoFailArgs),
    /// Open a task that is done, because it needs another look
    Reopen(AutoReopenArgs),
    /// Record a round of convergence, after its tasks were appended
    Converge(AutoConvergeArgs),
    /// Check the whole project, and complete the run
    Finish(AutoFinishArgs),
}

#[derive(Debug, Args)]
pub struct AutoStartArgs {
    #[command(flatten)]
    pub feature: FeatureArgs,
    /// Tasks at a time [default: 3]
    #[arg(long, value_name = "N", value_parser = limit)]
    pub max_parallel: Option<usize>,
    /// Failed attempts for each task [default: 3]
    #[arg(long, value_name = "N", value_parser = limit)]
    pub max_attempts: Option<usize>,
    /// Rounds of convergence [default: 3]
    #[arg(long, value_name = "N", value_parser = limit)]
    pub max_rounds: Option<usize>,
    /// Go on with open checklist items, if the user agreed
    #[arg(long)]
    pub accept_checklists: bool,
    /// Give up an unfinished run of this feature
    #[arg(long)]
    pub discard: bool,
}

#[derive(Debug, Args)]
pub struct AutoResumeArgs {
    #[command(flatten)]
    pub feature: FeatureArgs,
    /// Tasks at a time [default: as before]
    #[arg(long, value_name = "N", value_parser = limit)]
    pub max_parallel: Option<usize>,
    /// Failed attempts for each task [default: as before]
    #[arg(long, value_name = "N", value_parser = limit)]
    pub max_attempts: Option<usize>,
    /// Rounds of convergence [default: as before]
    #[arg(long, value_name = "N", value_parser = limit)]
    pub max_rounds: Option<usize>,
    /// Go on with open checklist items, if the user agreed
    #[arg(long)]
    pub accept_checklists: bool,
    /// Try a task again that was set aside, if the user agreed; can be repeated
    #[arg(long, value_name = "ID")]
    pub retry: Vec<String>,
    /// Take a checked box as done, if the user said so; can be repeated
    #[arg(long, value_name = "ID")]
    pub confirm: Vec<String>,
}

/// A number from 1.
fn limit(text: &str) -> Result<usize, String> {
    match text.parse() {
        Ok(0) => Err("it has to be at least 1".to_string()),
        Ok(number) => Ok(number),
        Err(error) => Err(format!("{error}")),
    }
}

/// Who changes a run.
#[derive(Debug, Args)]
pub struct ControllerArgs {
    #[command(flatten)]
    pub feature: FeatureArgs,
    /// The number that `start` or `resume` gave
    #[arg(long, value_name = "N")]
    pub controller: u32,
}

#[derive(Debug, Args)]
pub struct AutoBeginArgs {
    /// Such as T012
    #[arg(required = true, value_name = "TASK")]
    pub tasks: Vec<String>,
    #[command(flatten)]
    pub by: ControllerArgs,
}

#[derive(Debug, Args)]
pub struct AutoInspectArgs {
    /// Such as T012
    #[arg(value_name = "TASK")]
    pub task: String,
    #[command(flatten)]
    pub feature: FeatureArgs,
    /// Also show the difference, without what was there before the task
    #[arg(long)]
    pub diff: bool,
}

#[derive(Debug, Args)]
pub struct AutoWidenArgs {
    /// Such as T012
    #[arg(value_name = "TASK")]
    pub task: String,
    /// From the root of the project
    #[arg(long, value_name = "FILE")]
    pub path: String,
    /// Why the task needs it
    #[arg(long, value_name = "TEXT")]
    pub reason: String,
    #[command(flatten)]
    pub by: ControllerArgs,
}

#[derive(Debug, Args)]
pub struct AutoKeepArgs {
    /// From the root of the project
    #[arg(value_name = "FILE")]
    pub path: String,
    #[command(flatten)]
    pub by: ControllerArgs,
}

#[derive(Debug, Args)]
#[command(group = ArgGroup::new("before").required(true))]
pub struct AutoPassArgs {
    /// Such as T012
    #[arg(value_name = "TASK")]
    pub task: String,
    /// A check with its result; can be repeated
    #[arg(long = "check", value_name = "TEXT", required = true)]
    pub checks: Vec<String>,
    /// The test that failed before the change, and how
    #[arg(long, value_name = "TEXT", group = "before")]
    pub failing_test: Option<String>,
    /// Why no test failed before the change
    #[arg(long, value_name = "REASON", group = "before")]
    pub no_failing_test: Option<String>,
    /// What the review said
    #[arg(long, value_name = "TEXT")]
    pub review: String,
    /// Who reviewed
    #[arg(long, value_enum)]
    pub reviewer: Reviewer,
    #[command(flatten)]
    pub by: ControllerArgs,
}

#[derive(Debug, Args)]
pub struct AutoFailArgs {
    /// Such as T012
    #[arg(value_name = "TASK")]
    pub task: String,
    /// What was wrong
    #[arg(long, value_name = "TEXT")]
    pub reason: String,
    /// What shows it, such as the output of a test or a finding with its place
    #[arg(long, value_name = "TEXT")]
    pub evidence: String,
    #[command(flatten)]
    pub by: ControllerArgs,
}

#[derive(Debug, Args)]
pub struct AutoReopenArgs {
    /// Such as T012
    #[arg(value_name = "TASK")]
    pub task: String,
    /// Why it needs another look
    #[arg(long, value_name = "TEXT")]
    pub reason: String,
    #[command(flatten)]
    pub by: ControllerArgs,
}

#[derive(Debug, Args)]
pub struct AutoConvergeArgs {
    /// Something that only the user can answer; can be repeated
    #[arg(long = "question", value_name = "TEXT")]
    pub questions: Vec<String>,
    #[command(flatten)]
    pub by: ControllerArgs,
}

#[derive(Debug, Args)]
pub struct AutoFinishArgs {
    /// The command of the full test suite with its result; can be repeated
    #[arg(long, value_name = "TEXT", required = true)]
    pub tests: Vec<String>,
    #[command(flatten)]
    pub by: ControllerArgs,
}

#[derive(Debug, Args)]
pub struct TaskGraphArgs {
    #[command(flatten)]
    pub feature: FeatureArgs,
    /// Print the graph as a Mermaid flowchart
    #[arg(long, conflicts_with = "json")]
    pub mermaid: bool,
    /// The remote whose ledger of claims counts, as the last `specknit claim` has
    /// seen it. Asks nobody
    #[arg(long, value_name = "NAME", default_value = "origin")]
    pub remote: String,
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
pub struct ScheduleArgs {
    #[command(flatten)]
    pub feature: FeatureArgs,
    /// Plan the tasks of all features together
    #[arg(long, conflicts_with = "feature")]
    pub all: bool,
    /// The remote whose ledger of claims counts, as the last `specknit claim` has
    /// seen it. Asks nobody
    #[arg(long, value_name = "NAME", default_value = "origin")]
    pub remote: String,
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
    /// Check only one of the reports in specknit.toml: that of this runner,
    /// nextest or specknit. Without reports there, the format to read [default
    /// with one of these options: nextest]
    #[arg(long, value_name = "NAME")]
    pub runner: Option<String>,
    /// Check only the report of this source, for the runner specknit
    #[arg(long, value_name = "NAME")]
    pub source: Option<String>,
    /// Report of the test run, or a directory of specknit's reporters: one of
    /// those in specknit.toml, or another place of the only one that fits the
    /// other options [default for nextest: target/nextest/default/junit.xml,
    /// for specknit: .specknit/results]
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
