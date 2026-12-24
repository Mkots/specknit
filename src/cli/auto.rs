//! `specknit auto`: from the arguments to the record of a run.

use super::args::{AutoCommand, ControllerArgs};
use crate::auto::{
    self, Environment, Evidence, FailingTest, Limits, ResumeOptions, Session, StartOptions,
};
use crate::config::Config;
use crate::error::{Outcome, Result};
use crate::output::emit;
use crate::project::Project;
use crate::runners::Registry;

// [impl:auto/fr-016#1]
pub fn run(
    command: AutoCommand,
    project: Project,
    config: Config,
    runners: &Registry,
) -> Result<Outcome> {
    let env = Environment {
        project,
        config,
        runners,
    };
    let control =
        |by: &ControllerArgs| Session::control(&env, by.feature.feature.as_deref(), by.controller);
    match command {
        AutoCommand::Start(args) => {
            let default = Limits::default();
            let options = StartOptions {
                limits: Limits {
                    parallel: args.max_parallel.unwrap_or(default.parallel),
                    attempts: args.max_attempts.unwrap_or(default.attempts),
                    rounds: args.max_rounds.unwrap_or(default.rounds),
                },
                accept_checklists: args.accept_checklists,
                discard: args.discard,
            };
            let feature = args.feature.feature.as_deref();
            emit(&auto::start(&env, feature, &options)?, args.feature.json)
        }
        AutoCommand::Resume(args) => {
            let options = ResumeOptions {
                parallel: args.max_parallel,
                attempts: args.max_attempts,
                rounds: args.max_rounds,
                accept_checklists: args.accept_checklists,
                retry: args.retry,
                confirm: args.confirm,
            };
            let feature = args.feature.feature.as_deref();
            emit(&auto::resume(&env, feature, &options)?, args.feature.json)
        }
        AutoCommand::Status(args) => {
            let session = Session::open(&env, args.feature.as_deref())?;
            emit(&session.status()?, args.json)
        }
        AutoCommand::Begin(args) => {
            let report = control(&args.by)?.begin(&args.tasks)?;
            emit(&report, args.by.feature.json)
        }
        AutoCommand::Inspect(args) => {
            let session = Session::open(&env, args.feature.feature.as_deref())?;
            emit(&session.inspect(&args.task, args.diff)?, args.feature.json)
        }
        AutoCommand::Widen(args) => {
            let note = control(&args.by)?.widen(&args.task, &args.path, &args.reason)?;
            emit(&note, args.by.feature.json)
        }
        AutoCommand::Keep(args) => {
            let note = control(&args.by)?.keep(&args.path)?;
            emit(&note, args.by.feature.json)
        }
        AutoCommand::Pass(args) => {
            let failing_test = match (args.failing_test, args.no_failing_test) {
                (Some(text), _) => FailingTest::Seen(text),
                (None, reason) => FailingTest::None(reason.unwrap_or_default()),
            };
            let evidence = Evidence {
                checks: args.checks,
                failing_test,
                review: args.review,
                reviewer: args.reviewer,
            };
            let decision = control(&args.by)?.pass(&args.task, evidence)?;
            emit(&decision, args.by.feature.json)
        }
        AutoCommand::Fail(args) => {
            let note = control(&args.by)?.fail(&args.task, &args.reason, &args.evidence)?;
            emit(&note, args.by.feature.json)
        }
        AutoCommand::Reopen(args) => {
            let note = control(&args.by)?.reopen(&args.task, &args.reason)?;
            emit(&note, args.by.feature.json)
        }
        AutoCommand::Converge(args) => {
            let report = control(&args.by)?.converge(&args.questions)?;
            emit(&report, args.by.feature.json)
        }
        AutoCommand::Finish(args) => {
            let report = control(&args.by)?.finish(&args.tests)?;
            emit(&report, args.by.feature.json)
        }
    }
}
