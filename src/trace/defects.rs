//! The whole trace of a project at once, with each defect at the requirement
//! that it is about.

use std::collections::HashMap;

use flashtrace::report_json::ItemDocument;

use super::analysis;
use super::evidence::{self, Evidence};
use super::requirements::Requirements;
use crate::error::Result;
use crate::project::Project;

/// What one run of flashtrace says. Paths start at the root of the project.
pub struct Traced {
    pub requirements: Requirements,
    pub evidence: Evidence,
    pub defects: Vec<Defect>,
}

/// A defect or a problem, in the words of flashtrace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Defect {
    /// flashtrace's word for it, or `problem`.
    pub kind: &'static str,
    pub message: String,
    /// The item that has the defect.
    pub item: Option<String>,
    /// The ID of the requirement that it is about, if there is one.
    pub requirement: Option<String>,
    pub file: String,
    pub line: usize,
}

impl Traced {
    pub fn load(project: &Project) -> Result<Self> {
        let traced = analysis::run(project)?;
        let document = traced.document(project.root());
        let requirements = Requirements::of(&traced, project);
        let evidence = evidence::of(&traced, &document);
        let owners = owners(&requirements);
        let mut defects = Vec::new();
        for item in document.items.iter().filter(|item| item.defective) {
            defects.extend(defects_of(item, &owners));
        }
        defects.extend(document.problems.iter().map(|problem| Defect {
            kind: "problem",
            message: problem.message.clone(),
            item: None,
            requirement: None,
            file: slashes(&problem.location.file),
            line: problem.location.line,
        }));
        Ok(Self {
            requirements,
            evidence,
            defects,
        })
    }
}

fn slashes(file: &str) -> String {
    file.replace('\\', "/")
}

/// The requirement behind each definition and each tag, by its key.
fn owners(requirements: &Requirements) -> HashMap<&str, &str> {
    let mut owners = HashMap::new();
    let graph = &requirements.graph;
    let items = requirements.items.iter().enumerate();
    for (_, item) in items.filter(|(index, _)| !graph.is_design(*index)) {
        let id = item.id.as_str();
        owners.insert(item.key.as_str(), id);
        let design = item.design.iter().map(|edge| edge.reference.as_str());
        let linked = item.links.iter().map(|link| link.id.as_str());
        for reference in design.chain(linked) {
            let key = reference.split_once('#').map_or(reference, |(key, _)| key);
            owners.entry(key).or_insert(id);
        }
    }
    owners
}

// [impl:gate/fr-003#1]
fn defects_of(item: &ItemDocument, owners: &HashMap<&str, &str>) -> Vec<Defect> {
    let key = item.id.split_once('#').map_or(&*item.id, |(key, _)| key);
    // a tag that nothing links to still has the path of its requirement
    let path = key.split_once(':').map_or(key, |(_, path)| path);
    let requirement = owners
        .get(key)
        .or_else(|| owners.get(format!("req:{path}").as_str()));
    let defects = item.defects.iter().map(|defect| {
        let place = defect.location.as_ref().unwrap_or(&item.location);
        Defect {
            kind: defect.kind,
            message: defect.message.clone(),
            item: Some(item.id.clone()),
            requirement: requirement.map(|id| id.to_string()),
            file: slashes(&place.file),
            line: place.line,
        }
    });
    defects.collect()
}
