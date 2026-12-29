//! `specknit claim hook`: what a bare repository asks before a branch moves.
//!
//! Git calls it twice. `pre-receive` can explain itself on every connection, but others
//! can push until the branches are locked. `reference-transaction` runs while they
//! are locked, so nothing can change after it looked. It runs nothing of the project.

use std::path::Path;

use super::doctor::MARK;
use super::reading::{Reading, config_file, policy_digest, settings_of};
use crate::config::{Coordination, Enforcement};
use crate::error::{Error, Result};
use crate::ledger::{Action, Entry};
use crate::remote::{BRANCH, Members, PROBE, Remote, SUBMITTED, Tips};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hook {
    PreReceive,
    ReferenceTransaction,
}

/// A line of the input: a branch and where it is to be.
struct Update<'a> {
    /// `None` if the branch goes away.
    to: Option<&'a str>,
    name: &'a str,
}

// [impl:integration/fr-010#1]
/// Whether the branches may move. `Err` in the result is the reason why not. `input` is
/// what Git writes: old commit, new commit and name.
pub fn hook(
    dir: &Path,
    hook: Hook,
    branch: Option<&str>,
    project: &str,
    input: &str,
) -> Result<std::result::Result<Vec<String>, String>> {
    let lines = input.lines().filter_map(|line| {
        let mut parts = line.splitn(3, ' ');
        let (_, to, name) = (parts.next()?, parts.next()?, parts.next()?);
        let to = Some(to).filter(|to| to.bytes().any(|byte| byte != b'0'));
        Some(Update { to, name })
    });
    let updates: Vec<Update> = lines.collect();
    let remote = Remote::here(dir)?;
    let guarded = match branch {
        Some(branch) => format!("refs/heads/{branch}"),
        None => remote.default_branch()?,
    };
    let ledger = format!("refs/heads/{BRANCH}");
    let probe = format!("refs/heads/{PROBE}");
    let ours = [guarded.as_str(), &ledger, &probe];
    let blocking = updates.iter().find(|update| {
        // A branch below another one keeps that from being created, and Git confuses
        // `refs/heads/refs/heads/x` with `refs/heads/x`.
        let is_below = |own: &&str| {
            let rest = update.name.strip_prefix(*own);
            rest.is_some_and(|rest| rest.starts_with('/'))
        };
        let inside = update
            .name
            .strip_prefix(&format!("refs/heads/{SUBMITTED}/"));
        let is_deep = inside.is_some_and(|name| name.contains('/'));
        let is_double = update.name.starts_with("refs/heads/refs/");
        update.to.is_some() && (ours.iter().any(is_below) || is_deep || is_double)
    });
    if blocking.is_none() && !updates.iter().any(|update| ours.contains(&update.name)) {
        return Ok(Ok(Vec::new()));
    }
    let guard = Guarded {
        remote: &remote,
        project,
        main: remote.tip_here(&guarded)?,
        ledger: remote.tip_here(&ledger)?,
    };
    let find = |name: &str| updates.iter().find(|update| update.name == name);
    let moves = Moves {
        // Packing the branches looks like a push to where they are.
        main: find(&guarded).filter(|update| update.to != guard.main.as_deref()),
        ledger: find(&ledger).filter(|update| update.to != guard.ledger.as_deref()),
        probe: find(&probe),
        blocking,
    };
    // The second part says it for itself, so that one of them missing is seen.
    let is_probed = moves.probe.is_some_and(|update| update.to.is_some());
    let mark = is_probed.then(|| format!("{MARK} {guarded}"));
    let checked = guard.check(hook, &moves, &guarded)?;
    Ok(checked.map(|()| mark.into_iter().collect()))
}

struct Moves<'a> {
    main: Option<&'a Update<'a>>,
    ledger: Option<&'a Update<'a>>,
    probe: Option<&'a Update<'a>>,
    /// A name that would be in the way of a branch of specknit.
    blocking: Option<&'a Update<'a>>,
}

/// The repository before the push.
struct Guarded<'a> {
    remote: &'a Remote,
    project: &'a str,
    main: Option<String>,
    ledger: Option<String>,
}

impl Guarded<'_> {
    fn check(
        &self,
        hook: Hook,
        moves: &Moves,
        name: &str,
    ) -> Result<std::result::Result<(), String>> {
        let refused = |reason: &str| Ok(Err(reason.to_string()));
        let Some(main) = &self.main else {
            // A new repository, unless somebody took the branch away.
            return match (&self.ledger, moves.main) {
                (Some(_), Some(_)) => refused("the main branch is gone, and the ledger is not"),
                _ => Ok(Ok(())),
            };
        };
        let text = self.remote.files(&[main], &config_file(self.project))?;
        let text = text.into_iter().next().flatten();
        let settings = settings_of(main, text.as_deref())?;
        if settings.minimum_enforcement < Enforcement::Enforced {
            return Ok(Ok(()));
        }
        if let Some(update) = moves.blocking {
            let name = update.name;
            return Ok(Err(format!(
                "{name} is in the way of a branch that specknit needs"
            )));
        }
        for (update, is_packed) in [
            (moves.main, self.remote.is_packed(name)?),
            (
                moves.ledger,
                self.remote.is_packed(&format!("refs/heads/{BRANCH}"))?,
            ),
        ] {
            // Git also says so when it packs the branches, and then they stay.
            let is_gone = update.is_some_and(|update| update.to.is_none());
            if is_gone && !(hook == Hook::ReferenceTransaction && is_packed) {
                return refused("neither the main branch nor the ledger can be deleted");
            }
        }
        let to = |update: Option<&Update>| update.and_then(|update| update.to.map(str::to_string));
        let (new_main, new_ledger) = (to(moves.main), to(moves.ledger));
        if let (Some(old), Some(new)) = (&self.ledger, &new_ledger)
            && !self.remote.is_ancestor(old, new)
        {
            return refused("the ledger only gets longer");
        }
        let finishes = match &new_ledger {
            Some(new) => self.finishes(new)?,
            None => Ok(Vec::new()),
        };
        let finishes = match finishes {
            Ok(finishes) => finishes,
            Err(reason) => return Ok(Err(reason)),
        };
        match (new_main, finishes.as_slice()) {
            (None, []) => {}
            (None, _) => {
                return refused("a finish entry comes only together with the main branch");
            }
            (Some(_), []) => {
                return Ok(Err(format!(
                    "{name} moves only together with a finish entry"
                )));
            }
            (Some(new), [entry]) => {
                let tips = Tips {
                    branch: name.to_string(),
                    main: new,
                    ledger: new_ledger,
                };
                if let Err(reason) = self.judge(&tips, main, text.as_deref(), &settings, entry)? {
                    return Ok(Err(reason));
                }
            }
            (Some(_), _) => return refused("one push has one finish entry"),
        }
        // Left to the second part, because the first one cannot see whether that is there.
        let is_probed = moves.probe.is_some_and(|update| update.to.is_some());
        if is_probed && hook == Hook::ReferenceTransaction {
            return Ok(Err(format!(
                "{PROBE} moves only together with a finish entry"
            )));
        }
        Ok(Ok(()))
    }

    /// The finish entries that are new.
    fn finishes(&self, new: &str) -> Result<std::result::Result<Vec<Entry>, String>> {
        let nobody = Members::new();
        let mut finishes = Vec::new();
        for record in self.remote.records(self.ledger.as_deref(), new, &nobody)? {
            let text = record.text.unwrap_or_default();
            match Entry::parse(&String::from_utf8_lossy(&text)) {
                Ok(entry) if matches!(entry.action, Action::Finish(_)) => finishes.push(entry),
                Ok(_) => {}
                Err(_) => {
                    let place = record.commit;
                    return Ok(Err(format!("{place} is no entry that this specknit knows")));
                }
            }
        }
        Ok(Ok(finishes))
    }

    /// Whether the entry is about exactly this move, and counts.
    fn judge(
        &self,
        tips: &Tips,
        main: &str,
        text: Option<&[u8]>,
        settings: &Coordination,
        entry: &Entry,
    ) -> Result<std::result::Result<(), String>> {
        let Action::Finish(finish) = &entry.action else {
            return Ok(Err("it is no finish entry".to_string()));
        };
        if finish.base != main {
            let base = &finish.base;
            return Ok(Err(format!(
                "the verdict is about {base}, and the main branch is at {main}"
            )));
        }
        if finish.candidate != tips.main {
            let candidate = &finish.candidate;
            return Ok(Err(format!(
                "the verdict is about {candidate}, and not about {}",
                tips.main
            )));
        }
        if finish.merged {
            return Ok(Err("the main branch does not have the work yet".to_string()));
        }
        if entry.project == self.project && finish.policy != policy_digest(text) {
            return Ok(Err("the verdict was made with other settings".to_string()));
        }
        // Nobody could repair settings that cannot be read, because each repair needs them.
        let new = self
            .remote
            .files(&[&tips.main], &config_file(self.project))?;
        let new = new.into_iter().next().flatten();
        if let Err(error) = settings_of(&tips.main, new.as_deref()) {
            return Ok(Err(format!("the new settings are broken: {error}")));
        }
        let mut reading = Reading::default();
        reading.update(self.remote, tips, settings, self.project)?;
        let place = tips.ledger.as_deref().unwrap_or_default();
        let counts = reading.accepted(place);
        Ok(counts.map_err(|reason| format!("the finish entry does not count: {reason}")))
    }
}

/// The name that Git gives to a hook.
impl std::str::FromStr for Hook {
    type Err = Error;

    fn from_str(name: &str) -> Result<Self> {
        match name {
            "pre-receive" => Ok(Self::PreReceive),
            "reference-transaction" => Ok(Self::ReferenceTransaction),
            _ => Err(Error::usage(format!(
                "{name} is no hook of specknit, expected pre-receive or reference-transaction"
            ))),
        }
    }
}
