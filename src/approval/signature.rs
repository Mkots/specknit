//! One approval: a Minisign signature whose trusted comment names the place
//! that it was made for.

use std::collections::BTreeSet;
use std::io::Cursor;

use minisign::{PublicKey, SecretKey, SignatureBox};

use super::policy::Policy;
use crate::error::{Error, Result};

/// Appended to the name of the approved file.
pub const SUFFIX: &str = ".minisig";

/// The place that a signature is for.
#[derive(Debug, Clone, Copy)]
pub struct Place<'a> {
    pub project: &'a str,
    /// From the root of the repository, with `/`.
    pub path: &'a str,
}

impl Place<'_> {
    // [impl:approval/fr-004#1]
    /// The path is last, because only it can contain spaces.
    pub fn trusted_comment(self) -> String {
        format!(
            "specknit approval v1 project:{} path:{}",
            self.project, self.path
        )
    }
}

/// Sign the content of a file. The result is the text of the `.minisig` file.
pub fn sign(key: &SecretKey, place: Place, content: &[u8]) -> Result<String> {
    let refused = |error: minisign::PError| {
        Error::usage(format!(
            "cannot sign {}: {error}",
            place.path.escape_debug()
        ))
    };
    let public = PublicKey::from_secret_key(key).map_err(refused)?;
    let comment = place.trusted_comment();
    let signature = minisign::sign(
        Some(&public),
        key,
        Cursor::new(content),
        Some(&comment),
        Some("specknit approval"),
    );
    signature.map(SignatureBox::into_string).map_err(refused)
}

// [impl:approval/fr-005#1]
/// The name of the signer, or the reason why the signature does not count.
/// `allowed` has the names of those who may approve this file.
pub fn verify<'a>(
    policy: &'a Policy,
    allowed: &BTreeSet<&str>,
    place: Place,
    content: &[u8],
    signature: &[u8],
) -> std::result::Result<&'a str, String> {
    let signature = std::str::from_utf8(signature)
        .map_err(|error| error.to_string())
        .and_then(|text| SignatureBox::from_string(text).map_err(|error| error.to_string()))
        .map_err(|error| format!("the signature cannot be read: {error}"))?;
    if !signature.is_prehashed() {
        return Err(
            "the signature has the legacy format of Minisign; approve the file again".to_string(),
        );
    }
    let same_id: Vec<_> = policy
        .public_keys()
        .filter(|(_, key)| key.keynum() == signature.keynum())
        .collect();
    if same_id.is_empty() {
        return Err("signed with a key that is not in approvals.keys".to_string());
    }
    let fits = |key: &PublicKey| {
        minisign::verify(key, &signature, Cursor::new(content), true, false, false).is_ok()
    };
    // One key can have several names.
    let signers: Vec<&str> = same_id
        .into_iter()
        .filter(|(_, key)| fits(key))
        .map(|(name, _)| name)
        .collect();
    let Some(first) = signers.first() else {
        return Err(
            "the signature does not fit the content; the file changed after its approval"
                .to_string(),
        );
    };
    let comment = signature.trusted_comment().unwrap_or_default();
    if comment != place.trusted_comment() {
        return Err(format!(
            "the signature was made for another place: its comment is `{}`, expected `{}`",
            comment.escape_debug(),
            place.trusted_comment()
        ));
    }
    let signer = signers.iter().find(|name| allowed.contains(*name));
    signer
        .copied()
        .ok_or_else(|| format!("signed by {first}, who may not approve this file"))
}
