//! Who signed the commits of the ledger. Git checks SSH signatures with
//! `ssh-keygen`, against a list of members that the caller has.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::process::{Command, Stdio};

use tempfile::NamedTempFile;

use super::Remote;
use crate::error::{Error, Result};

/// In front of the message of Git if it could not sign.
pub const HINT: &str = "the claim cannot be signed; set `user.signingkey` to your SSH key, and see that \
    `ssh-keygen` is installed";

/// Signatures for one thread. The length of a command is limited.
const AT_LEAST: usize = 16;
const AT_MOST: usize = 500;

/// The public SSH keys of each person, by name.
pub type Members = BTreeMap<String, Vec<String>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signer {
    Member(String),
    /// A good signature with a key that belongs to nobody.
    Unknown(String),
    /// The signature does not fit the commit, or cannot be checked.
    Bad,
    None,
}

pub struct Commit {
    pub id: String,
    /// What the commit says, which nobody checked.
    pub author: String,
    pub parents: usize,
    pub signer: Signer,
}

impl Remote {
    // [impl:claims/fr-008-signer#1]
    /// Whose key signs here. It signs an empty commit that is never pushed,
    /// because Git has several ways to choose a key.
    pub fn signer(&self, members: &Members) -> Result<Signer> {
        let commit = self.commit(None, "", "Who am I?", true)?;
        let commits = log(self, &commit, members)?;
        let signer = commits.into_iter().next().map(|commit| commit.signer);
        Ok(signer.unwrap_or(Signer::None))
    }
}

impl Remote {
    /// Who signed one commit, with another list of people.
    pub fn signer_of(&self, commit: &str, members: &Members) -> Result<Signer> {
        let commits = signers(self, &["--no-walk", commit], members)?;
        let signer = commits.into_iter().next().map(|commit| commit.signer);
        Ok(signer.unwrap_or(Signer::None))
    }
}

/// The commits of a range from the oldest, along the first parents.
pub fn log(remote: &Remote, range: &str, members: &Members) -> Result<Vec<Commit>> {
    signers(remote, &["--first-parent", range], members)
}

// [impl:claims/fr-008-check#1]
/// The commits that `selection` leaves of the history, from the oldest.
pub fn signers(remote: &Remote, selection: &[&str], members: &Members) -> Result<Vec<Commit>> {
    let failed = |error| Error::io("write", &std::env::temp_dir())(error);
    let mut allowed = NamedTempFile::new().map_err(failed)?;
    for (name, keys) in members {
        for key in keys {
            writeln!(allowed, "{name} namespaces=\"git\" {key}").map_err(failed)?;
        }
    }
    let file = format!("gpg.ssh.allowedSignersFile={}", allowed.path().display());
    let ids = remote.git(&[&["rev-list", "--reverse"], selection, &["--"]].concat())?;
    let ids = String::from_utf8_lossy(&ids);
    let ids: Vec<&str> = ids.lines().collect();
    // Git starts `ssh-keygen` twice for each signature.
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let size = ids.len().div_ceil(threads).clamp(AT_LEAST, AT_MOST);
    let mut commits = Vec::with_capacity(ids.len());
    for chunks in ids.chunks(size * threads) {
        let parts: Vec<Result<Vec<Commit>>> = std::thread::scope(|scope| {
            let parts = chunks.chunks(size);
            let parts = parts.map(|ids| scope.spawn(|| check(remote, &file, ids, members)));
            #[expect(
                clippy::needless_collect,
                reason = "all of them have to start before the first one is waited for"
            )]
            let parts: Vec<_> = parts.collect();
            let parts = parts.into_iter().map(|part| part.join());
            parts
                .map(|part| part.unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
                .collect()
        });
        for part in parts {
            commits.extend(part?);
        }
    }
    Ok(commits)
}

/// The commits with these IDs, in this order.
fn check(remote: &Remote, allowed: &str, ids: &[&str], members: &Members) -> Result<Vec<Commit>> {
    let options = [
        "-c",
        allowed,
        // The setting of the user can name a program that only signs.
        "-c",
        "gpg.ssh.program=ssh-keygen",
        "-c",
        "log.showSignature=false",
        "log",
        "--no-walk=unsorted",
        "--no-color",
        "--format=%H%x00%P%x00%G?%x00%GS%x00%GF%x00%an",
    ];
    let log = remote.git(&[&options[..], ids, &["--"]].concat())?;
    let log = String::from_utf8_lossy(&log);
    let commits = log.lines().map(|line| {
        let mut parts = line.split('\0');
        let mut next = || parts.next().unwrap_or_default().to_string();
        let (id, parents, state) = (next(), next(), next());
        let (name, key, author) = (next(), next(), next());
        let signer = match state.as_str() {
            "G" if members.contains_key(&name) => Signer::Member(name),
            "G" | "U" => Signer::Unknown(key),
            "N" => Signer::None,
            // Git also says so if it cannot start the program.
            _ => {
                check_program()?;
                Signer::Bad
            }
        };
        Ok(Commit {
            id,
            author,
            parents: parents.split_whitespace().count(),
            signer,
        })
    });
    commits.collect()
}

/// Without the program, no signature is good, and that must not look like the
/// fault of somebody.
fn check_program() -> Result<()> {
    let mut command = Command::new("ssh-keygen");
    command.arg("-?").stdin(Stdio::null());
    let started = command.stdout(Stdio::null()).stderr(Stdio::null()).status();
    started.map(drop).map_err(|error| {
        Error::usage(format!(
            "the signatures of the claims cannot be checked, because ssh-keygen cannot run: {error}"
        ))
    })
}
