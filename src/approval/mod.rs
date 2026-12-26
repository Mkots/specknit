//! Approval of selected files by trusted people, with Minisign signatures.
//!
//! `policy` says who may approve what, `scan` finds the files, `signature`
//! makes and checks one approval, `sign` is `specknit approve`, and `report`
//! holds the result. `coverage` compares patterns. This module puts the check
//! together and holds the policy against that of a trusted revision.

mod coverage;
mod policy;
mod report;
mod scan;
mod sign;
mod signature;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::error::Result;
use crate::files;
use crate::git::{Snapshot, TrustedBase};
use crate::project::{CONFIG_FILE, Project};

pub use coverage::has_path;
pub use policy::{Pattern, Policy};
pub use report::{Approvals, Approved, Problem, Report};
use scan::scan;
pub use sign::{approve, ask_password, default_secret_key};
use signature::{Place, SUFFIX};

/// What to do about a missing approval. The path starts at the root of the
/// project, like all others in the report.
fn how_to_approve(path: &str) -> String {
    format!("a reviewer has to run `specknit approve {path}`")
}

impl Policy {
    fn place<'a>(&'a self, repository_path: &'a str) -> Place<'a> {
        Place {
            project: &self.project,
            path: repository_path,
        }
    }
}

/// Where the project is in its repository.
struct Checkout<'a> {
    project: &'a Project,
    /// Empty, or ends with `/`.
    prefix: String,
}

impl<'a> Checkout<'a> {
    fn new(project: &'a Project) -> Self {
        let repository = Project::at(project.repository_root());
        let prefix = repository.relative(project.root());
        let slash = if prefix.is_empty() { "" } else { "/" };
        Self {
            project,
            prefix: prefix + slash,
        }
    }

    fn repository_path(&self, path: &str) -> String {
        format!("{}{path}", self.prefix)
    }

    /// The signer of a protected file, or the reason why it is not approved.
    fn approval(&self, policy: &Policy, path: &str) -> Result<std::result::Result<String, String>> {
        let file = self.project.root().join(path);
        let signature = self.project.root().join(format!("{path}{SUFFIX}"));
        let Some(content) = files::read_optional(&file)? else {
            return Ok(Err("is not there".to_string()));
        };
        let Some(signature) = files::read_optional(&signature)? else {
            return Ok(Err(format!("no signature; {}", how_to_approve(path))));
        };
        let place = self.repository_path(path);
        let allowed = policy.signers(path);
        let signer =
            signature::verify(policy, &allowed, policy.place(&place), &content, &signature);
        Ok(signer.map(str::to_string))
    }
}

/// The signer of a file that `policy` protects, or the reason why its present
/// content is not approved.
pub fn signer(
    project: &Project,
    policy: &Policy,
    path: &str,
) -> Result<std::result::Result<String, String>> {
    if !policy.protects(path) {
        return Ok(Err(
            "a maintainer has to confirm that, because no approval protects the file".to_string(),
        ));
    }
    Checkout::new(project).approval(policy, path)
}

// [impl:approval/fr-001#1]
/// Check the approvals that `policy` demands, and with a trusted base also
/// those that its policy demands. `None` if nothing was asked for: neither a
/// policy nor a base. `cwd` is where the project was looked for.
pub fn check(
    project: &Project,
    cwd: &Path,
    policy: Option<&Policy>,
    trusted: Option<Trusted>,
) -> Result<Option<Report>> {
    if policy.is_none() && trusted.is_none() {
        return Ok(None);
    }
    let base = trusted
        .map(|trusted| Base::load(project, cwd, &trusted))
        .transpose()?;
    let checkout = Checkout::new(project);
    let mut approved = BTreeMap::new();
    let mut problems = BTreeSet::new();
    let mut unused_patterns = Vec::new();

    let base_policy = base.as_ref().and_then(|base| base.policy.as_ref());
    // Equal policies have equal results.
    let other = base_policy.filter(|base| Some(*base) != policy);
    for demanded in policy.into_iter().chain(other) {
        let found = scan(project.root(), demanded)?;
        if Some(demanded) == policy {
            let unused = demanded
                .patterns()
                .filter(|pattern| !found.files.iter().any(|path| pattern.matches(path)));
            unused_patterns.extend(unused.map(|pattern| pattern.as_str().to_string()));
        }
        problems.extend(found.problems);
        for path in found.files {
            match checkout.approval(demanded, &path)? {
                Ok(signer) => {
                    approved.entry(path).or_insert(signer);
                }
                Err(reason) => {
                    problems.insert(Problem::new(path, reason));
                }
            }
        }
    }
    if let Some(base) = &base {
        problems.extend(base.policy_change(&checkout, policy)?);
        problems.extend(base.deletions(project)?);
    }
    approved.retain(|path, _| !problems.iter().any(|problem| problem.path == *path));
    let approved = approved.into_iter();
    Ok(Some(Report {
        ok: problems.is_empty(),
        enabled: policy.is_some() || base_policy.is_some(),
        trusted_base: trusted.map(|trusted| trusted.revision.to_string()),
        approved: approved
            .map(|(path, signer)| Approved { path, signer })
            .collect(),
        problems: problems.into_iter().collect(),
        unused_patterns,
    }))
}

/// A revision that a change cannot influence, and how to read the policy in its
/// `specknit.toml`, which only `config` knows.
#[derive(Clone, Copy)]
pub struct Trusted<'a> {
    pub revision: &'a str,
    pub read: fn(&Path, &str) -> Result<Option<Policy>>,
}

/// The trusted revision, and its policy.
struct Base {
    git: TrustedBase,
    policy: Option<Policy>,
    /// The policies where the change began, one for each merge base.
    before: Vec<Option<Policy>>,
}

impl Base {
    fn load(project: &Project, cwd: &Path, trusted: &Trusted) -> Result<Self> {
        let git = TrustedBase::load(project, cwd, trusted.revision)?;
        let policy_of = |snapshot: &Snapshot| -> Result<Option<Policy>> {
            let Some(text) = snapshot.read_text(CONFIG_FILE)? else {
                return Ok(None);
            };
            let name = format!("{}:{CONFIG_FILE}", snapshot.commit);
            (trusted.read)(Path::new(&name), &text)
        };
        let policy = policy_of(&git.tip)?;
        // The rest only matters if there is something to protect.
        let before = match policy {
            Some(_) => git
                .merge_bases
                .iter()
                .map(policy_of)
                .collect::<Result<_>>()?,
            None => Vec::new(),
        };
        Ok(Self {
            git,
            policy,
            before,
        })
    }

    // [impl:approval/fr-007#1]
    /// A failure if the change touched the policy and nobody approved that.
    fn policy_change(&self, checkout: &Checkout, now: Option<&Policy>) -> Result<Option<Problem>> {
        let Some(policy) = &self.policy else {
            return Ok(None);
        };
        // The base may have moved on since the change began.
        let untouched = self.before.iter().all(|before| before.as_ref() == now);
        if now == Some(policy) || untouched {
            return Ok(None);
        }
        let name = &self.git.name;
        let reason = if policy.protects(CONFIG_FILE) {
            if checkout.approval(policy, CONFIG_FILE)?.is_ok() {
                return Ok(None);
            }
            format!(
                "changes the approvals of {name}; {}",
                how_to_approve(CONFIG_FILE)
            )
        } else {
            format!(
                "changes the approvals of {name}; a maintainer has to confirm that, because no rule there protects {CONFIG_FILE}"
            )
        };
        Ok(Some(Problem::new(CONFIG_FILE, reason)))
    }

    // [impl:approval/fr-008#1]
    /// Files that the change took away. One that only the base got in the
    /// meantime is not missing.
    fn deletions(&self, project: &Project) -> Result<Vec<Problem>> {
        let Some(policy) = &self.policy else {
            return Ok(Vec::new());
        };
        let protected = |path: &&String| policy.protects(path) && !path.ends_with(SUFFIX);
        let gone = self.git.tip.files.iter().filter(protected).filter(|path| {
            let known = |snapshot: &Snapshot| snapshot.files.contains(*path);
            // The scan names a link in its place.
            let there = project.root().join(path).symlink_metadata();
            !there.is_ok_and(|there| !there.is_dir()) && self.git.merge_bases.iter().any(known)
        });
        let reason = format!(
            "was deleted or moved since {}; a maintainer has to confirm that",
            self.git.name
        );
        Ok(gone.map(|path| Problem::new(path, &reason)).collect())
    }
}
