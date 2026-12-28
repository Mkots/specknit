//! `specknit policy diff`: what a change does to the checks themselves.
//!
//! `settings` compares the effective settings, `documents` what else decides
//! about the checks, and `adoption` what the record of the gaps excuses. They
//! only say what is different. Whether that is allowed
//! is up to the gate, with the policy of a trusted revision.

mod adoption;
mod documents;
mod report;
mod settings;

use std::path::Path;

use crate::adoption::RECORD;
use crate::config::{Config, Profile};
use crate::error::{Error, Result};
use crate::files;
use crate::git::{self, Snapshot, TrustedBase};
use crate::project::{CONFIG_FILE, Project};

pub use report::{Change, PolicyDiff};

/// A revision that the change cannot influence.
pub struct Base<'a> {
    project: &'a Project,
    git: TrustedBase,
}

/// Compare the working tree with the merge base of `HEAD` and `base`. `cwd` is
/// where the project was looked for.
pub fn diff(project: &Project, cwd: &Path, base: &str) -> Result<PolicyDiff> {
    Base::load(project, cwd, base)?.diff()
}

impl<'a> Base<'a> {
    pub fn load(project: &'a Project, cwd: &Path, revision: &str) -> Result<Self> {
        let git = TrustedBase::load(project, cwd, revision)?;
        Ok(Self { project, git })
    }

    /// The settings of the revision itself, not of the merge base.
    pub fn config(&self, profile: Profile) -> Result<Config> {
        config_in(&self.git.tip, profile)
    }

    // [impl:policy-diff/fr-001#6]
    pub fn diff(&self) -> Result<PolicyDiff> {
        let path = self.project.config_file();
        let text = files::read_text_optional(&path)?;
        let mut changes: Vec<Change> = Vec::new();
        for commit in &self.git.merge_bases {
            let mut found: Vec<Change> = Vec::new();
            found.extend(settings_between(
                |profile| config_in(commit, profile),
                |profile| Config::of_text(&path, text.as_deref(), profile),
            )?);
            found.extend(documents::compare(self.project, &commit.commit)?);
            // The mode is the same in every profile.
            let modes = [
                config_in(commit, Profile::Local)?.adoption,
                Config::of_text(&path, text.as_deref(), Profile::Local)?.adoption,
            ];
            let records = [
                git::content_in(self.project, &commit.commit, RECORD)?,
                files::read_optional(&self.project.root().join(RECORD))?,
            ];
            found.extend(adoption::compare(modes, &records));
            // A history can have several merge bases, and none may hide something.
            for change in found {
                if !changes.contains(&change) {
                    changes.push(change);
                }
            }
        }
        let commits = self.git.merge_bases.iter();
        let commits = commits.map(|snapshot| snapshot.commit.clone()).collect();
        Ok(PolicyDiff::new(self.git.name.clone(), commits, changes))
    }
}

/// What differs in the settings of two commits. The rest of the checks, such as the
/// record of the gaps, is left out.
pub fn settings_of(project: &Project, before: &str, after: &str) -> Result<Vec<Change>> {
    let read = |commit: &str| {
        let text = git::content_in(project, commit, CONFIG_FILE)?;
        let name = format!("{commit}:{CONFIG_FILE}");
        let text = text.map(String::from_utf8).transpose();
        let text = text.map_err(|_| Error::usage(format!("{name} is not UTF-8")))?;
        Ok((name, text))
    };
    let (before, after) = (read(before)?, read(after)?);
    let config = |(name, text): &(String, Option<String>), profile| {
        Config::of_text(Path::new(name), text.as_deref(), profile)
    };
    settings_between(
        |profile| config(&before, profile),
        |profile| config(&after, profile),
    )
}

/// What is the same in both profiles is listed once.
fn settings_between(
    before: impl Fn(Profile) -> Result<Config>,
    after: impl Fn(Profile) -> Result<Config>,
) -> Result<Vec<Change>> {
    let mut found: Vec<Change> = Vec::new();
    for profile in [Profile::Local, Profile::Ci] {
        for change in settings::compare(&before(profile)?, &after(profile)?)? {
            let same = found.iter_mut().find(|known| {
                let (known, new) = (&**known, &change);
                (known.code, &known.subject, &known.before, &known.after)
                    == (new.code, &new.subject, &new.before, &new.after)
            });
            match same {
                Some(known) => known.profiles.push(profile),
                None => found.push(change),
            }
        }
    }
    Ok(found)
}

fn config_in(snapshot: &Snapshot, profile: Profile) -> Result<Config> {
    let text = snapshot.read_text(CONFIG_FILE)?;
    let name = format!("{}:{CONFIG_FILE}", snapshot.commit);
    Config::of_text(Path::new(&name), text.as_deref(), profile)
}
