//! SSH signatures of people whose keys the settings list: those of commits, which
//! Git makes and checks, and those of texts. Nothing here talks to another machine.

mod commits;
mod texts;

use std::collections::BTreeMap;
use std::io::Write as _;
use std::process::{Command, Stdio};

use tempfile::NamedTempFile;

use crate::error::{Error, Result};

pub use commits::{Commit, log, signers};
pub use texts::{sign, verify};

/// What to do if nothing can be signed.
pub const HINT: &str = "set `gpg.format` to `ssh` and `user.signingkey` to your SSH key, and see that `ssh-keygen` is installed";

/// Runs `git` with these arguments in a repository, and returns its output.
pub type Git<'a> = dyn Fn(&[&str]) -> Result<Vec<u8>> + Sync + 'a;

/// The public SSH keys of each person, by name.
pub type Members = BTreeMap<String, Vec<String>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signer {
    Member(String),
    /// A good signature with a key that belongs to nobody.
    Unknown(String),
    /// The signature does not fit, or cannot be checked.
    Bad,
    None,
}

// [impl:change-review/fr-004-purpose#1]
/// The list that `ssh-keygen` reads. A signature for another purpose, which is its
/// namespace, does not count.
fn allowed_signers(members: &Members, namespace: &str) -> Result<NamedTempFile> {
    let failed = |error| Error::io("write", &std::env::temp_dir())(error);
    let mut allowed = NamedTempFile::new().map_err(failed)?;
    for (name, keys) in members {
        for key in keys {
            writeln!(allowed, "{name} namespaces=\"{namespace}\" {key}").map_err(failed)?;
        }
    }
    Ok(allowed)
}

/// Without the program, no signature is good, and that must not look like the
/// fault of somebody.
fn check_program(what: &str) -> Result<()> {
    let mut command = Command::new("ssh-keygen");
    command.arg("-?").stdin(Stdio::null());
    let started = command.stdout(Stdio::null()).stderr(Stdio::null()).status();
    started.map(drop).map_err(|error| {
        Error::usage(format!(
            "{what} cannot be checked, because ssh-keygen cannot run: {error}"
        ))
    })
}
