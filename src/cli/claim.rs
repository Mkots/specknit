//! `specknit claim`: from the arguments to a request.

use std::time::Duration;

use super::args::{ClaimChangeArgs, ClaimCommand, ClaimRemoteArgs};
use crate::claim::{self, Change, Options, ReadyReport, Request, Subject};
use crate::error::{Outcome, Result};
use crate::output::emit;
use crate::project::Project;
use crate::task_graph;

// [impl:claims/fr-010-command#1]
pub fn run(command: ClaimCommand, project: &Project) -> Result<Outcome> {
    let (args, change) = match command {
        ClaimCommand::List(args) => {
            let json = args.remote.json;
            let report = claim::list(project, &options(args.remote), args.all)?;
            return emit(&report, json);
        }
        ClaimCommand::Check(args) => {
            let json = args.remote.json;
            let subject = Subject {
                claims: args.claims,
                commits: args.commits,
            };
            let report = claim::check(project, &options(args.remote), &subject)?;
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
        ClaimCommand::Renew(args) => (
            args.change,
            Change::Renew {
                claims: args.claims,
            },
        ),
        ClaimCommand::Widen(args) => {
            let change = Change::Widen {
                claim: args.claim,
                paths: args.paths,
                reason: args.reason,
            };
            (args.change, change)
        }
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

// [impl:stale-claims/fr-003-plan#1]
/// `specknit tasks ready --all`: without claims, the answer is that of the plan.
pub fn ready(project: &Project, remote: &str, json: bool) -> Result<Outcome> {
    let mut plan = task_graph::load_all(project)?;
    let Some(last_seen) = claim::last_seen(project, remote)? else {
        return emit(&plan.ready(&[]), json);
    };
    let mut claimed = Vec::new();
    for held in last_seen.claims.iter().map(|listed| &listed.held) {
        plan.set_files(&held.claim.task, held.files());
        claimed.push(held.claim.task.clone());
    }
    let ready = plan.ready(&claimed);
    emit(&ReadyReport { ready, last_seen }, json)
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
    // Other commands take `--base origin/main`, so this one understands it, too.
    let prefix = format!("{}/", args.remote);
    let branch = args.branch.map(|name| match name.strip_prefix(&prefix) {
        Some(branch) => branch.to_string(),
        None => name,
    });
    Options {
        remote: args.remote,
        branch,
    }
}
