//! The brief as Markdown.

use super::{Brief, ConstitutionState, Evidence, Item, Subject};
use crate::memory::{Decision, StackEntry};
use crate::output::Report;
use crate::publish::markdown::{code, place, prose};
use crate::scaffold::templates::without_comments;

// [impl:brief/fr-007#1]
/// Text of the project as a block quote, which it cannot end.
fn quote(text: &str) -> Vec<String> {
    let lines = text.lines().map(|line| {
        // A single carriage return would start a line without the mark.
        let line: String = line
            .chars()
            .map(|c| if c.is_control() && c != '\t' { ' ' } else { c })
            .collect();
        format!("> {line}").trim_end().to_string()
    });
    lines.collect()
}

/// flashtrace reads an ID at the start of an entry, so a word comes first.
fn item(word: &str, item: &Item) -> String {
    let title = item
        .title
        .as_deref()
        .map_or(String::new(), |title| format!(" {}", prose(title)));
    let removed = if item.removed { ", removed" } else { "" };
    let place = place(&item.file, Some(item.line));
    format!("- {word} {}{title} at {place}{removed}", code(&item.id))
}

fn way(path: &[String]) -> String {
    let path: Vec<_> = path.iter().map(|id| code(id)).collect();
    path.join(" → ")
}

fn evidence(entry: &Evidence) -> String {
    let requirements: Vec<_> = entry.requirements.iter().map(|id| code(id)).collect();
    let state = if entry.outdated {
        ", **made for another revision**"
    } else {
        ""
    };
    let result = entry.result.map_or(String::new(), |result| {
        format!(", result: {}", result.as_str())
    });
    format!(
        "- At {}: {} for {}{state}{result}",
        place(&entry.file, Some(entry.line)),
        code(&entry.id),
        requirements.join(", ")
    )
}

/// An entry of the stack, with the current lines of its evidence.
fn technology(found: &StackEntry) -> String {
    let entry = &found.entry;
    let evidence = entry.evidence.iter().map(|evidence| {
        let mut text = place(&evidence.target, evidence.line);
        if let Some(current) = &evidence.text {
            text += &format!(": {}", code(current));
        }
        if let Some(problem) = &evidence.problem {
            text += &format!(" (**broken**: {})", prose(problem));
        }
        text
    });
    let evidence: Vec<_> = evidence.collect();
    let evidence = if evidence.is_empty() {
        "no evidence".to_string()
    } else {
        evidence.join(", ")
    };
    format!(
        "- Technology for {}: {} at {}; {evidence} ({})",
        prose(&entry.area),
        prose(&entry.technology),
        place(entry.file, Some(entry.line)),
        prose(&found.reasons.join("; "))
    )
}

/// A decision, with its text as a quote if it is in force.
fn decision(decision: &Decision) -> Vec<String> {
    let mut lines = vec![format!(
        "- Decision {} {}, **{}**{} at {} ({})",
        code(&decision.id),
        prose(&decision.title),
        decision.status_text(),
        prose(&decision.outlook()),
        code(&decision.file),
        prose(&decision.reasons.join("; "))
    )];
    if let Some(text) = &decision.text {
        // hints of the template are not part of the decision
        let text = without_comments(text);
        lines.push(String::new());
        lines.extend(quote(text.trim()));
        lines.push(String::new());
    }
    lines
}

impl Brief {
    fn heading(&self) -> String {
        match &self.subject {
            Subject::Feature { group } => format!("# Brief: feature {}", code(group)),
            Subject::Requirements { names } => {
                let names: Vec<_> = names.iter().map(|name| code(name)).collect();
                format!("# Brief: {}", names.join(", "))
            }
            Subject::Changes { base, merge_base } => format!(
                "# Brief: changes since {}, the merge base with {}",
                code(merge_base.get(..12).unwrap_or(merge_base)),
                code(base)
            ),
        }
    }

    fn rules(&self) -> Vec<String> {
        let rules = &self.constitution;
        let mut lines = vec!["## Constitution".to_string(), String::new()];
        let file = code(rules.file);
        lines.push(match rules.state {
            ConstitutionState::Missing => format!("{file} is missing."),
            _ if rules.lines < rules.total_lines => format!(
                "Excerpt of {file}: the first {} of {} lines. Read the rest there.",
                rules.lines, rules.total_lines
            ),
            _ => format!("All of {file}:"),
        });
        if rules.state == ConstitutionState::Unfinished {
            lines.push("It still has placeholders, so nobody finished it.".to_string());
        }
        if !rules.text.is_empty() {
            lines.push(String::new());
            lines.extend(quote(&rules.text));
        }
        lines
    }

    fn missing_evidence(&self) -> Vec<String> {
        let gaps = self.gaps.iter().map(|entry| {
            let labels = entry.gaps.iter().map(|gap| gap.label().to_string());
            let mut parts: Vec<_> = labels.collect();
            if !entry.missing.is_empty() {
                let missing: Vec<_> = entry.missing.iter().map(|id| code(id)).collect();
                parts.push(format!("nothing for {}", missing.join(", ")));
            }
            if let Some(reason) = &entry.not_approved {
                parts.push(format!("not approved: {}", prose(reason)));
            }
            format!("- For {}: {}", code(&entry.id), parts.join("; "))
        });
        let files = self.untraced_files.iter();
        let files = files.map(|file| {
            format!(
                "- File {} changed and has no link to a requirement, so its effect is unknown",
                code(file)
            )
        });
        let results = self.unusable_results.iter();
        let results =
            results.map(|reason| format!("- Results that do not count: {}", prose(reason)));
        gaps.chain(files).chain(results).collect()
    }
}

impl Report for Brief {
    fn text(&self) -> String {
        let mut lines = vec![self.heading(), String::new(), self.notice.to_string()];
        lines.push(String::new());
        lines.extend(self.rules());
        let mut part = |title: &str, entries: Vec<String>| {
            if !entries.is_empty() {
                lines.extend([String::new(), format!("## {title}"), String::new()]);
                lines.extend(entries);
            }
        };

        let focus = self.focus.iter().map(|focus| {
            let reasons: Vec<_> = focus.reasons.iter().map(|r| code(&r.text())).collect();
            let entry = item("Requirement", &focus.item);
            format!("{entry} ({}: {})", focus.basis.as_str(), reasons.join("; "))
        });
        let mut focus: Vec<_> = focus.collect();
        let is_omitted = self.omitted.iter().any(|omitted| omitted.list == "focus");
        if focus.is_empty() && !is_omitted {
            focus.push("No requirement is linked to this.".to_string());
        }
        part("What this is about", focus);

        let affected = self.affected.iter().map(|affected| {
            let (basis, depth) = (affected.basis.as_str(), affected.depth);
            let entry = item(&format!("**{basis}**, distance {depth}:"), &affected.item);
            format!("{entry}, by {}", way(&affected.path))
        });
        part("What relies on it", affected.collect());
        let dependencies = self.dependencies.iter().map(|dependency| {
            let word = format!("Distance {}:", dependency.depth);
            let entry = item(&word, &dependency.item);
            format!("{entry}, by {}", way(&dependency.path))
        });
        part("What it relies on", dependencies.collect());
        part("Missing or doubtful evidence", self.missing_evidence());
        let mut decisions: Vec<_> = self.decisions.iter().flat_map(decision).collect();
        if decisions.last().is_some_and(String::is_empty) {
            decisions.pop();
        }
        let problems = self.memory.problems.iter();
        decisions.extend(problems.map(|problem| format!("- Not readable: {}", prose(problem))));
        part("Decisions", decisions);
        part("Technologies", self.stack.iter().map(technology).collect());
        part("Tests", self.tests.iter().map(evidence).collect());
        part("Code", self.code.iter().map(evidence).collect());
        let bindings = self.bindings.iter().map(|bound| {
            let patterns: Vec<_> = bound.patterns.iter().map(|p| code(p)).collect();
            format!(
                "- For {}, {}: {} ({})",
                code(&bound.id),
                bound.relation.as_str(),
                patterns.join(", "),
                code(&bound.declared_in)
            )
        });
        part(
            "Bound files, which are a claim and no evidence",
            bindings.collect(),
        );
        let links = self.links.iter();
        let links = links.map(|link| format!("- Link: {}", code(&link.text())));
        part("References, as they are written", links.collect());
        let changed = self.changed_files.iter();
        let changed = changed.map(|entry| {
            let change = format!("{:?}", entry.change);
            format!("- {change} {}", code(&entry.file))
        });
        part("Changed files", changed.collect());

        let mut texts = Vec::new();
        for text in &self.requirements {
            if !texts.is_empty() {
                texts.push(String::new());
            }
            texts.push(format!("Text of {} ({}):", code(&text.id), text.status));
            if !text.statement.is_empty() {
                texts.push(String::new());
                texts.extend(quote(&text.statement));
            }
        }
        part("Requirements", texts);

        let mut left_out = Vec::new();
        for omitted in &self.omitted {
            let list = omitted.list.replace('_', " ");
            let (count, total) = (omitted.count, omitted.total);
            left_out.push(format!("- {count} of {total} entries of: {list}"));
        }
        if !left_out.is_empty() {
            left_out.push(
                "- To see them, raise `--max-bytes`, ask for a single requirement, or use \
                 `specknit query`, `impact` or `matrix`"
                    .to_string(),
            );
        }
        if self.limits.more_beyond_depth {
            left_out.push("- Paths that are longer than `--depth`".to_string());
        }
        if let Some(unrelated) = self.memory.unrelated() {
            left_out.push(format!(
                "- {}. See `specknit stack` and `specknit adr list`",
                prose(&unrelated)
            ));
        }
        part("Left out", left_out);
        lines.join("\n")
    }
}
