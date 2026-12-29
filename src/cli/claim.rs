//! `specknit claim`: from the arguments to a request.

use std::path::Path;
use std::time::Duration;

use super::args::{ClaimChangeArgs, ClaimCommand, ClaimHookArgs, ClaimRemoteArgs};
use crate::claim::{self, Change, Hook, Options, ReadyReport, Request, Subject, Wish};
use crate::error::{Error, Outcome, Result};
use crate::output::emit;
use crate::project::Project;
use crate::runners::Registry;
use crate::task_graph;

// [impl:claims/fr-010-command#1]
pub fn run(command: ClaimCommand, cwd: &Path, runners: &Registry) -> Result<Outcome> {
    // This one runs in a repository without files.
    if let ClaimCommand::Hook(args) = command {
        return hook(cwd, &args);
    }
    let project = &Project::require(cwd)?;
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
        ClaimCommand::Doctor(args) => {
            let json = args.remote.json;
            return emit(&claim::doctor(project, &options(args.remote))?, json);
        }
        ClaimCommand::Audit(args) => {
            let json = args.remote.json;
            let since = args.since.as_deref();
            let report = claim::audit(project, &options(args.remote), since)?;
            return emit(&report, json);
        }
        ClaimCommand::Submit(args) => {
            let json = args.change.remote.json;
            let report = claim::submit(project, &request(args.change), &args.claims)?;
            return emit(&report, json);
        }
        ClaimCommand::Finish(args) => {
            let json = args.change.remote.json;
            let wish = Wish {
                claims: args.claims,
                reason: args.without_claim,
                merged: args.merged,
                from: args.from,
            };
            let request = request(args.change);
            let report = claim::finish(project, cwd, runners, &request, &wish)?;
            return emit(&report, json);
        }
        ClaimCommand::Hook(_) => unreachable!("it was handled above"),
        ClaimCommand::Withdraw(args) => {
            let change = Change::Withdraw {
                claims: args.claims,
                reason: args.reason,
            };
            (args.change, change)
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

/// Git reads the exit code, and shows the messages to whoever pushes.
fn hook(cwd: &Path, args: &ClaimHookArgs) -> Result<Outcome> {
    let name: Hook = args.name.parse()?;
    // The other states come too late to refuse, or before the branches are locked.
    let is_asked = args.state.as_deref() == Some("prepared");
    if name == Hook::ReferenceTransaction && !is_asked {
        return Ok(Outcome::Clean);
    }
    let input = std::io::read_to_string(std::io::stdin());
    let input = input.map_err(Error::io("read the input of the hook in", cwd))?;
    let project = args.project.trim_matches('/');
    let branch = args.branch.as_deref();
    Ok(match claim::hook(cwd, name, branch, project, &input)? {
        Ok(marks) => {
            for mark in marks {
                eprintln!("{mark}");
            }
            Outcome::Clean
        }
        Err(reason) => {
            eprintln!("specknit refuses this: {reason}");
            Outcome::Defects
        }
    })
}

// [impl:stale-claims/fr-003-plan#1]
/// `specknit tasks ready --all`: without claims, the answer is that of the plan.
pub fn ready(project: &Project, remote: &str, json: bool) -> Result<Outcome> {
    let mut plan = task_graph::load_all(project)?;
    let ledger = claim::last_seen(project, remote)?;
    // The boxes in this clone can be older than the ledger.
    let finished: Vec<&str> = ledger.finished.iter().map(String::as_str).collect();
    plan.finish(&finished);
    let Some(last_seen) = ledger.claims else {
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
