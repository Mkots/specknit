//! The private table next to a baseline: what was removed, renamed or split.

use crate::error::{Error, Result};
use crate::extract::{key, keys};
use crate::files;
use crate::project::Project;
use crate::scenarios::table::{plain, records};

use super::snapshot::DIR;

pub const TEXT: &str = "\
# Decisions about the baseline [NAME]

**Private**: this file stays in the analysis workspace. `specknit export` never takes it along.

What became of requirements that `specknit baseline diff [NAME]` does not find any more. Everything else needs no line here.

| Baseline | Scenario | Decision | Target | Reason | Decided by | Absence |
|----------|----------|----------|--------|--------|------------|---------|

- **Baseline**: the ID of the requirement in the baseline, without a revision.
- **Scenario**: the name of a scenario, if only this one was removed and the requirement stays.
- **Decision**: `removed`, `renamed` or `split`.
- **Target**: the new ID or IDs, separated by commas, for `renamed` and `split`.
- **Reason** and **Decided by**: a removal needs both.
- **Absence**: for `specknit parity`, the ID of the test that shows that a removed behaviour is gone, or `not observable`.
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Removed,
    Renamed,
    Split,
}

#[derive(Debug, Clone)]
pub struct Decision {
    pub line: usize,
    pub requirement: String,
    /// Empty if it is about the whole requirement.
    pub scenario: String,
    pub kind: Kind,
    pub target: Vec<String>,
    pub reason: String,
    pub decided_by: String,
    pub absence: String,
}

/// `.specify/baselines/<name>.md`
pub fn file(name: &str) -> String {
    format!("{DIR}/{name}.md")
}

// [impl:baseline/fr-005#1]
/// The decisions that count, and what is wrong with the others.
pub fn load(project: &Project, name: &str) -> Result<(Vec<Decision>, Vec<String>)> {
    let file = file(name);
    let Some(text) = files::read_text_optional(&project.root().join(&file))? else {
        return Ok((Vec::new(), Vec::new()));
    };
    let columns = [
        "baseline",
        "scenario",
        "decision",
        "target",
        "reason",
        "decided by",
        "absence",
    ];
    let records =
        records(&text, &columns).map_err(|reason| Error::usage(format!("{file}: {reason}")))?;
    let mut decisions: Vec<Decision> = Vec::new();
    let mut problems = Vec::new();
    for record in records {
        let cell = |name: &str| {
            let cell = record.cells.iter().find(|(column, _)| column == name);
            cell.map_or("", |(_, cell)| cell.as_str())
        };
        let mut problem = |text: String| problems.push(format!("{file}:{}: {text}", record.line));
        let kind = match plain(cell("decision")).to_lowercase().as_str() {
            "removed" => Kind::Removed,
            "renamed" => Kind::Renamed,
            "split" => Kind::Split,
            other => {
                problem(format!("the decision \"{other}\" is unknown"));
                continue;
            }
        };
        let decision = Decision {
            line: record.line,
            requirement: key(cell("baseline")),
            scenario: cell("scenario").to_string(),
            kind,
            target: keys(cell("target")),
            reason: cell("reason").to_string(),
            decided_by: cell("decided by").to_string(),
            absence: plain(cell("absence")),
        };
        let id = &decision.requirement;
        if kind == Kind::Removed && (decision.reason.is_empty() || decision.decided_by.is_empty()) {
            problem(format!("the removal of {id} needs a reason and a name"));
        } else if kind == Kind::Renamed && decision.target.len() != 1 {
            problem(format!("{id} was renamed, so there has to be one target"));
        } else if kind == Kind::Split && decision.target.len() < 2 {
            problem(format!(
                "{id} was split, so there have to be several targets"
            ));
        } else if kind != Kind::Removed && !decision.scenario.is_empty() {
            problem("a scenario can only be removed".to_string());
        } else if decisions
            .iter()
            .any(|d| d.requirement == *id && d.scenario == decision.scenario)
        {
            problem(format!("{id} has a decision already"));
        } else {
            decisions.push(decision);
        }
    }
    Ok((decisions, problems))
}
