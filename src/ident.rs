//! Requirement IDs and the feature groups they live in.
//!
//! An ID is `<kind>:<group>/<name>#<revision>`. flashtrace owns that grammar;
//! this module adds the convention on top of it (a feature directory
//! `specs/001-login` owns the group `login`) and explains *why* a text is not
//! an ID, which flashtrace never does: it skips such text silently.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

/// Put in front of a slug that starts with a digit, because flashtrace wants
/// every ID segment to start with a letter.
const DIGIT_PREFIX: &str = "f-";

/// A parsed, valid ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Id {
    pub kind: String,
    /// `None` for an ungrouped ID such as `req:login#1`.
    pub group: Option<String>,
    pub name: String,
    pub revision: String,
}

impl Id {
    /// Parses a full ID with a concrete revision: what flashtrace accepts as
    /// a definition, and nothing else.
    pub fn parse(text: &str) -> Result<Self, IdError> {
        let (kind, rest) = text.split_once(':').ok_or(IdError::MissingKind)?;
        if kind.is_empty() || !kind.chars().all(|c| c.is_ascii_alphabetic()) {
            return Err(IdError::BadKind(kind.to_string()));
        }
        let (path, revision) = rest.split_once('#').ok_or(IdError::MissingRevision)?;
        for segment in path.split('/') {
            check_segment(segment)?;
        }
        let layers: Vec<&str> = revision.split('.').collect();
        let numeric = |layer: &&str| !layer.is_empty() && layer.bytes().all(|b| b.is_ascii_digit());
        if layers.len() > 3 || !layers.iter().all(numeric) {
            return Err(IdError::BadRevision(revision.to_string()));
        }
        let (group, name) = match path.rsplit_once('/') {
            Some((group, name)) => (Some(group.to_string()), name),
            None => (None, path),
        };
        Ok(Self {
            kind: kind.to_string(),
            group,
            name: name.to_string(),
            revision: revision.to_string(),
        })
    }

    /// The ID without its revision, e.g. `req:login/fr-001`.
    pub fn key(&self) -> String {
        match &self.group {
            Some(group) => format!("{}:{group}/{}", self.kind, self.name),
            None => format!("{}:{}", self.kind, self.name),
        }
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{}", self.key(), self.revision)
    }
}

/// Why a text is not a valid ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdError {
    MissingKind,
    BadKind(String),
    EmptySegment,
    SegmentStart(String),
    SegmentChar(String, char),
    MissingRevision,
    BadRevision(String),
}

impl fmt::Display for IdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingKind => write!(f, "the kind is missing, expected e.g. \"req:\""),
            Self::BadKind(kind) => write!(f, "the kind \"{kind}\" may contain letters only"),
            Self::EmptySegment => write!(f, "a group or name is empty"),
            Self::SegmentStart(segment) => write!(f, "\"{segment}\" must start with a letter"),
            Self::SegmentChar(segment, c) => write!(
                f,
                "\"{segment}\" contains {c:?}; only ASCII letters, digits, '_', '.' and '-' are allowed"
            ),
            Self::MissingRevision => write!(f, "the revision is missing, expected e.g. \"#1\""),
            Self::BadRevision(revision) => write!(
                f,
                "the revision \"{revision}\" must be one to three numbers separated by dots"
            ),
        }
    }
}

impl std::error::Error for IdError {}

fn check_segment(segment: &str) -> Result<(), IdError> {
    let first = segment.chars().next().ok_or(IdError::EmptySegment)?;
    let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-');
    if let Some(c) = segment.chars().find(|&c| !allowed(c)) {
        return Err(IdError::SegmentChar(segment.to_string(), c));
    }
    if !first.is_ascii_alphabetic() {
        return Err(IdError::SegmentStart(segment.to_string()));
    }
    Ok(())
}

/// A name from which no group can be derived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupError {
    pub name: String,
}

impl fmt::Display for GroupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "cannot derive an ID group from \"{}\"; use ASCII letters, digits and '-'",
            self.name
        )
    }
}

impl std::error::Error for GroupError {}

/// The group for a feature slug that carries no number: `login` gives `login`,
/// `2fa` gives `f-2fa`.
pub fn group_for_slug(slug: &str) -> Result<String, GroupError> {
    let mut group = slug.to_ascii_lowercase();
    if group.starts_with(|c: char| c.is_ascii_digit()) {
        group.insert_str(0, DIGIT_PREFIX);
    }
    match check_segment(&group) {
        Ok(()) => Ok(group),
        Err(_) => Err(GroupError {
            name: slug.to_string(),
        }),
    }
}

/// The group for a feature directory name: `001-login` gives `login`,
/// `20260319-143022-login` gives `login`, `001-2fa` gives `f-2fa`.
pub fn group_for_dir(dir_name: &str) -> Result<String, GroupError> {
    group_for_slug(strip_number(dir_name)).map_err(|_| GroupError {
        name: dir_name.to_string(),
    })
}

/// Drops the `NNN-` or `YYYYMMDD-HHMMSS-` prefix of a feature directory name.
fn strip_number(dir_name: &str) -> &str {
    let after_digits = |text: &'_ str, exact: Option<usize>| -> Option<usize> {
        let digits = text.bytes().take_while(u8::is_ascii_digit).count();
        let long_enough = exact.map_or(digits >= 3, |len| digits == len);
        (long_enough && text[digits..].starts_with('-')).then_some(digits + 1)
    };
    if let Some(date) = after_digits(dir_name, Some(8))
        && let Some(time) = after_digits(&dir_name[date..], Some(6))
    {
        return &dir_name[date + time..];
    }
    after_digits(dir_name, None).map_or(dir_name, |len| &dir_name[len..])
}

/// A directory below `specs/` and the group it owns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureGroup {
    pub dir: PathBuf,
    pub group: Result<String, GroupError>,
}

/// All feature directories below `specs_dir`, sorted by name. A missing
/// `specs_dir` has no features. Hidden directories are not features.
pub fn feature_groups(specs_dir: &Path) -> io::Result<Vec<FeatureGroup>> {
    let entries = match std::fs::read_dir(specs_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut features = Vec::new();
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || !entry.path().is_dir() {
            continue;
        }
        features.push(FeatureGroup {
            dir: entry.path(),
            group: group_for_dir(&name),
        });
    }
    features.sort_by(|a, b| a.dir.cmp(&b.dir));
    Ok(features)
}

/// The feature directory that already owns `group`, if any. Call this before
/// creating a feature: two features may not share a group.
pub fn group_owner(specs_dir: &Path, group: &str) -> io::Result<Option<PathBuf>> {
    let features = feature_groups(specs_dir)?;
    Ok(features
        .into_iter()
        .find(|feature| feature.group.as_deref() == Ok(group))
        .map(|feature| feature.dir))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directory_names_map_to_groups() {
        for (dir, group) in [
            ("001-login", "login"),
            ("1234-login", "login"),
            ("20260319-143022-login", "login"),
            ("001-2fa", "f-2fa"),
            ("001-404-page", "f-404-page"),
            ("001-User-Auth", "user-auth"),
            ("login", "login"),
            ("2fa", "f-2fa"),
        ] {
            assert_eq!(group_for_dir(dir).as_deref(), Ok(group), "{dir}");
        }
    }

    #[test]
    fn a_slug_keeps_its_leading_number() {
        assert_eq!(group_for_slug("404-page").as_deref(), Ok("f-404-page"));
    }

    #[test]
    fn unusable_names_have_no_group() {
        for dir in ["", "001-", "001-вход", "001-a b", "001--x"] {
            assert!(group_for_dir(dir).is_err(), "{dir}");
        }
    }

    #[test]
    fn parses_the_parts_of_an_id() {
        let id = Id::parse("req:auth/login/fr-001#1.2").unwrap();
        assert_eq!(id.group.as_deref(), Some("auth/login"));
        assert_eq!(id.name, "fr-001");
        assert_eq!(id.key(), "req:auth/login/fr-001");
        assert_eq!(id.to_string(), "req:auth/login/fr-001#1.2");
        assert_eq!(Id::parse("req:login#1").unwrap().group, None);
    }

    #[test]
    fn explains_why_an_id_is_invalid() {
        use IdError::*;
        for (text, error) in [
            ("login/fr-001#1", MissingKind),
            ("req2:login#1", BadKind("req2".into())),
            ("req:001-login/fr-001#1", SegmentStart("001-login".into())),
            ("req:login/#1", EmptySegment),
            ("req:lo gin/a#1", SegmentChar("lo gin".into(), ' ')),
            ("req:login/fr-001", MissingRevision),
            ("req:login/fr-001#", BadRevision("".into())),
            ("req:login/fr-001#v1", BadRevision("v1".into())),
            ("req:login/fr-001#1.2.3.4", BadRevision("1.2.3.4".into())),
        ] {
            assert_eq!(Id::parse(text), Err(error), "{text}");
        }
    }

    #[test]
    fn finds_the_owner_of_a_group() {
        let root = tempfile::tempdir().unwrap();
        let specs = root.path().join("specs");
        assert_eq!(group_owner(&specs, "login").unwrap(), None);
        std::fs::create_dir_all(specs.join("001-login")).unwrap();
        std::fs::write(specs.join("002-notes"), "a file, not a feature").unwrap();
        let owner = group_owner(&specs, "login").unwrap();
        assert_eq!(owner, Some(specs.join("001-login")));
        assert_eq!(group_owner(&specs, "notes").unwrap(), None);
    }
}
