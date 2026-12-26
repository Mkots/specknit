//! `specknit export`: a specification that stands on its own, for a team that
//! must not know where it comes from.
//!
//! `collect` takes the documents that may go along, `clean` removes their
//! history, and `rewrite` numbers them anew. `private` searches the result for
//! names of the studied application, `form` for anything but text, and `check`
//! judges it without any other source. `report` holds the result. Nothing is
//! written before a person has read all of it.

mod check;
mod clean;
mod collect;
mod form;
mod private;
mod report;
mod rewrite;

use std::fs;
use std::path::{Component, Path};

use serde::Serialize;

use crate::approval::{self, Policy};
use crate::baseline;
use crate::error::{Error, Result};
use crate::extract;
use crate::project::Project;
use crate::scenarios::ask;
use crate::snapshot::Snapshot;
use crate::trace::Resolution;

use collect::Collected;
use private::Name;
pub use report::{Checkup, Exported, Handoff};
use rewrite::Names;

/// A document of the handoff.
#[derive(Debug, Clone, Serialize)]
pub struct Document {
    /// In the handoff.
    pub path: String,
    /// In the analysis workspace.
    #[serde(skip)]
    pub source: String,
    pub text: String,
}

/// Something that is not taken along.
#[derive(Debug, Clone, Serialize)]
pub struct LeftOut {
    pub path: String,
    pub reason: String,
}

/// A place that needs a change or a look.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Finding {
    /// In the handoff, or in the analysis workspace if it does not get there.
    pub file: String,
    pub line: Option<usize>,
    pub message: String,
}

impl Finding {
    fn file(file: &str, message: impl Into<String>) -> Self {
        Self {
            file: file.to_string(),
            line: None,
            message: message.into(),
        }
    }
}

pub struct Request<'a> {
    pub project: &'a Project,
    pub baseline: Option<&'a str>,
    /// `None` if the project does not say anything about them.
    pub aliases: Option<&'a [String]>,
    pub policy: Option<&'a Policy>,
}

/// Build the handoff in memory, with everything that stands in its way.
pub fn prepare(request: &Request) -> Result<Handoff> {
    let project = request.project;
    let snapshot = Snapshot::of(project);
    let requirements = snapshot.requirements()?;
    let Collected {
        mut documents,
        mut left_out,
        mut findings,
    } = collect::collect(project)?;
    let (mut hints, mut notes) = (Vec::new(), Vec::new());

    // Their revisions are lost, so a reference to an old one has to be found now.
    for item in &requirements.items {
        let edges = item.dependencies.iter().chain(&item.design);
        for edge in edges.filter(|edge| edge.resolution == Resolution::RevisionMismatch) {
            findings.push(Finding {
                file: edge.file.clone(),
                line: Some(edge.line),
                message: format!(
                    "{} needs {}, which has another revision",
                    item.id, edge.reference
                ),
            });
        }
    }
    findings.extend(approvals(request, &documents)?);

    let names = Names::new(project, &documents, requirements);
    let mut finished = Vec::new();
    for mut document in documents.drain(..) {
        let text = match document.path.rsplit('/').next() {
            Some("scenarios.md") if rewrite::feature_dir(&document.path).is_some() => {
                left_out.push(LeftOut {
                    path: document.source.clone(),
                    reason: "everything but the scenarios that apply".to_string(),
                });
                clean::scenarios(&document, &names, &mut findings)
            }
            Some("edges.md") if rewrite::feature_dir(&document.path).is_some() => {
                left_out.push(LeftOut {
                    path: document.source.clone(),
                    reason: "everything but the accepted edge cases".to_string(),
                });
                clean::edges(&document, &names, &mut findings)
            }
            name => {
                // Findings about the source need its lines, so they come first.
                let mut problems = Vec::new();
                document.text = names.rewrite(&document, &mut problems);
                if name == Some("spec.md") {
                    let kept = clean::spec(&mut document, &mut left_out);
                    // What is left out can refer to anything.
                    problems.retain(|found| found.line.is_none_or(|line| kept.contains(&line)));
                }
                findings.append(&mut problems);
                Some(document.text.clone())
            }
        };
        if let Some(text) = text {
            document.text = text;
            finished.push(document);
        }
    }
    check::fill_in(&mut finished)?;
    if !finished
        .iter()
        .any(|document| document.path.starts_with(".specify/"))
    {
        notes.push(
            "there is no constitution and no accepted decision, so the target has no constraints"
                .to_string(),
        );
    }

    let private = private_names(request, &mut findings)?;
    findings.extend(private::search(&finished, &private));
    let compared = compare(request, &mut findings, &mut notes)?;
    let mut checked = check::check(&finished)?;
    findings.append(&mut checked.findings);
    hints.append(&mut checked.hints);
    Ok(Handoff::new(
        finished,
        left_out,
        findings,
        hints,
        notes,
        checked.requirements,
        compared,
    ))
}

/// The aliases, and what the ledger quotes from the application.
fn private_names(request: &Request, findings: &mut Vec<Finding>) -> Result<Vec<Name>> {
    let candidates = extract::candidates(request.project)?;
    if candidates.is_some() && request.aliases.is_none() {
        findings.push(Finding::file(
            "specknit.toml",
            "name the studied application, its domains and its repositories in `aliases` of [export]",
        ));
    }
    let candidates = candidates.unwrap_or_default();
    let mut names: Vec<String> = request.aliases.unwrap_or_default().to_vec();
    for candidate in &candidates {
        names.extend(private::identifiers(&candidate.evidence));
    }
    names.sort();
    names.dedup();
    // An alias without a letter would find nothing and look clean.
    for name in names.iter().filter(|name| Name::new(name).is_none()) {
        let message = format!("\"{name}\" in `aliases` of [export] has nothing to search for");
        findings.push(Finding::file("specknit.toml", message));
    }
    let snapshot = Snapshot::of(request.project);
    let requirements = snapshot.requirements()?;
    for candidate in &candidates {
        let id = &candidate.requirement;
        if candidate.decision != "approved" && requirements.find(id).is_some() {
            findings.push(Finding {
                file: extract::EVIDENCE.to_string(),
                line: Some(candidate.line),
                message: format!("{id} is not approved"),
            });
        }
    }
    Ok(names.iter().filter_map(|name| Name::new(name)).collect())
}

/// Hold the target against its baseline, and return the name of that.
fn compare(
    request: &Request,
    findings: &mut Vec<Finding>,
    notes: &mut Vec<String>,
) -> Result<Option<String>> {
    let names = baseline::names(request.project)?;
    let name = match (request.baseline, &names[..]) {
        (Some(name), _) => name.to_string(),
        (None, [name]) => name.clone(),
        (None, []) => {
            notes.push(
                "there is no baseline, so nothing shows whether a requirement got lost".to_string(),
            );
            return Ok(None);
        }
        (None, names) => {
            return Err(Error::usage(format!(
                "there are several baselines; choose one with --baseline: {}",
                names.join(", ")
            )));
        }
    };
    let diff = baseline::diff(request.project, &name)?;
    let unexplained = diff.unexplained().into_iter();
    let file = baseline::snapshot::file(&name);
    findings.extend(unexplained.map(|message| Finding::file(&file, message)));
    let raised = diff.requirements.iter().filter(|item| item.same_revision);
    notes.extend(
        raised.map(|item| format!("{}: the text changed at the same revision", item.line())),
    );
    Ok(Some(name))
}

/// Protected documents without a valid signature.
fn approvals(request: &Request, documents: &[Document]) -> Result<Vec<Finding>> {
    let project = request.project;
    let Some(report) = approval::check(project, project.root(), request.policy, None)? else {
        return Ok(Vec::new());
    };
    let is_taken = |path: &str| {
        let mut sources = documents.iter().map(|document| document.source.as_str());
        sources.any(|source| Path::new(source).starts_with(path) || path.starts_with(source))
    };
    let problems = report.problems.iter();
    let problems = problems.filter(|problem| is_taken(&problem.path));
    let finding = |problem: &approval::Problem| {
        Finding::file(
            &problem.path,
            format!("it is not approved: {}", problem.reason),
        )
    };
    Ok(problems.map(finding).collect())
}

// [impl:export/fr-011#1]
/// Show every document on the terminal and ask. It is an error if there is no
/// terminal, as for an agent, or if the answer is not yes.
pub fn confirm(handoff: &Handoff) -> Result<()> {
    let question = "Did you read all of it, and is it free of any reference, even an indirect one, to the \
                    application that was studied, such as copied texts? Type yes to export";
    match ask(&handoff.for_review(), question, "specknit export")? {
        true => Ok(()),
        false => Err(Error::usage(
            "the answer was not yes, so nothing was exported",
        )),
    }
}

// [impl:export/fr-009#1]
/// Whether a handoff can be written to `out`, before anybody reads it.
pub fn check_target(project: &Project, out: &Path) -> Result<()> {
    let refused = |reason: &str| {
        let out = out.display();
        Error::usage(format!("cannot export to {out}: {reason}"))
    };
    if !matches!(out.components().next_back(), Some(Component::Normal(_))) {
        return Err(refused("name the new directory"));
    }
    let parent = out.parent().unwrap_or(out);
    let parent = parent
        .canonicalize()
        .map_err(|_| refused("the directory above it does not exist"))?;
    let root = project.repository_root();
    let root = root.canonicalize().map_err(Error::io("resolve", root))?;
    if parent.starts_with(&root) {
        return Err(refused("it is inside of this repository, which is private"));
    }
    match out.symlink_metadata() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(Error::io("read", out)(error)),
        Ok(found) if !found.is_dir() => Err(refused("it exists and is not a directory")),
        Ok(_) => {
            let mut entries = fs::read_dir(out).map_err(Error::io("read", out))?;
            match entries.next() {
                None => Ok(()),
                Some(_) => Err(refused("it is not empty")),
            }
        }
    }
}

/// Write the documents to a new directory, which appears with all of them or
/// not at all.
#[expect(
    clippy::disallowed_methods,
    reason = "`check_target` demands a directory outside of the project"
)]
pub fn write(project: &Project, handoff: &Handoff, out: &Path) -> Result<Exported> {
    if !handoff.ok {
        return Err(Error::usage(
            "the documents have findings, so nothing was exported",
        ));
    }
    check_target(project, out)?;
    let parent = out.parent().unwrap_or(out);
    let write = || {
        let mut builder = tempfile::Builder::new();
        builder.prefix(".specknit-");
        #[cfg(unix)]
        builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o777));
        let dir = builder.tempdir_in(parent)?;
        for document in &handoff.documents {
            let file = dir.path().join(&document.path);
            fs::create_dir_all(file.parent().unwrap_or(dir.path()))?;
            fs::write(&file, &document.text)?;
        }
        // An empty directory is replaced, and any other is an error.
        if out.is_dir() {
            fs::remove_dir(out)?;
        }
        fs::rename(dir.path(), out)
    };
    write().map_err(Error::io("export to", out))?;
    Ok(Exported::new(out, handoff))
}

/// Check a directory with exported documents without any other source.
pub fn check(dir: &Path) -> Result<Checkup> {
    let (documents, mut findings) = check::read(dir)?;
    let mut checked = check::check(&documents)?;
    findings.append(&mut checked.findings);
    let documents = documents.into_iter().map(|document| document.path);
    Ok(Checkup::new(
        documents.collect(),
        findings,
        checked.hints,
        checked.requirements,
    ))
}
