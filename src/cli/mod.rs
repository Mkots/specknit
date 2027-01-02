//! Command line: from the arguments of a process to its exit code.
//!
//! [`run_with`] finds the project, loads the settings and calls the command.
//! The arguments are in `args`, what the commands are for in `areas`, and how
//! options override settings in `overrides`.

pub mod areas;
mod args;
mod auto;
mod change_review;
mod claim;
mod overrides;

use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;

use clap::FromArgMatches;

pub use args::Cli;
use args::{
    AdoptionCommand, AdrCommand, BaselineCommand, Command, ExportCommand, ExtractCommand,
    FeatureCommand, HookCommand, PolicyCommand, ReplayCommand, ReporterCommand, RevisionCommand,
    ScenariosCommand, ScheduleArgs, SetupCommand, StackCommand, TasksCommand,
};

use crate::claim as claims;
use crate::codeowners::Codeowners;
use crate::config::{self, Config, configured_evidence, configured_inputs, review_settings};
use crate::context::brief;
use crate::error::{Error, Outcome, Result};
use crate::output::{Printed, Report, emit, print, print_line, print_message};
use crate::project::Project;
use crate::publish::{Destinations, publish};
use crate::runners::{RUNNERS, Registry};
use crate::scaffold::init;
use crate::snapshot::Snapshot;
use crate::verify::fingerprint;
use crate::{
    adoption, approval, baseline, check, context, edges, export, extract, feature, gate, hook,
    impact, lint, matrix, memory, parity, policy_diff, query, replay, reporter, review, revision,
    scenarios, status,
    task_graph::{self, Header},
    test_plan, trace, untraced, verify,
};

/// Run the command of this process.
pub fn run() -> ExitCode {
    let result = std::env::current_dir()
        .map_err(Error::io("resolve", Path::new(".")))
        .and_then(|cwd| run_with(std::env::args_os(), &cwd, RUNNERS));
    match result {
        Ok(outcome) => outcome.into(),
        Err(error) => {
            print_message("error", &error);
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
    let matches = areas::command().get_matches_from(args);
    let Cli { profile, command } =
        Cli::from_arg_matches(&matches).unwrap_or_else(|error| error.exit());
    match command {
        Command::Status(args) => {
            let project = Project::find_or_at(cwd);
            let config = Config::load(&project, profile, runners)?;
            let inputs = configured_inputs(&project, &config, runners)?;
            let base = args.base.as_deref();
            let snapshot = Snapshot::new(&project, runners, &inputs, &config.scenarios.inputs);
            let request = status_request(&snapshot, cwd, &config, base);
            emit(&status::status(&request)?, args.json)
        }
        Command::Explain(args) => {
            let project = Project::find_or_at(cwd);
            let config = Config::load(&project, profile, runners)?;
            let inputs = configured_inputs(&project, &config, runners)?;
            let base = args.base.as_deref();
            let snapshot = Snapshot::new(&project, runners, &inputs, &config.scenarios.inputs);
            let request = status_request(&snapshot, cwd, &config, base);
            emit(&status::explain(&request, &args.id)?, args.json)
        }
        Command::Init(args) => {
            let options = init::Options {
                agent: args.agent,
                force: args.force,
                claude_md: args.claude_md,
                hooks: args.hooks,
                setup: args.mode.setup(),
                mode: if args.dry_run || args.diff {
                    init::Mode::Preview { diff: args.diff }
                } else {
                    init::Mode::Write
                },
            };
            emit(&init::init(&cwd.join(args.dir), &options)?, false)
        }
        Command::Check(args) => {
            let project = Project::find_or_at(cwd);
            let config = Config::load(&project, profile, runners)?;
            let base = args.approvals.trusted_base.as_deref().map(config::trusted);
            let policy = config.approvals.as_ref();
            let approvals = approval::check(&project, cwd, policy, base)?;
            let report = check::check(&project, config, approvals)?;
            emit(&report, args.json.json)
        }
        Command::Approve(args) => {
            let project = Project::find_or_at(cwd);
            let config = Config::load(&project, profile, runners)?;
            let policy = config.approvals.as_ref();
            let files: Vec<_> = args.files.iter().map(|file| cwd.join(file)).collect();
            let key = match args.secret_key {
                Some(key) => cwd.join(key),
                None => approval::default_secret_key()?,
            };
            let ask = approval::ask_password;
            emit(
                &approval::approve(&project, policy, &files, &key, ask)?,
                args.json,
            )
        }
        Command::Feature(FeatureCommand::New(args)) => {
            let project = Project::require(cwd)?;
            let description = args.description.join(" ");
            let report = feature::new(&project, &description, args.short_name.as_deref())?;
            emit(&report, args.json)
        }
        Command::Feature(FeatureCommand::Status(args)) => {
            let project = Project::require(cwd)?;
            emit(
                &feature::status(&project, args.feature.as_deref())?,
                args.json,
            )
        }
        Command::Plan(SetupCommand::Setup(args)) => {
            let project = Project::require(cwd)?;
            emit(
                &feature::plan_setup(&project, args.feature.as_deref())?,
                args.json,
            )
        }
        Command::Tasks(TasksCommand::Ready(args)) => {
            let project = Project::require(cwd)?;
            let ScheduleArgs {
                feature,
                all,
                remote,
            } = args;
            if all {
                return claim::ready(&project, &remote, feature.json);
            }
            let plan = claims::plan(&project, feature.feature.as_deref(), &remote)?;
            emit(&plan.ready(), feature.json)
        }
        Command::Tasks(TasksCommand::Waves(args)) => {
            let project = Project::require(cwd)?;
            let ScheduleArgs {
                feature,
                all,
                remote,
            } = args;
            if all {
                let (plan, _) = claims::plan_all(&project, &remote)?;
                return emit(&plan.waves(), feature.json);
            }
            let plan = claims::plan(&project, feature.feature.as_deref(), &remote)?;
            emit(&plan.waves(), feature.json)
        }
        Command::Tasks(TasksCommand::Graph(args)) => {
            let project = Project::require(cwd)?;
            let feature = args.feature.feature.as_deref();
            let plan = claims::plan(&project, feature, &args.remote)?;
            let report = plan.graph();
            if args.mermaid {
                // the diagram has no place for them
                for (kind, message) in report.head.messages() {
                    print_message(kind, &message);
                }
                print_line(&task_graph::diagram(&report))?;
                return Ok(report.outcome());
            }
            emit(&report, args.feature.json)
        }
        Command::Tasks(TasksCommand::Setup(args)) => {
            let project = Project::require(cwd)?;
            emit(
                &feature::tasks_setup(&project, args.feature.as_deref())?,
                args.json,
            )
        }
        Command::Claim(command) => claim::run(command, cwd, runners),
        Command::Auto(command) => {
            let project = Project::require(cwd)?;
            let config = Config::load(&project, profile, runners)?;
            auto::run(command, project, config, runners)
        }
        Command::Stack(args) => {
            let project = Project::require(cwd)?;
            match args.command {
                Some(StackCommand::Setup(args)) => {
                    emit(&memory::stack::setup(&project)?, args.json)
                }
                None => emit(&memory::stack::show(&project)?, args.view.json),
            }
        }
        Command::Adr(AdrCommand::New(args)) => {
            let project = Project::require(cwd)?;
            emit(&memory::new(&project, &args.title.join(" "))?, args.json)
        }
        Command::Adr(AdrCommand::List(args)) => {
            let project = Project::require(cwd)?;
            emit(&memory::list(&project, args.status)?, args.json)
        }
        Command::Adr(AdrCommand::Show(args)) => {
            let project = Project::require(cwd)?;
            emit(&memory::show(&project, &args.number)?, args.json)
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
                trace::run(&Snapshot::of(&project), cwd, &options, owners.as_ref())
            })
        }
        Command::Context(args) => {
            let project = Project::require(cwd)?;
            if args.brief {
                let config = Config::load(&project, profile, runners)?;
                let inputs = configured_inputs(&project, &config, runners)?;
                let options = args.options;
                let subject = match options.base {
                    Some(base) => brief::About::Since(base),
                    None if options.requirements.is_empty() => {
                        brief::About::Feature(args.feature.feature)
                    }
                    None => brief::About::Requirements(options.requirements),
                };
                let policy = config.approvals.as_ref();
                let brief = brief::brief(
                    &Snapshot::new(&project, runners, &inputs, &config.scenarios.inputs),
                    &subject,
                    options.depth,
                    policy,
                    &config.impact,
                )?;
                let json = args.feature.json;
                return emit(&brief.within(options.max_bytes, json)?, json);
            }
            let feature = args.feature.feature.as_deref();
            let report = context::context(&project, feature, &args.tasks)?;
            emit(&report, args.feature.json)
        }
        Command::Hook(HookCommand::PreToolUse(args)) => {
            emit(&hook::pre_tool_use(&hook::input()?, cwd)?, args.json)
        }
        Command::Review(args) => {
            let project = Project::find_or_at(cwd);
            if let Some(command) = args.command {
                return change_review::run(command, &project, cwd);
            }
            let args = args.view;
            let config = Config::load(&project, profile, runners)?;
            let owners = codeowners(&project, &config);
            let report = review::review(&Snapshot::of(&project), &args.base)?;
            emit(&report.with_owners(&project, owners.as_ref()), args.json)
        }
        Command::Policy(PolicyCommand::Diff(args)) => {
            let project = Project::find_or_at(cwd);
            emit(&policy_diff::diff(&project, cwd, &args.base)?, args.json)
        }
        Command::Revision(command) => {
            let project = Project::find_or_at(cwd);
            match command {
                RevisionCommand::Check(args) => emit(
                    &revision::check(&Snapshot::of(&project), &args.base)?,
                    args.json,
                ),
                RevisionCommand::Bump(args) => {
                    emit(&revision::bump(&project, &args.id)?, args.json.json)
                }
                RevisionCommand::Confirm(args) => {
                    let json = args.base.json;
                    let preview =
                        revision::preview(&Snapshot::of(&project), &args.base.base, &args.id)?;
                    if args.preview {
                        return emit(&preview, json);
                    }
                    revision::confirm(&preview)?;
                    emit(&revision::record(&project, &preview)?, json)
                }
            }
        }
        Command::Tests(args) => {
            let project = Project::find_or_at(cwd);
            let config = Config::load(&project, profile, runners)?;
            let inputs = configured_inputs(&project, &config, runners)?;
            let report = test_plan::plan(
                &Snapshot::new(&project, runners, &inputs, &config.scenarios.inputs),
                &args.base,
                &config,
            )?;
            emit(&report, args.json)
        }
        Command::Replay(command) => {
            let project = Project::find_or_at(cwd);
            let config = Config::load(&project, profile, runners)?;
            let snapshot = Snapshot::of(&project).declaring(&config.scenarios.inputs);
            match command {
                ReplayCommand::Plan(args) => emit(&replay::plan(&snapshot, &args.base)?, args.json),
                ReplayCommand::Evaluate { results, base } => emit(
                    &replay::evaluate(&snapshot, &base.base, &cwd.join(results))?,
                    base.json,
                ),
            }
        }
        Command::Query(args) => {
            let project = Project::find_or_at(cwd);
            let options = query::Options {
                upstream: args.upstream,
                downstream: args.downstream,
                depth: args.depth,
            };
            let report = query::query(&Snapshot::of(&project), cwd, &args.target(), options)?;
            if args.mermaid {
                print_line(&query::diagram(&report))?;
                return Ok(Outcome::Clean);
            }
            emit(&report, args.json)
        }
        Command::Impact(args) => {
            let project = Project::find_or_at(cwd);
            let config = Config::load(&project, profile, runners)?;
            let change = match args.base {
                Some(base) => impact::Change::Since(base),
                None if args.files.is_empty() => impact::Change::Requirements(args.requirements),
                None => impact::Change::Files(args.files),
            };
            emit(
                &impact::impact(
                    &Snapshot::of(&project).declaring(&config.scenarios.inputs),
                    cwd,
                    &change,
                    args.depth,
                    &config.impact,
                )?,
                args.json,
            )
        }
        Command::Matrix(args) => {
            let project = Project::find_or_at(cwd);
            let destinations = Destinations {
                html: args.html_report.map(|path| cwd.join(path)),
                ..Destinations::default()
            };
            let result = Config::load(&project, profile, runners).and_then(|config| {
                let inputs = configured_inputs(&project, &config, runners)?;
                let request = gate::Request {
                    snapshot: &Snapshot::new(&project, runners, &inputs, &config.scenarios.inputs),
                    cwd,
                    config: &config,
                    execution: configured_evidence(&project, &config),
                    trusted_base: None,
                    base: None,
                    revision_base: None,
                };
                matrix::matrix(&request, args.feature.as_deref())
            });
            publish(&destinations, printed(result, args.json))
        }
        Command::Edges(args) => {
            let project = Project::require(cwd)?;
            if let Some(SetupCommand::Setup(args)) = args.command {
                let report = feature::edges_setup(&project, args.feature.as_deref())?;
                return emit(&report, args.json);
            }
            let config = Config::load(&project, profile, runners)?;
            let inputs = configured_inputs(&project, &config, runners)?;
            let selection = match args.requirement {
                Some(requirement) => edges::Selection::Requirement(requirement),
                None => edges::Selection::Feature(args.view.feature),
            };
            let report = edges::edges(
                &Snapshot::new(&project, runners, &inputs, &config.scenarios.inputs),
                &selection,
                review_settings(&config),
            )?;
            emit(&report, args.view.json)
        }
        Command::Adoption(args) => {
            let project = Project::require(cwd)?;
            let config = Config::load(&project, profile, runners)?;
            let inputs = configured_inputs(&project, &config, runners)?;
            let request = adoption::Request {
                snapshot: &Snapshot::new(&project, runners, &inputs, &config.scenarios.inputs),
                cwd,
                config: &config,
                execution: configured_evidence(&project, &config),
            };
            match args.command {
                Some(AdoptionCommand::Record { accept_new, json }) => {
                    emit(&adoption::record(&request, accept_new)?, json.json)
                }
                None => emit(&adoption::adoption(&request)?, args.json.json),
            }
        }
        Command::Untraced(args) => {
            let project = Project::find_or_at(cwd);
            let config = Config::load(&project, profile, runners);
            args.publish.publish(cwd, config, |config| {
                let options = untraced::Options {
                    paths: args.paths,
                    base: args.base,
                    strict: args.strict || config.untraced.strict,
                    include_unsupported: args.include_unsupported,
                    show_ignored: args.show_ignored,
                };
                printed(
                    untraced::untraced(&Snapshot::of(&project), cwd, &options),
                    args.json,
                )
            })
        }
        Command::Scenarios(args) => {
            let project = Project::require(cwd)?;
            if let Some(ScenariosCommand::Setup(args)) = args.command {
                let report = feature::scenarios_setup(&project, args.feature.as_deref())?;
                return emit(&report, args.json);
            }
            let config = Config::load(&project, profile, runners)?;
            let inputs = configured_inputs(&project, &config, runners)?;
            let settings = review_settings(&config);
            let snapshot = Snapshot::new(&project, runners, &inputs, &config.scenarios.inputs);
            if let Some(ScenariosCommand::Approve(args)) = args.command {
                let (feature, json) = (args.feature.feature.as_deref(), args.feature.json);
                let name = &args.scenario;
                let preview = scenarios::preview(&snapshot, feature, name, settings)?;
                if args.preview {
                    return emit(&preview, json);
                }
                scenarios::confirm(&preview)?;
                return emit(&scenarios::record(&project, &preview)?, json);
            }
            let feature = args.view.feature.as_deref();
            let report = scenarios::scenarios(&snapshot, feature, settings)?;
            emit(&report, args.view.json)
        }
        Command::Extract(args) => {
            let project = Project::require(cwd)?;
            match args.command {
                Some(ExtractCommand::Setup(args)) => emit(&extract::setup(&project)?, args.json),
                None => emit(&extract::extract(&project)?, args.view.json),
            }
        }
        Command::Baseline(BaselineCommand::Create(args)) => {
            let project = Project::require(cwd)?;
            emit(&baseline::create(&project, &args.name)?, args.json)
        }
        Command::Baseline(BaselineCommand::Diff(args)) => {
            let project = Project::require(cwd)?;
            emit(&baseline::diff(&project, &args.name)?, args.json)
        }
        Command::Export(args) => {
            if let Some(ExportCommand::Check(args)) = args.command {
                return emit(&export::check(&cwd.join(args.dir))?, args.json);
            }
            let project = Project::require(cwd)?;
            let config = Config::load(&project, profile, runners)?;
            let out = args.out.map(|out| cwd.join(out));
            if let Some(out) = &out {
                export::check_target(&project, out)?;
            }
            let handoff = export::prepare(&export::Request {
                project: &project,
                baseline: args.baseline.as_deref(),
                aliases: config.export.aliases.as_deref(),
                policy: config.approvals.as_ref(),
            })?;
            match out {
                Some(out) if handoff.ok && !args.preview => {
                    export::confirm(&handoff)?;
                    emit(&export::write(&project, &handoff, &out)?, args.json)
                }
                _ => emit(&handoff, args.json),
            }
        }
        Command::Parity(args) => {
            let project = Project::require(cwd)?;
            let config = Config::load(&project, profile, runners)?;
            let inputs = configured_inputs(&project, &config, runners)?;
            let report = parity::parity(
                &Snapshot::new(&project, runners, &inputs, &config.scenarios.inputs),
                &args.baseline,
                &config.parity,
            )?;
            emit(&report, args.json)
        }
        Command::Gate(args) => {
            let project = Project::find_or_at(cwd);
            let config = Config::load(&project, profile, runners);
            let result = config.as_ref().map_err(ToString::to_string);
            let result = result.and_then(|config| {
                let inputs = configured_inputs(&project, config, runners);
                let inputs = inputs.map_err(|error| error.to_string())?;
                Ok(gate::gate(&gate::Request {
                    snapshot: &Snapshot::new(&project, runners, &inputs, &config.scenarios.inputs),
                    cwd,
                    config,
                    execution: configured_evidence(&project, config),
                    trusted_base: args.approvals.trusted_base.as_deref(),
                    base: args.base.as_deref(),
                    revision_base: args.revision_base.as_deref(),
                }))
            });
            let report = result.unwrap_or_else(|message| {
                let error = Error::usage(message);
                gate::GateReport::failed(profile, args.base.as_deref(), &error)
            });
            let destinations = args.publish.destinations(cwd, config.as_ref().ok());
            publish(&destinations, printed(Ok(report), args.json))
        }
        Command::Reporter(ReporterCommand::Validate { reports, json }) => {
            let reports: Vec<_> = reports.iter().map(|path| cwd.join(path)).collect();
            emit(&reporter::validate(&reports)?, json)
        }
        Command::Reporter(ReporterCommand::Conformance { dir, json, .. }) => match dir {
            Some(dir) => emit(&reporter::conformance(&cwd.join(dir))?, json),
            None => emit(&reporter::list(), json),
        },
        Command::Fingerprint(args) => {
            let project = Project::find_or_at(cwd);
            let run = args.run_id.or_else(|| std::env::var("NEXTEST_RUN_ID").ok());
            let run = run.ok_or_else(|| {
                Error::usage(
                    "which run is it about? nextest tells its setup scripts in NEXTEST_RUN_ID; \
                     for another runner, name the run with --run-id",
                )
            })?;
            emit(&fingerprint::record(&project, &run)?, args.json)
        }
        Command::CoverageFiles(args) => {
            let project = Project::find_or_at(cwd);
            let config = Config::load(&project, profile, runners)?;
            let inputs = configured_inputs(&project, &config, runners)?;
            let snapshot = Snapshot::new(&project, runners, &inputs, &config.scenarios.inputs);
            let files = verify::execution::coverage_files(&snapshot, &args.run_id)?;
            emit(&files, args.json)
        }
        Command::Verify(args) => {
            let project = Project::find_or_at(cwd);
            let config = Config::load(&project, profile, runners);
            args.publish.publish(cwd, config, |config| {
                let owners = codeowners(&project, config);
                let inputs = args.inputs(&project, cwd, config, runners)?;
                let base = args.approvals.trusted_base.as_deref().map(config::trusted);
                let policy = config.approvals.as_ref();
                let result = approval::check(&project, cwd, policy, base);
                let snapshot = Snapshot::new(&project, runners, &inputs, &config.scenarios.inputs);
                let result = result.and_then(|approvals| {
                    let report = verify::verify(&snapshot, cwd)?;
                    let report = report.with_approvals(approvals);
                    let evidence = args.evidence(&project, cwd, config)?;
                    let execution = evidence.map(|settings| {
                        verify::execution::measure(&snapshot, cwd, &report.tags, settings)
                    });
                    let report = report.with_execution(execution.transpose()?);
                    Ok(report.with_owners(cwd, owners.as_ref()))
                });
                printed(result, args.json)
            })
        }
    }
}

fn status_request<'a>(
    snapshot: &'a Snapshot<'a>,
    cwd: &'a Path,
    config: &'a Config,
    base: Option<&'a str>,
) -> status::Request<'a> {
    status::Request {
        snapshot,
        cwd,
        config,
        execution: configured_evidence(&snapshot.project, config),
        base,
    }
}

// [impl:codeowners/fr-006#1]
/// Read `CODEOWNERS` if the project wants it, and name what is wrong with it.
fn codeowners(project: &Project, config: &Config) -> Option<Codeowners> {
    let owners = Codeowners::load(project, &config.reports.codeowners)?;
    for warning in owners.source.warnings() {
        print_message("warning", &warning);
    }
    Some(owners)
}

/// Print the report, if there is one, and pass it on.
fn printed<R: Report>(result: Result<R>, json: bool) -> Result<Printed<R>> {
    result.map(|report| Printed {
        written: print(&report, json),
        report,
    })
}
