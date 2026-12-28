//! `specknit claim`: from the arguments to a request.

use std::time::Duration;

use super::args::{ClaimChangeArgs, ClaimCommand, ClaimRemoteArgs};
use crate::claim::{self, Change, Options, Request};
use crate::error::{Outcome, Result};
use crate::output::emit;
use crate::project::Project;

// [impl:claims/fr-010-command#1]
pub fn run(command: ClaimCommand, project: &Project) -> Result<Outcome> {
    let (args, change) = match command {
        ClaimCommand::List(args) => {
            let json = args.remote.json;
            let report = claim::list(project, &options(args.remote), args.all)?;
            return emit(&report, json);
        }
        ClaimCommand::Take(args) => {
            let change = Change::Take {
                tasks: args.tasks,
                all_or_nothing: args.all_or_nothing,
            };
            (args.change, change)
        }
        ClaimCommand::Release(args) => (
            args.change,
            Change::Release {
                claims: args.claims,
            },
        ),
        ClaimCommand::Takeover(args) => {
            let change = Change::TakeOver {
                task: args.task,
                reason: args.reason,
            };
            (args.change, change)
        }
    };
    let json = args.remote.json;
    emit(&claim::change(project, &request(args), &change)?, json)
}

fn request(args: ClaimChangeArgs) -> Request {
    Request {
        options: options(args.remote),
        request: args.request,
        worker: args.worker,
        session: args.session,
        wait: Duration::from_secs(args.wait),
    }
}

fn options(args: ClaimRemoteArgs) -> Options {
    Options {
        remote: args.remote,
        branch: args.branch,
    }
}
