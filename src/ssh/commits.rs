//! Who signed commits. Git checks SSH signatures with `ssh-keygen`, against a
//! list of members that the caller has.

use super::{Git, Members, Signer, allowed_signers, check_program};
use crate::error::Result;

/// Signatures for one thread. The length of a command is limited.
const AT_LEAST: usize = 16;
const AT_MOST: usize = 500;

pub struct Commit {
    pub id: String,
    /// What the commit says, which nobody checked.
    pub author: String,
    /// Everybody whom it names, by name and by address: who made it, who
    /// committed it, and its co-authors.
    pub named: Vec<String>,
    pub parents: usize,
    pub signer: Signer,
    /// It has a signature of another kind, or one that nobody here can check.
    pub is_foreign: bool,
}

/// The commits of a range from the oldest, along the first parents.
pub fn log(git: &Git, range: &str, members: &Members) -> Result<Vec<Commit>> {
    signers(git, &["--first-parent", range], members)
}

// [impl:claims/fr-008-check#1]
/// The commits that `selection` leaves of the history, from the oldest.
pub fn signers(git: &Git, selection: &[&str], members: &Members) -> Result<Vec<Commit>> {
    let allowed = allowed_signers(members, "git")?;
    let file = format!("gpg.ssh.allowedSignersFile={}", allowed.path().display());
    let ids = git(&[&["rev-list", "--reverse"], selection, &["--"]].concat())?;
    let ids = String::from_utf8_lossy(&ids);
    let ids: Vec<&str> = ids.lines().collect();
    // Git starts `ssh-keygen` twice for each signature.
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let size = ids.len().div_ceil(threads).clamp(AT_LEAST, AT_MOST);
    let mut commits = Vec::with_capacity(ids.len());
    for chunks in ids.chunks(size * threads) {
        let parts: Vec<Result<Vec<Commit>>> = std::thread::scope(|scope| {
            let parts = chunks.chunks(size);
            let parts = parts.map(|ids| scope.spawn(|| check(git, &file, ids, members)));
            // All of them have to start before the first one is waited for.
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
fn check(git: &Git, allowed: &str, ids: &[&str], members: &Members) -> Result<Vec<Commit>> {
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
        "--format=%H%x00%P%x00%G?%x00%GS%x00%GF%x00%an%x00%ae%x00%cn%x00%ce%x00%(trailers:key=Co-authored-by,valueonly,unfold,separator=%x00)",
    ];
    let log = git(&[&options[..], ids, &["--"]].concat())?;
    let log = String::from_utf8_lossy(&log);
    let commits = log.lines().map(|line| {
        let mut parts = line.split('\0');
        let mut next = || parts.next().unwrap_or_default().to_string();
        let (id, parents, state) = (next(), next(), next());
        let (name, key, author) = (next(), next(), next());
        let mut named = vec![author.clone(), next(), next(), next()];
        // `Name <address>`
        for other in parts {
            let (name, address) = other.split_once('<').unwrap_or((other, ""));
            let address = address.trim().trim_end_matches('>');
            named.extend([name.trim().to_string(), address.to_string()]);
        }
        named.retain(|name| !name.is_empty());
        let is_foreign = state == "E";
        let signer = match state.as_str() {
            "G" if members.contains_key(&name) => Signer::Member(name),
            "G" | "U" => Signer::Unknown(key),
            "N" => Signer::None,
            // Git also says so if it cannot start the program.
            _ => {
                check_program("the signatures of the commits")?;
                Signer::Bad
            }
        };
        Ok(Commit {
            id,
            author,
            named,
            is_foreign,
            parents: parents.split_whitespace().count(),
            signer,
        })
    });
    commits.collect()
}
