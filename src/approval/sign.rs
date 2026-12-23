//! `specknit approve`: the only place that signs.

use std::path::{Path, PathBuf};

use minisign::{PublicKey, SecretKey, SecretKeyBox};

use super::Checkout;
use super::policy::Policy;
use super::report::{Approvals, ApprovedFile};
use super::scan::scan;
use super::signature::{self, SUFFIX};
use crate::error::{Error, Result};
use crate::files;
use crate::project::Project;

// [impl:approval/fr-003#1]
/// Approve the files, whose paths are absolute. `password` gets the path of
/// the secret key and asks the person for it. Nothing is written unless every
/// file can be approved.
pub fn approve(
    project: &Project,
    policy: Option<&Policy>,
    paths: &[PathBuf],
    secret_key: &Path,
    password: impl FnOnce(&Path) -> Result<String>,
) -> Result<Approvals> {
    let policy = policy.ok_or_else(|| {
        Error::usage("approvals are not enabled in specknit.toml, so there is nothing to approve")
    })?;
    let checkout = Checkout::new(project);
    let found = scan(project.root(), policy)?;
    let mut documents = Vec::new();
    for path in paths {
        let path = project.relative(&files::normalize(path));
        // Writing the signature would follow a link in its place.
        let signature = format!("{path}{SUFFIX}");
        let mut problems = found.problems.iter();
        if let Some(problem) = problems.find(|found| found.path == path || found.path == signature)
        {
            return Err(Error::usage(problem.line()));
        }
        if !found.files.contains(&path) {
            return Err(Error::usage(format!(
                "{path} is not a file that approvals.rules in specknit.toml protects"
            )));
        }
        let file = project.root().join(&path);
        // What is read here is what is signed.
        let content = std::fs::read(&file).map_err(Error::io("read", &file))?;
        documents.push((path, content));
    }

    let key = unlock(project, secret_key, password)?;
    let public = PublicKey::from_secret_key(&key).map_err(|error| unusable(secret_key, &error))?;
    let names = policy.public_keys().filter(|(_, key)| *key == public);
    let names: Vec<&str> = names.map(|(name, _)| name).collect();
    let mut signer = names.first().copied().ok_or_else(|| {
        Error::usage(format!(
            "the key {} is not in approvals.keys of specknit.toml",
            secret_key.display()
        ))
    })?;
    let mut signed = Vec::new();
    for (path, content) in documents {
        let allowed = policy.signers(&path);
        signer = names
            .iter()
            .find(|name| allowed.contains(*name))
            .ok_or_else(|| Error::usage(format!("{signer} may not approve {path}")))?;
        let place = checkout.repository_path(&path);
        let text = signature::sign(&key, policy.place(&place), &content)?;
        signed.push((path, text));
    }
    let mut approved = Vec::new();
    for (path, text) in signed {
        let signature = format!("{path}{SUFFIX}");
        files::replace(project.root(), &project.root().join(&signature), &text)?;
        approved.push(ApprovedFile { path, signature });
    }
    Ok(Approvals {
        signer: signer.to_string(),
        approved,
    })
}

fn unlock(
    project: &Project,
    path: &Path,
    password: impl FnOnce(&Path) -> Result<String>,
) -> Result<SecretKey> {
    let real = path.canonicalize().map_err(Error::io("read", path))?;
    let repository = project.repository_root();
    let repository = repository
        .canonicalize()
        .map_err(Error::io("resolve", repository))?;
    if real.starts_with(&repository) {
        return Err(Error::usage(format!(
            "the secret key {} is inside the repository; move it to a place that others cannot read",
            path.display()
        )));
    }
    let text = std::fs::read_to_string(&real).map_err(Error::io("read", path))?;
    let key = SecretKeyBox::from(text);
    if key.clone().into_unencrypted_secret_key().is_ok() {
        return Err(Error::usage(format!(
            "the secret key {} has no password, so every program could approve with it; set one with `minisign -C -s {}`",
            path.display(),
            path.display()
        )));
    }
    let password = password(path)?;
    key.into_secret_key(Some(password))
        .map_err(|error| unusable(path, &error))
}

fn unusable(path: &Path, error: &minisign::PError) -> Error {
    Error::usage(format!(
        "cannot use the secret key {}: {error}",
        path.display()
    ))
}

/// Where Minisign keeps the secret key, if none is named.
pub fn default_secret_key() -> Result<PathBuf> {
    let dir = match std::env::var_os("MINISIGN_CONFIG_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => std::env::home_dir().unwrap_or_default().join(".minisign"),
    };
    // Minisign 2 uses the second name for its new kind of keys.
    let keys = ["minisign.key", "minisign2.key"].map(|name| dir.join(name));
    match keys.each_ref().map(|key| key.is_file()) {
        [true, true] => Err(Error::usage(format!(
            "there are two secret keys in {}; name one with --secret-key",
            dir.display()
        ))),
        [false, false] => Err(Error::usage(format!(
            "there is no secret key in {}; create one with `minisign -G`, or name one with --secret-key",
            dir.display()
        ))),
        [first, _] => {
            let [one, two] = keys;
            Ok(if first { one } else { two })
        }
    }
}

/// Ask on the terminal. It is an error if there is none, as for an agent.
pub fn ask_password(key: &Path) -> Result<String> {
    rpassword::prompt_password(format!("Password of {}: ", key.display())).map_err(|error| {
        Error::usage(format!(
            "cannot ask for the password: {error}; a reviewer has to run `specknit approve` in a terminal"
        ))
    })
}
