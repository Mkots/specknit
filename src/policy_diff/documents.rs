//! What else decides about the checks: scenarios, edge cases, reviews, bindings,
//! ignore files, and files that specknit does not understand.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::report::{Change, Direction};
use crate::approval::{self, Pattern};
use crate::bindings::{self, Binding, Relation};
use crate::documents::{Row, scenarios};
use crate::edges;
use crate::error::Result;
use crate::files;
use crate::git;
use crate::ident::group_for_dir;
use crate::project::Project;
use Direction::{Changed, Strengthened, Weakened};

/// One file on both sides. Empty where it does not exist.
struct Document {
    file: String,
    before: String,
    after: String,
    changes: Vec<Change>,
}

// [impl:policy-diff/fr-002#3]
/// The files that differ from `commit`.
pub fn compare(project: &Project, commit: &str) -> Result<Vec<Change>> {
    let mut changes = Vec::new();
    for file in git::changed_since(project, commit)?.keys() {
        let name = file.rsplit('/').next().unwrap_or(file);
        let of_feature = file.starts_with("specs/");
        let check: fn(&mut Document) = match name {
            "scenarios.md" if of_feature => Document::scenarios,
            "edges.md" if of_feature => Document::edges,
            "reviews.json" if of_feature => Document::reviews,
            bindings::FILE if of_feature => Document::bindings,
            "editorial.json" => Document::confirmations,
            ".gitignore" | ".ignore" | ".specknitignore" => Document::ignored,
            _ if decides(file, name) => Document::unknown,
            _ => continue,
        };
        let before = git::content_in(project, commit, file)?.unwrap_or_default();
        let after = files::read_optional(&project.root().join(file))?.unwrap_or_default();
        let mut document = Document {
            file: file.clone(),
            before: String::from_utf8_lossy(&before).into_owned(),
            after: String::from_utf8_lossy(&after).into_owned(),
            changes: Vec::new(),
        };
        check(&mut document);
        changes.extend(document.changes);
    }
    Ok(changes)
}

// [impl:policy-diff/fr-003#1]
/// Whether a file that specknit does not understand decides what runs.
fn decides(file: &str, name: &str) -> bool {
    const RUNNERS: [&str; 5] = [
        "playwright.config",
        "vitest.config",
        "vitest.workspace",
        "vite.config",
        "jest.config",
    ];
    file.starts_with(".github/workflows/")
        || file.starts_with(".gitlab-ci")
        || file.ends_with(".config/nextest.toml")
        || RUNNERS.iter().any(|runner| {
            name.strip_prefix(runner)
                .is_some_and(|rest| rest.starts_with('.'))
        })
}

impl Document {
    fn add(
        &mut self,
        direction: Direction,
        code: &'static str,
        subject: String,
        [before, after]: [Option<String>; 2],
        line: Option<usize>,
    ) {
        self.changes.push(Change {
            direction,
            code,
            subject,
            before,
            after,
            profiles: Vec::new(),
            file: self.file.to_string(),
            line,
        });
    }

    /// The file is different, and that is all there is to say.
    fn unknown(&mut self) {
        self.add(Changed, "file", self.file.to_string(), [None, None], None);
    }

    /// Both sides of a table, or `None` if one cannot be read. The other
    /// commands say what is wrong with it.
    fn tables<T>(
        &mut self,
        parse: fn(&str) -> std::result::Result<Vec<T>, String>,
    ) -> Option<[Vec<T>; 2]> {
        let read = |text: &str| match text.is_empty() {
            true => Ok(Vec::new()),
            false => parse(text),
        };
        match (read(&self.before), read(&self.after)) {
            (Ok(before), Ok(after)) => Some([before, after]),
            _ => {
                self.unknown();
                None
            }
        }
    }

    fn scenarios(&mut self) {
        let Some([before, after]) = self.tables(scenarios) else {
            return;
        };
        let applies = |row: &Row| row.applies.eq_ignore_ascii_case("yes");
        for old in before.iter().filter(|row| applies(row)) {
            let name = format!("the scenario \"{}\"", old.name);
            let new = after.iter().find(|new| match old.id.is_empty() {
                true => new.name == old.name,
                false => new.id == old.id,
            });
            let Some(new) = new else {
                let sides = [Some(name), None];
                self.add(
                    Weakened,
                    "scenarios.removed",
                    "scenarios".to_string(),
                    sides,
                    None,
                );
                continue;
            };
            let line = Some(new.line);
            if !applies(new) {
                let sides = ["applies", "does not apply"].map(|text| Some(text.to_string()));
                self.add(Weakened, "scenarios.not_applicable", name, sides, line);
                continue;
            }
            for (code, what, old, new) in [
                ("scenarios.tests", "test", &old.tests, &new.tests),
                (
                    "scenarios.projects",
                    "project",
                    &old.projects,
                    &new.projects,
                ),
            ] {
                for (direction, list, other) in [(Weakened, old, new), (Strengthened, new, old)] {
                    for entry in list.iter().filter(|entry| !other.contains(entry)) {
                        let entry = Some(format!("the {what} `{entry}`"));
                        let sides = match direction {
                            Weakened => [entry, None],
                            _ => [None, entry],
                        };
                        self.add(direction, code, name.clone(), sides, line);
                    }
                }
            }
            if old.requirement != new.requirement {
                let sides = [old, new].map(|row| Some(row.requirement.clone()));
                self.add(Changed, "scenarios.requirement", name, sides, line);
            }
        }
    }

    fn edges(&mut self) {
        let Some([before, after]) = self.tables(edges::table::parse) else {
            return;
        };
        let dropped = |decision: &str| matches!(decision, "dismissed" | "not applicable");
        for old in before.iter().filter(|case| !dropped(&case.decision)) {
            let name = format!("the case \"{}\"", old.name);
            let mut same = after.iter().filter(|new| new.name == old.name);
            match same.next() {
                None => {
                    let sides = [Some(name), None];
                    self.add(Weakened, "edges.removed", "edges".to_string(), sides, None);
                }
                Some(new) if dropped(&new.decision) => {
                    let sides = [old, new].map(|case| Some(case.decision.clone()));
                    self.add(Weakened, "edges.dropped", name, sides, Some(new.line));
                }
                Some(_) => {}
            }
        }
        let known: BTreeSet<&str> = before.iter().map(|case| case.name.as_str()).collect();
        let new = after
            .iter()
            .filter(|case| !known.contains(case.name.as_str()));
        for case in new.filter(|case| dropped(&case.decision)) {
            let subject = format!("the case \"{}\"", case.name);
            let sides = [None, Some(format!("the decision \"{}\"", case.decision))];
            self.add(Changed, "edges.dismissed", subject, sides, Some(case.line));
        }
    }

    /// Who recorded one is only known if the file is signed.
    fn reviews(&mut self) {
        let of = |text: &str| -> Option<Vec<Value>> {
            if text.is_empty() {
                return Some(Vec::new());
            }
            let value: Value = serde_json::from_str(text).ok()?;
            value.get("reviews")?.as_array().cloned()
        };
        let (Some(before), Some(after)) = (of(&self.before), of(&self.after)) else {
            return self.unknown();
        };
        let name = |review: &Value| review["scenario"].as_str().unwrap_or_default().to_string();
        let names = |list: &[Value]| -> BTreeSet<String> { list.iter().map(name).collect() };
        let (old, new) = (names(&before), names(&after));
        for review in after.iter().filter(|review| !before.contains(review)) {
            let recorded = Some(format!("a review of \"{}\"", name(review)));
            let subject = "reviews".to_string();
            self.add(Changed, "reviews.recorded", subject, [None, recorded], None);
        }
        for gone in old.difference(&new) {
            let sides = [Some(format!("the review of \"{gone}\"")), None];
            self.add(
                Weakened,
                "reviews.removed",
                "reviews".to_string(),
                sides,
                None,
            );
        }
    }

    /// A change of a bound file selects the requirement, so a file less means that
    /// nobody looks.
    fn bindings(&mut self) {
        let dir = self.file.rsplit('/').nth(1).unwrap_or_default();
        // Without a group, no command reads the file.
        let Ok(group) = group_for_dir(dir) else {
            return self.unknown();
        };
        let read = |text: &str| bindings::parse(&self.file, &group, text);
        let (Ok(before), Ok(after)) = (read(&self.before), read(&self.after)) else {
            return self.unknown();
        };
        let (old, new) = (bound(&before), bound(&after));
        let keys: BTreeSet<&str> = old.keys().chain(new.keys()).copied().collect();
        for key in keys {
            let name = format!("the binding of `{key}`");
            let none = Files::new();
            let [old, new] = [&old, &new].map(|side| side.get(key).unwrap_or(&none));
            for (direction, own, other) in [(Weakened, old, new), (Strengthened, new, old)] {
                let rest: Vec<&Pattern> = other.values().map(|(pattern, ..)| *pattern).collect();
                for (text, (pattern, _, line)) in own {
                    // Others can bind the same files.
                    if other.contains_key(text) || !approval::has_path(pattern, &[pattern], &rest) {
                        continue;
                    }
                    let entry = Some(format!("`{text}`"));
                    let (sides, line) = match direction {
                        Weakened => ([entry, None], None),
                        _ => ([None, entry], Some(*line)),
                    };
                    self.add(direction, "bindings", name.clone(), sides, line);
                }
            }
            for (text, (_, before, _)) in old {
                if let Some((_, after, line)) = new.get(text)
                    && before != after
                {
                    let subject = format!("{name}: `{text}`");
                    let sides = [before, after].map(|relations| {
                        let relations = relations.iter().map(|relation| relation.role());
                        Some(relations.collect::<Vec<_>>().join(" and "))
                    });
                    // It selects the requirement either way.
                    self.add(Changed, "bindings.relation", subject, sides, Some(*line));
                }
            }
        }
    }

    fn confirmations(&mut self) {
        let subject = "confirmed editorial changes".to_string();
        self.add(Changed, "editorial", subject, [None, None], None);
    }

    /// Lines with `!` bring files back.
    fn ignored(&mut self) {
        fn patterns(text: &str) -> Vec<(usize, &str)> {
            let lines = text.lines().map(str::trim_end).enumerate();
            lines
                .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'))
                .collect()
        }
        let (before, after) = (self.before.clone(), self.after.clone());
        let (before, after) = (patterns(&before), patterns(&after));
        let has = |list: &[(usize, &str)], pattern: &str| list.iter().any(|(_, p)| *p == pattern);
        let subject = "ignored files";
        let direction = |pattern: &str| match pattern.starts_with('!') {
            true => Strengthened,
            false => Weakened,
        };
        for (at, pattern) in after.iter().filter(|(_, pattern)| !has(&before, pattern)) {
            let sides = [None, Some(format!("`{pattern}`"))];
            let code = "ignored";
            self.add(
                direction(pattern),
                code,
                subject.to_string(),
                sides,
                Some(at + 1),
            );
        }
        for (_, pattern) in before.iter().filter(|(_, pattern)| !has(&after, pattern)) {
            let sides = [Some(format!("`{pattern}`")), None];
            let direction = direction(pattern).reversed();
            self.add(direction, "ignored", subject.to_string(), sides, None);
        }
        // The last pattern that fits a file counts, so with `!` the order matters.
        let shared = |list: &[(usize, &str)], other: &[(usize, &str)]| -> Vec<String> {
            let shared = list.iter().filter(|(_, pattern)| has(other, pattern));
            shared.map(|(_, pattern)| (*pattern).to_string()).collect()
        };
        let (old, new) = (shared(&before, &after), shared(&after, &before));
        if old != new && new.iter().any(|pattern| pattern.starts_with('!')) {
            let sides = [old, new].map(|patterns| Some(format!("`{}`", patterns.join("`, `"))));
            let code = "ignored.order";
            self.add(Weakened, code, subject.to_string(), sides, None);
        }
    }
}

/// The bound files of a requirement by the text of their pattern, with the line.
type Files<'a> = BTreeMap<&'a str, (&'a Pattern, BTreeSet<Relation>, usize)>;

/// By the key of the requirement.
fn bound(bindings: &[Binding]) -> BTreeMap<&str, Files<'_>> {
    let mut found: BTreeMap<&str, Files> = BTreeMap::new();
    for binding in bindings {
        for name in &binding.requirements {
            let own = found.entry(&name.key).or_default();
            for (relation, pattern, line) in &binding.files {
                let new = || (pattern, BTreeSet::new(), *line);
                let (_, relations, _) = own.entry(pattern.as_str()).or_insert_with(new);
                relations.insert(*relation);
            }
        }
    }
    found
}
