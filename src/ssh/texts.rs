//! Signatures of texts, as `ssh-keygen -Y` makes them, with the key that Git signs
//! commits with.

use std::io::{Seek, Write};
use std::path::Path;
use std::process::{Command, Output, Stdio};

use tempfile::NamedTempFile;

use super::{Git, HINT, Members, Signer, allowed_signers};
use crate::error::{Error, Result};

const PROGRAM: &str = "ssh-keygen";

// [impl:change-review/fr-004-signature#1]
/// Sign a text. `namespace` says what for, so that nobody can use the signature for
/// something else.
pub fn sign(git: &Git, namespace: &str, text: &str) -> Result<String> {
    let setting = |args: &[&str]| {
        let value = git(&[&["config"], args].concat()).ok()?;
        let value = String::from_utf8_lossy(&value).trim().to_string();
        (!value.is_empty()).then_some(value)
    };
    let refused = |why: String| Error::usage(format!("nothing can be signed: {why}; {HINT}"));
    if setting(&["--get", "gpg.format"]).as_deref() != Some("ssh") {
        return Err(refused("Git does not use SSH keys here".to_string()));
    }
    let key = setting(&["--type=path", "--get", "user.signingkey"])
        .ok_or_else(|| refused("Git has no key".to_string()))?;
    let program = setting(&["--type=path", "--get", "gpg.ssh.program"]);
    let program = program.unwrap_or_else(|| PROGRAM.to_string());
    // The public key itself, whose other half an agent has.
    let literal = key.strip_prefix("key::");
    let literal = literal.or_else(|| key.starts_with("ssh-").then_some(&key));
    let file = literal
        .map(|key| temporary(&format!("{key}\n")))
        .transpose()?;
    let path = file.as_ref().map(|file| file.path().display().to_string());
    let mut args = vec!["-Y", "sign", "-n", namespace, "-f"];
    args.push(path.as_deref().unwrap_or(&key));
    if literal.is_some() {
        args.push("-U");
    }
    let output = run(&program, &args, text)?;
    let signature = String::from_utf8_lossy(&output.stdout).into_owned();
    if !output.status.success() || signature.is_empty() {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(refused(message));
    }
    Ok(signature)
}

/// Whose key signed a text for this purpose.
pub fn verify(members: &Members, namespace: &str, text: &str, signature: &str) -> Result<Signer> {
    let allowed = allowed_signers(members, namespace)?;
    let allowed = allowed.path().display().to_string();
    let file = temporary(signature)?;
    let file = file.path().display().to_string();
    let found = run(
        PROGRAM,
        &["-Y", "find-principals", "-s", &file, "-f", &allowed],
        "",
    )?;
    let found = String::from_utf8_lossy(&found.stdout).into_owned();
    if let Some(name) = found
        .lines()
        .next()
        .filter(|name| members.contains_key(*name))
    {
        let options = ["-f", &allowed, "-I", name, "-n", namespace, "-s", &file];
        let checked = run(PROGRAM, &[&["-Y", "verify"], &options[..]].concat(), text)?;
        return Ok(match checked.status.success() {
            true => Signer::Member(name.to_string()),
            false => Signer::Bad,
        });
    }
    let options = ["-Y", "check-novalidate", "-n", namespace, "-s", &file];
    let checked = run(PROGRAM, &options, text)?;
    if !checked.status.success() {
        return Ok(Signer::Bad);
    }
    // `Good "<namespace>" signature with ED25519 key SHA256:...`
    let answer = String::from_utf8_lossy(&checked.stdout);
    let key = answer.split_whitespace().last().unwrap_or_default();
    Ok(Signer::Unknown(key.to_string()))
}

fn temporary(text: &str) -> Result<NamedTempFile> {
    let failed = |error| Error::io("write", &std::env::temp_dir())(error);
    let mut file = NamedTempFile::new().map_err(failed)?;
    file.write_all(text.as_bytes()).map_err(failed)?;
    file.flush().map_err(failed)?;
    Ok(file)
}

fn run(program: &str, args: &[&str], input: &str) -> Result<Output> {
    let failed = |error| Error::io("run", Path::new(program))(error);
    // A file instead of a pipe: the program may answer before it has read everything.
    let mut file = tempfile::tempfile().map_err(failed)?;
    file.write_all(input.as_bytes()).map_err(failed)?;
    file.rewind().map_err(failed)?;
    let mut command = Command::new(program);
    let output = command
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::from(file));
    output.output().map_err(failed)
}
