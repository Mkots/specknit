//! Who may approve which files: the table `approvals` of `specknit.toml`.

use std::collections::{BTreeMap, BTreeSet};

use minisign::PublicKey;
use serde::Serialize;

/// A complete and valid policy. There is none if approvals are not enabled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Policy {
    /// Part of each approval, so that it counts in this project only.
    pub project: String,
    /// Public keys in Base64, by the name of the signer.
    pub keys: BTreeMap<String, String>,
    pub rules: Vec<Rule>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Rule {
    /// Patterns of paths from the root of the project.
    pub paths: Vec<Pattern>,
    pub signers: Vec<String>,
}

impl Policy {
    // [impl:approval/fr-002#1]
    /// The error is a message for the user, without the name of the file.
    pub fn new(
        project: Option<String>,
        keys: BTreeMap<String, String>,
        rules: Vec<(Vec<String>, Vec<String>)>,
    ) -> Result<Self, String> {
        let project = project.ok_or("approvals is enabled without a `project`")?;
        let allowed = |c: char| c.is_ascii_alphanumeric() || "._-/".contains(c);
        if project.is_empty() || !project.chars().all(allowed) {
            return Err(format!(
                "invalid approvals.project `{project}`, expected letters, digits, `.`, `_`, `-` and `/`"
            ));
        }
        for (name, key) in &keys {
            public_key(key).map_err(|error| {
                format!("approvals.keys.{name} is not a Minisign public key: {error}")
            })?;
        }
        if rules.is_empty() {
            return Err("approvals is enabled without `[[approvals.rules]]`".to_string());
        }
        let rules = rules.into_iter().map(|(paths, signers)| {
            if paths.is_empty() || signers.is_empty() {
                return Err("a rule of approvals needs `paths` and `signers`".to_string());
            }
            if let Some(name) = signers.iter().find(|name| !keys.contains_key(*name)) {
                return Err(format!("the signer `{name}` has no key in approvals.keys"));
            }
            let paths = paths.into_iter();
            let paths = paths.map(|path| Pattern::new(path, "approvals.rules"));
            Ok(Rule {
                paths: paths.collect::<Result<_, _>>()?,
                signers,
            })
        });
        Ok(Self {
            project,
            rules: rules.collect::<Result<_, _>>()?,
            keys,
        })
    }

    pub fn patterns(&self) -> impl Iterator<Item = &Pattern> {
        self.rules.iter().flat_map(|rule| &rule.paths)
    }

    pub fn protects(&self, path: &str) -> bool {
        self.patterns().any(|pattern| pattern.matches(path))
    }

    /// The names of those who may approve `path`, by any rule that matches.
    pub fn signers(&self, path: &str) -> BTreeSet<&str> {
        let rules = self.rules.iter();
        rules
            .filter(|rule| rule.paths.iter().any(|pattern| pattern.matches(path)))
            .flat_map(|rule| rule.signers.iter().map(String::as_str))
            .collect()
    }

    /// Every key with the name of its signer.
    pub(super) fn public_keys(&self) -> impl Iterator<Item = (&str, PublicKey)> {
        self.keys.iter().map(|(name, key)| {
            let key = public_key(key).expect("the keys were checked when the policy was made");
            (name.as_str(), key)
        })
    }
}

fn public_key(text: &str) -> Result<PublicKey, String> {
    PublicKey::from_base64(text).map_err(|error| error.to_string())
}

/// `*` matches within a name, and `**` any number of directories.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Pattern(String);

impl Pattern {
    /// `setting` is where the pattern comes from.
    pub fn new(pattern: String, setting: &str) -> Result<Self, String> {
        let valid = |part: &str| {
            !matches!(part, "" | "." | "..")
                && !part.contains(['\\', '?', '[', ']', '{', '}', '!'])
                && (part == "**" || !part.contains("**"))
        };
        if pattern.split('/').all(valid) {
            return Ok(Self(pattern));
        }
        Err(format!(
            "invalid pattern `{pattern}` in {setting}, expected a path from the root of the \
             project, in which `*` stands for a part of a name and `**` for directories"
        ))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn matches(&self, path: &str) -> bool {
        matches(&self.parts(), &path.split('/').collect::<Vec<_>>(), false)
    }

    /// Whether something below the directory `dir` can match.
    pub fn reaches(&self, dir: &str) -> bool {
        matches(&self.parts(), &dir.split('/').collect::<Vec<_>>(), true)
    }

    fn parts(&self) -> Vec<&str> {
        self.0.split('/').collect()
    }
}

/// With `above`, the path may also end before the pattern does.
fn matches(pattern: &[&str], path: &[&str], above: bool) -> bool {
    match (pattern, path) {
        ([], []) => !above,
        ([], _) => false,
        (_, []) if above => true,
        (["**", rest @ ..], _) => {
            matches(rest, path, above)
                || matches!(path, [_, below @ ..] if matches(pattern, below, above))
        }
        (_, []) => false,
        ([part, rest @ ..], [name, below @ ..]) => {
            name_matches(part, name) && matches(rest, below, above)
        }
    }
}

fn name_matches(pattern: &str, name: &str) -> bool {
    let Some((start, rest)) = pattern.split_once('*') else {
        return pattern == name;
    };
    let Some(mut name) = name.strip_prefix(start) else {
        return false;
    };
    let (middle, end) = rest.rsplit_once('*').unwrap_or(("", rest));
    for part in middle.split('*') {
        let Some(at) = name.find(part) else {
            return false;
        };
        name = &name[at + part.len()..];
    }
    name.ends_with(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(text: &str) -> Pattern {
        Pattern::new(text.to_string(), "a test").unwrap()
    }

    #[test]
    fn a_star_stays_within_a_name() {
        for (text, path, expected) in [
            ("specs/*/spec.md", "specs/001-auth/spec.md", true),
            ("specs/*/spec.md", "specs/spec.md", false),
            ("specs/*/spec.md", "specs/a/b/spec.md", false),
            ("specs/*/spec.md", "specs/a/spec.md.bak", false),
            ("a*b*c", "abc", true),
            ("a*b*c", "axxbxxc", true),
            ("a*b*c", "ac", false),
            ("a*a", "a", false),
            ("a**b/x", "", false),
            ("**/spec.md", "spec.md", true),
            ("**/spec.md", "a/b/spec.md", true),
            ("specs/**", "specs/a/b", true),
            ("specs/**/*.md", "specs/a.md", true),
            ("specs/**/*.md", "docs/a.md", false),
        ] {
            let Ok(pattern) = Pattern::new(text.to_string(), "a test") else {
                assert!(!expected, "{text}");
                continue;
            };
            assert_eq!(pattern.matches(path), expected, "{text} {path}");
        }
    }

    #[test]
    fn a_directory_is_reached_if_a_file_in_it_can_match() {
        for (text, dir, expected) in [
            ("specs/*/spec.md", "specs", true),
            ("specs/*/spec.md", "specs/a", true),
            ("specs/*/spec.md", "specs/a/b", false),
            ("specs/*/spec.md", "docs", false),
            ("specs/**/x.md", "specs/a/b/c", true),
            ("specs/**", "specs", true),
            ("README.md", "README.md", false),
        ] {
            assert_eq!(pattern(text).reaches(dir), expected, "{text} {dir}");
        }
    }

    #[test]
    fn what_is_no_pattern_is_refused() {
        for text in [
            "", "/a", "a/", "a//b", "../a", "./a", "a**", "[ab]", "a?", "!a", "a\\b",
        ] {
            assert!(Pattern::new(text.to_string(), "a test").is_err(), "{text}");
        }
    }
}
