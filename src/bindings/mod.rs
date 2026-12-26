//! `bindings.toml` of a feature: which files belong to a requirement although
//! no tag and no import says so.
//!
//! A binding is a claim of a person. It is a reason to look at a requirement
//! after a change, and never evidence for it: the trace does not know the file,
//! and nothing here reaches a verdict about a test or a link.

use std::ops::Range;
use std::path::Path;

use serde::{Deserialize, Serialize};
use toml::Spanned;

use crate::approval::Pattern;
use crate::error::{Error, Result};
use crate::files;
use crate::project::Project;

/// Next to `spec.md`.
pub const FILE: &str = "bindings.toml";

/// How a file belongs to a requirement. Neither is a link of the trace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Relation {
    /// The file is a part of the implementation.
    Ownership,
    /// The implementation relies on the file.
    Dependency,
}

/// Those of all features on one side of a comparison.
#[derive(Debug, Default)]
pub struct Bindings(Vec<Binding>);

#[derive(Debug)]
pub struct Binding {
    /// The `bindings.toml`, from the root of the project.
    pub declared_in: String,
    pub requirements: Vec<Name>,
    pub files: Vec<(Relation, Pattern, usize)>,
}

/// A requirement as written.
#[derive(Debug)]
pub struct Name {
    pub text: String,
    /// The ID without its revision.
    pub key: String,
    pub line: usize,
}

/// A file that belongs to a requirement.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Bound {
    pub relation: Relation,
    pub file: String,
    pub pattern: String,
    pub declared_in: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Document {
    bindings: Vec<Table>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    requirements: Spanned<Vec<Spanned<String>>>,
    #[serde(default)]
    implementation: Vec<Spanned<String>>,
    #[serde(default)]
    inputs: Vec<Spanned<String>>,
}

impl Relation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ownership => "ownership",
            Self::Dependency => "dependency",
        }
    }
}

impl Bound {
    pub fn text(&self) -> String {
        format!("{} {}", self.file, self.claim())
    }

    /// Without the file. Says how it belongs to the requirement, and who says so.
    pub fn claim(&self) -> String {
        let what = match self.relation {
            Relation::Ownership => "implementation",
            Relation::Dependency => "input",
        };
        format!(
            "is bound as {what} (`{}` in {})",
            self.pattern, self.declared_in
        )
    }
}

/// What is wrong with a file, with the line.
pub type Problem = (usize, String);

// [impl:bindings/fr-001#1]
/// Read the file of a feature. `None` if it has none.
pub fn load(
    project: &Project,
    dir: &Path,
    group: &str,
) -> Result<Option<std::result::Result<Vec<Binding>, Problem>>> {
    let path = dir.join(FILE);
    let text = files::read_text_optional(&path)?;
    Ok(text.map(|text| parse(&project.relative(&path), group, &text)))
}

fn parse(declared_in: &str, group: &str, text: &str) -> std::result::Result<Vec<Binding>, Problem> {
    let line = |span: Range<usize>| text[..span.start].matches('\n').count() + 1;
    let document: Document = toml::from_str(text).map_err(|error| {
        let message = error.message().replace('\n', ", ");
        (error.span().map_or(1, line), message)
    })?;
    let mut bindings = Vec::new();
    for table in document.bindings {
        let at = line(table.requirements.span());
        let mut requirements = Vec::new();
        for name in table.requirements.into_inner() {
            let line = line(name.span());
            let text = name.into_inner();
            let key = key(group, &text).ok_or_else(|| {
                let message = format!(
                    "`{text}` is no requirement, expected `FR-001` or `req:{group}/fr-001` without a revision"
                );
                (line, message)
            })?;
            requirements.push(Name { text, key, line });
        }
        let mut files = Vec::new();
        for (relation, patterns) in [
            (Relation::Ownership, table.implementation),
            (Relation::Dependency, table.inputs),
        ] {
            for pattern in patterns {
                let line = line(pattern.span());
                let pattern = Pattern::new(pattern.into_inner(), FILE);
                files.push((relation, pattern.map_err(|message| (line, message))?, line));
            }
        }
        if requirements.is_empty() || files.is_empty() {
            let message = "a binding needs `requirements`, and `implementation` or `inputs`";
            return Err((at, message.to_string()));
        }
        bindings.push(Binding {
            declared_in: declared_in.to_string(),
            requirements,
            files,
        });
    }
    Ok(bindings)
}

/// `FR-001` belongs to the feature with the file.
fn key(group: &str, name: &str) -> Option<String> {
    if name.contains(['#', ' ']) {
        return None;
    }
    if name.starts_with("req:") {
        return Some(name.to_string());
    }
    let (kind, number) = name.split_once('-')?;
    let is_label = ["FR", "SC"].contains(&kind) && number.parse::<u32>().is_ok();
    is_label.then(|| format!("req:{group}/{}", name.to_ascii_lowercase()))
}

impl Bindings {
    /// An error if one of the files cannot be understood.
    pub fn load(project: &Project) -> Result<Self> {
        let mut all = Vec::new();
        for feature in project.features()? {
            // A name without a group is a finding of the lint.
            let Ok(group) = &feature.group else {
                continue;
            };
            match load(project, &feature.dir, group)? {
                Some(Ok(bindings)) => all.extend(bindings),
                Some(Err((line, message))) => {
                    let file = project.relative(&feature.dir.join(FILE));
                    return Err(Error::usage(format!("{file}:{line}: {message}")));
                }
                None => {}
            }
        }
        Ok(Self(all))
    }

    /// Those that name a requirement.
    pub fn for_requirement<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a Binding> {
        let bindings = self.0.iter();
        bindings.filter(move |binding| binding.requirements.iter().any(|name| name.key == key))
    }

    /// Every requirement that has `file`, by its key.
    pub fn of<'a>(&'a self, file: &'a str) -> impl Iterator<Item = (&'a str, Bound)> {
        self.0.iter().flat_map(move |binding| {
            let files = binding.files.iter();
            let files = files.filter(move |(_, pattern, _)| pattern.matches(file));
            files.flat_map(move |(relation, pattern, _)| {
                let names = binding.requirements.iter();
                names.map(move |name| {
                    let bound = Bound {
                        relation: *relation,
                        file: file.to_string(),
                        pattern: pattern.as_str().to_string(),
                        declared_in: binding.declared_in.clone(),
                    };
                    (name.key.as_str(), bound)
                })
            })
        })
    }
}
