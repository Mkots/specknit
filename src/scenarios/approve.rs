//! `specknit scenarios approve`: the only place that records a review.

use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufRead, BufReader, Write as _};

use serde::Serialize;

use super::record::Records;
use super::review::Review;
use super::snapshot::Snapshot;
use super::{Context, NamedRequirement, Settings, missing};
use crate::documents::Row;
use crate::error::{Error, Result};
use crate::feature;
use crate::inputs::{Input as Dependency, Kind};
use crate::output::Report;
use crate::project::Project;
use crate::verify::TestState;

/// What a person has to look at before they confirm it.
#[derive(Debug, Serialize)]
pub struct Preview {
    pub feature: String,
    /// `scenarios.md`
    pub file: String,
    pub line: usize,
    pub scenario: String,
    pub id: Option<String>,
    pub kind: String,
    pub contract: String,
    pub projects: Vec<String>,
    pub review_note: String,
    pub requirement: NamedRequirement,
    /// The text of the requirement.
    pub statement: String,
    pub tests: Vec<PreviewedTest>,
    /// What the tests rely on, and the contract.
    pub inputs: Vec<Dependency>,
    /// Open questions about the evidence, such as a test that also stands for
    /// another scenario.
    pub notes: Vec<String>,
    /// An earlier review, and what changed since.
    pub review: Option<Review>,
    /// Names in reviews that fit no scenario any more. They are dropped.
    pub obsolete: Vec<String>,
    #[serde(skip)]
    reviews_file: String,
    #[serde(skip)]
    needs_approval: bool,
    #[serde(skip)]
    snapshot: Snapshot,
    #[serde(skip)]
    replaced: Vec<Snapshot>,
}

#[derive(Debug, Serialize)]
pub struct PreviewedTest {
    pub id: String,
    pub file: String,
    pub line: usize,
    pub name: Vec<String>,
    pub state: Option<TestState>,
    pub source: String,
}

/// What `specknit scenarios approve` wrote.
#[derive(Debug, Serialize)]
pub struct Recorded {
    pub file: String,
    pub scenario: String,
    pub id: Option<String>,
    /// Whether the project wants the file to be signed.
    pub needs_approval: bool,
}

/// Collect what a review of one scenario would be about. It is an error if the
/// scenario cannot be reviewed.
pub fn preview(
    now: &crate::snapshot::Snapshot,
    feature: Option<&str>,
    selector: &str,
    settings: Settings,
) -> Result<Preview> {
    let status = feature::status(&now.project, feature)?;
    let context = Context::load(now, &status, settings)?;
    let context = context.filter(|context| !context.is_missing);
    let context = context.ok_or_else(|| missing(&status))?;
    let row = select(&context.rows, selector)
        .map_err(|reason| Error::usage(format!("{}: {reason}", context.file)))?;
    let refused = |reason: &str| {
        let (file, line) = (&context.file, row.line);
        Error::usage(format!("{file}:{line} cannot be reviewed: {reason}"))
    };
    if !row.applies.eq_ignore_ascii_case("yes") {
        return Err(refused("the column Applies does not say `yes`"));
    }
    if row.tests.is_empty() {
        return Err(refused("it names no test"));
    }
    let subject = context.subject(row);
    let snapshot = subject.snapshot().map_err(|reason| refused(&reason))?;
    let requirement = subject.requirement.map_err(|reason| refused(&reason))?;
    let inputs = subject.inputs.list;
    let scenario = context.scenario(row);
    let tests = subject.tests.into_iter().filter_map(|test| {
        let mut named = scenario.tests.iter();
        let state = named.find(|named| named.id == test.id)?.state;
        let declaration = test.declaration.ok()?;
        Some(PreviewedTest {
            state,
            id: test.id,
            file: test.tag?.0,
            line: declaration.first_line,
            name: declaration.path,
            source: declaration.text,
        })
    });
    let earlier = context.records.as_ref().and_then(|records| records.of(row));
    let replaced = context.obsolete().chain(earlier).cloned().collect();
    Ok(Preview {
        line: row.line,
        scenario: row.name.clone(),
        id: snapshot.id.clone(),
        kind: row.kind.clone(),
        contract: row.contract.clone(),
        projects: row.projects.clone(),
        review_note: row.reviewed.clone(),
        requirement: NamedRequirement::of(requirement),
        statement: requirement.statement.clone(),
        tests: tests.collect(),
        inputs,
        notes: scenario.notes,
        review: scenario.review.filter(|_| earlier.is_some()),
        obsolete: context.obsolete().map(|r| r.scenario.clone()).collect(),
        needs_approval: settings
            .policy
            .is_some_and(|policy| policy.protects(&context.reviews_file)),
        replaced,
        snapshot,
        feature: status.feature.clone(),
        file: context.file,
        reviews_file: context.reviews_file,
    })
}

// [impl:scenario-review/fr-002#1]
fn select<'a>(rows: &'a [Row], selector: &str) -> std::result::Result<&'a Row, String> {
    let selector = selector.split_whitespace().collect::<Vec<_>>().join(" ");
    let fits = |row: &&Row| !selector.is_empty() && (row.id == selector || row.name == selector);
    let found: Vec<&Row> = rows.iter().filter(fits).collect();
    match found[..] {
        [row] => Ok(row),
        [] => {
            let names = rows.iter().map(|row| match row.id.as_str() {
                "" => format!("\n  {}", row.name),
                id => format!("\n  {id}  {}", row.name),
            });
            let names: String = names.collect();
            Err(format!(
                "no scenario is called \"{selector}\"; there are:{names}"
            ))
        }
        _ => {
            let lines: Vec<_> = found.iter().map(|row| row.line.to_string()).collect();
            Err(format!(
                "\"{selector}\" fits the lines {}; add a column ID with a different value for each, and use that",
                lines.join(", ")
            ))
        }
    }
}

// [impl:scenario-review/fr-001#1]
/// Show the preview on the terminal and ask. It is an error if there is none,
/// as for an agent, or if the answer is not yes.
pub fn confirm(preview: &Preview) -> Result<()> {
    let question = "Do these tests check this outcome? Type yes to record your review";
    match ask(&preview.text(), question, "specknit scenarios approve")? {
        true => Ok(()),
        false => Err(Error::usage(
            "the answer was not yes, so nothing was recorded",
        )),
    }
}

/// Show a text to the person at the terminal, and whether they answer yes.
/// `command` is what they have to run if there is no terminal.
pub(crate) fn ask(text: &str, question: &str, command: &str) -> Result<bool> {
    let ask = || -> std::io::Result<String> {
        #[expect(clippy::disallowed_methods, reason = "this is the terminal")]
        let mut terminal = File::options().read(true).write(true).open("/dev/tty")?;
        write!(terminal, "{}\n\n{question}: ", visible(text))?;
        terminal.flush()?;
        let mut answer = String::new();
        BufReader::new(terminal).read_line(&mut answer)?;
        Ok(answer)
    };
    let answer = ask().map_err(|error| {
        Error::usage(format!(
            "cannot ask for the confirmation: {error}; a person has to run `{command}` in a terminal"
        ))
    })?;
    Ok(answer.trim().eq_ignore_ascii_case("yes"))
}

/// A file must not be able to hide a part of itself from the reader.
fn visible(text: &str) -> String {
    let hides = |c: char| {
        (c.is_control() && !matches!(c, '\n' | '\t'))
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
    };
    let mut shown = String::with_capacity(text.len());
    for c in text.chars() {
        if hides(c) {
            shown.extend(c.escape_unicode());
        } else {
            shown.push(c);
        }
    }
    shown
}

/// Record what the preview showed. The caller has to have asked a person, see
/// `confirm`.
pub fn record(project: &Project, preview: &Preview) -> Result<Recorded> {
    // Read again: somebody else can have recorded a review in the meantime.
    let mut records = Records::load(project, &preview.reviews_file)?.unwrap_or_default();
    let new = &preview.snapshot;
    records.reviews.retain(|review| {
        let same = match &new.id {
            Some(_) => review.id == new.id,
            None => review.id.is_none() && review.scenario == new.scenario,
        };
        !same && !preview.replaced.contains(review)
    });
    records.reviews.push(new.clone());
    records.save(project, &preview.reviews_file)?;
    Ok(Recorded {
        file: preview.reviews_file.clone(),
        scenario: preview.scenario.clone(),
        id: preview.id.clone(),
        needs_approval: preview.needs_approval,
    })
}

impl Report for Preview {
    fn text(&self) -> String {
        let mut text = format!("{}:{}\n\n", self.file, self.line);
        let mut field = |name: &str, value: &str| {
            if !value.is_empty() {
                let _ = writeln!(text, "{name:<12} {value}");
            }
        };
        field("scenario", &self.scenario);
        field("ID", self.id.as_deref().unwrap_or_default());
        field("kind", &self.kind);
        field("contract", &self.contract);
        field("projects", &self.projects.join(", "));
        field("reviewed", &self.review_note);
        let requirement = &self.requirement;
        let title = requirement.title.as_deref().unwrap_or_default();
        let (id, file, line) = (&requirement.id, &requirement.file, requirement.line);
        let _ = write!(text, "\n{id}  {title}  {file}:{line}\n");
        for line in self.statement.lines() {
            let _ = writeln!(text, "    {line}");
        }
        for test in &self.tests {
            let state = test.state.map_or("no result", TestState::as_str);
            let (id, file, line) = (&test.id, &test.file, test.line);
            let _ = write!(text, "\n{id}  {file}:{line}  {state}\n");
            for (at, source) in test.source.lines().enumerate() {
                let _ = writeln!(text, "{:>5} | {source}", line + at);
            }
        }
        text.push_str("\nThe tests rely on\n");
        for input in &self.inputs {
            let what = match input.kind {
                Kind::Contract => "the contract ",
                Kind::Code => "the code under test in ",
                _ => "",
            };
            let _ = writeln!(text, "    {what}{}", input.describe());
            let way = input.way();
            if way.len() > 2 {
                let _ = writeln!(text, "        {}", way.join(" → "));
            }
        }
        if self.inputs.is_empty() {
            text.push_str("    nothing else\n");
        }
        let mut notes = self.notes.clone();
        if let Some(review) = &self.review {
            notes.push(format!("the earlier review is {}", review.state.as_str()));
            notes.extend(review.lines());
        }
        let obsolete = self.obsolete.iter();
        notes.extend(obsolete.map(|name| {
            format!("the review of \"{name}\" fits no scenario any more and is dropped")
        }));
        if !notes.is_empty() {
            text.push('\n');
            for note in notes {
                let _ = writeln!(text, "• {note}");
            }
        }
        text.push_str(
            "\nThe content of the code under test and of packages from a registry is not part of the review.",
        );
        text
    }
}

impl Report for Recorded {
    fn text(&self) -> String {
        let (file, scenario) = (&self.file, &self.scenario);
        let next = if self.needs_approval {
            format!("Sign it with `specknit approve {file}`, and commit both files.")
        } else {
            "Commit it together with the tests.".to_string()
        };
        format!("recorded the review of \"{scenario}\" in {file}\n{next}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_hidden_on_the_terminal() {
        let text = "a\n\tb \u{1b}[8mc\u{202e}d\re é";
        assert_eq!(visible(text), "a\n\tb \\u{1b}[8mc\\u{202e}d\\u{d}e é");
    }
}
