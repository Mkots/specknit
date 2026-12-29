//! `specknit review accept`, `reject` and `check`: from the arguments to a verdict.

use std::path::Path;

use super::args::ChangeReviewCommand;
use crate::change_review::{self, Verdict};
use crate::error::{Error, Outcome, Result};
use crate::git::TrustedBase;
use crate::output::emit;
use crate::project::Project;
use crate::snapshot::Snapshot;

// [impl:change-review/fr-009-command#1]
pub fn run(command: ChangeReviewCommand, project: &Project, cwd: &Path) -> Result<Outcome> {
    let snapshot = Snapshot::of(project);
    let load = |revision: &str| TrustedBase::load(project, cwd, revision);
    let (verdict, reason, args) = match command {
        ChangeReviewCommand::Check(args) => {
            let reviews = change_review::assess(&snapshot, &load(&args.trusted_base)?)?;
            let reviews = reviews.ok_or_else(|| {
                let base = &args.trusted_base;
                Error::usage(format!("{base} has no [[coordination.reviews]] in specknit.toml, so no change needs a review"))
            })?;
            return emit(&reviews, args.json);
        }
        ChangeReviewCommand::Accept(args) => (Verdict::Accepted, args.reason, args.verdict),
        ChangeReviewCommand::Reject(args) => (Verdict::Rejected, Some(args.reason), args.verdict),
    };
    let base = load(&args.reviewed.trusted_base)?;
    let json = args.reviewed.json;
    let preview = change_review::prepare(&snapshot, &base, verdict, reason)?;
    if args.preview {
        return emit(&preview, json);
    }
    change_review::confirm(&preview)?;
    emit(&change_review::record(project, &preview)?, json)
}
