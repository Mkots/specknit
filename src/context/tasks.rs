//! The tasks in `tasks.md`, with the metadata that their lines give.

use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use crate::documents::hidden_lines;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Task {
    pub id: String,
    pub done: bool,
    /// The whole line after the ID, and the indented lines below it.
    pub text: String,
    /// In `tasks.md`.
    pub line: usize,
    /// Only where tasks of several features meet: the `tasks.md` of the task.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tasks_file: Option<String>,
    /// Marked with `[P]`.
    pub parallel: bool,
    /// Such as `US1`.
    pub story: Option<String>,
    /// The heading of the phase.
    pub phase: Option<String>,
    /// Paths that the text names, as written.
    pub files: Vec<String>,
    /// Names without a directory that no file has yet. Each could be a new file
    /// in the root, or something else, such as `Node.js`.
    #[serde(skip)]
    pub possible_files: Vec<String>,
    pub requirements: Vec<Reference>,
    /// The IDs in `(depends on login/T001, T002)`. One of another feature has
    /// the ID group of that feature in front.
    pub prerequisites: Vec<String>,
    /// Prerequisites in another form.
    #[serde(skip)]
    pub unread_prerequisites: Vec<Unread>,
    /// What the line does not say: `phase`, `files` or `requirements`.
    pub unknown: Vec<&'static str>,
}

/// A requirement that a task names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reference {
    /// The ID without its revision.
    #[serde(rename = "id")]
    pub key: String,
    /// `None` for a label such as `FR-001`.
    pub revision: Option<String>,
}

/// Text about prerequisites that is not a list of task IDs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    pub text: String,
    /// It has a task ID, so somebody meant one.
    pub names_task: bool,
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is a valid constant")
}

// [impl:context/fr-003#1]
/// Every task of the document. `group` completes labels such as `FR-001`, and
/// `root` decides about names that could be a file.
pub fn parse(text: &str, group: &str, root: &Path) -> Vec<Task> {
    static TASK: LazyLock<Regex> =
        LazyLock::new(|| regex(r"^\s*[-*]\s+\[([ xX])\]\s+(T\d+)\b[:.]?\s*(.*)$"));
    static PHASE: LazyLock<Regex> = LazyLock::new(|| regex(r"^##\s+(.*\S)"));

    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    let mut phase: Option<String> = None;
    let mut tasks: Vec<Task> = Vec::new();
    // whether indented lines still belong to the last task
    let mut open = false;
    for (index, hidden) in hidden_lines(&lines).into_iter().enumerate() {
        let line = &lines[index];
        if hidden {
            continue;
        }
        if let Some(m) = PHASE.captures(line) {
            let heading = m[1].to_string();
            let is_phase = heading.to_ascii_lowercase().starts_with("phase");
            phase = is_phase.then_some(heading);
            open = false;
        } else if let Some(m) = TASK.captures(line) {
            open = true;
            tasks.push(Task {
                id: m[2].to_string(),
                done: &m[1] != " ",
                text: m[3].trim().to_string(),
                line: index + 1,
                tasks_file: None,
                parallel: false,
                story: None,
                phase: phase.clone(),
                files: Vec::new(),
                possible_files: Vec::new(),
                requirements: Vec::new(),
                prerequisites: Vec::new(),
                unread_prerequisites: Vec::new(),
                unknown: Vec::new(),
            });
        } else if open && line.starts_with([' ', '\t']) && !line.trim().is_empty() {
            let task = tasks.last_mut().expect("a task is open");
            task.text += "\n";
            task.text += line.trim();
        } else {
            open = false;
        }
    }
    for task in &mut tasks {
        task.read_metadata(group, root);
    }
    tasks
}

/// The ID of the task in a line, and the line without the state of its box.
pub fn without_box(line: &str) -> Option<(&str, String)> {
    static BOX: LazyLock<Regex> =
        LazyLock::new(|| regex(r"^(\s*[-*]\s+\[)[ xX](\]\s+(T\d+)\b.*)$"));
    let found = BOX.captures(line)?;
    let id = found.get(3)?.as_str();
    Some((id, format!("{} {}", &found[1], &found[2])))
}

/// The lines of checkboxes that are no tasks, because they have no ID.
/// Indented ones belong to a task.
pub fn without_id(text: &str) -> Vec<(usize, String)> {
    static CHECKBOX: LazyLock<Regex> =
        LazyLock::new(|| regex(r"^[-*]\s+\[[ xX]\]\s+(?P<text>.*)$"));
    static ID: LazyLock<Regex> = LazyLock::new(|| regex(r"^T\d+\b"));

    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    let visible = hidden_lines(&lines).into_iter().enumerate();
    let visible = visible.filter(|(_, hidden)| !hidden);
    let boxes = visible.filter_map(|(index, _)| {
        let text = CHECKBOX.captures(&lines[index])?["text"].trim().to_string();
        (!ID.is_match(&text)).then_some((index + 1, text))
    });
    boxes.collect()
}

impl Task {
    /// Name the task for a plan of several features: `login/T001`.
    pub fn qualify(&mut self, group: &str) {
        self.id = format!("{group}/{}", self.id);
        for id in &mut self.prerequisites {
            if !id.contains('/') {
                *id = format!("{group}/{id}");
            }
        }
    }

    /// Phases run in order, except that different stories do not wait for each
    /// other.
    pub fn comes_after_phase_of(&self, other: &Self) -> bool {
        let independent =
            self.story.is_some() && other.story.is_some() && self.story != other.story;
        other.line < self.line && other.phase != self.phase && !independent
    }

    fn read_metadata(&mut self, group: &str, root: &Path) {
        static MARKER: LazyLock<Regex> = LazyLock::new(|| regex(r"^\s*\[(P|US\d+)\]"));

        let mut rest = self.text.as_str();
        while let Some(m) = MARKER.captures(rest) {
            match &m[1] {
                "P" => self.parallel = true,
                story => self.story = Some(story.to_string()),
            }
            rest = &rest[m[0].len()..];
        }
        (self.files, self.possible_files) = files(rest, root);
        self.requirements = references(rest, group);
        (self.prerequisites, self.unread_prerequisites) = prerequisites(rest, group);
        let known = [
            ("phase", self.phase.is_some()),
            ("files", !self.files.is_empty()),
            ("requirements", !self.requirements.is_empty()),
        ];
        let unknown = known.into_iter().filter(|(_, known)| !known);
        self.unknown = unknown.map(|(name, _)| name).collect();
    }
}

/// The paths in a text, and the names that could be new files.
fn files(text: &str, root: &Path) -> (Vec<String>, Vec<String>) {
    static NAME: LazyLock<Regex> =
        LazyLock::new(|| regex(r"^\.?[\w-]+(?:\.[\w-]+)*\.[A-Za-z]\w*$|^\.[A-Za-z][\w-]*$"));
    static LINES: LazyLock<Regex> = LazyLock::new(|| regex(r":\d+(?:-\d+)?$"));
    let mut files: Vec<String> = Vec::new();
    let mut possible: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        let word = word
            .trim_start_matches(['`', '(', '"', '\''])
            .trim_end_matches(['`', ')', '"', '\'', ',', ';', ':', '.']);
        let word = word.strip_prefix("./").unwrap_or(word);
        // `src/login.rs:12`
        let word = &word[..LINES.find(word).map_or(word.len(), |lines| lines.start())];
        if word.is_empty() || word.contains([':', '#', '<', '>', '`']) || word.starts_with('/') {
            continue;
        }
        let name = word.rsplit('/').next().unwrap_or(word);
        let looks_like_path =
            word.contains('/') && (name.is_empty() || name.trim_start_matches('.').contains('.'));
        let is_path = looks_like_path || (word.contains(['/', '.']) && root.join(word).exists());
        let abbreviation = matches!(word, "e.g" | "i.e");
        let found = if is_path {
            &mut files
        } else if NAME.is_match(word) && !abbreviation {
            &mut possible
        } else {
            continue;
        };
        if !found.iter().any(|file| file == word) {
            found.push(word.to_string());
        }
    }
    (files, possible)
}

// [impl:task-graph/fr-001#2]
// [impl:project-plan/fr-001#1]
/// The task IDs in `(depends on login/T001, T002)`, and what is written
/// otherwise. Prose without a task ID counts only in parentheses. `own` is the
/// ID group of the feature, which its own tasks do not need.
fn prerequisites(text: &str, own: &str) -> (Vec<String>, Vec<Unread>) {
    static PHRASE: LazyLock<Regex> = LazyLock::new(|| regex(r"(?i)\bdepend(?:s|ing)?\s+on\b"));
    static LIST: LazyLock<Regex> = LazyLock::new(|| {
        let id = r"(?:[a-z][a-z0-9_.-]*/)?T\d+";
        regex(&format!(
            r"(?i)^:?\s*{id}(?:(?:\s*,\s*(?:and\s+)?|\s+and\s+){id})*$"
        ))
    });
    static ID: LazyLock<Regex> =
        LazyLock::new(|| regex(r"(?i)(?:\b(?P<group>[a-z][a-z0-9_.-]*)/)?\b(?P<id>T\d+)\b"));

    let mut ids: Vec<String> = Vec::new();
    let mut unread = Vec::new();
    for phrase in PHRASE.find_iter(text) {
        let rest = &text[phrase.end()..];
        let opened = text[..phrase.start()].trim_end().ends_with('(');
        let end = if opened {
            rest.find(')')
        } else {
            rest.find([')', '.', ';', '\n'])
        };
        let list = rest[..end.unwrap_or(rest.len())].replace('`', "");
        let list = list.trim();
        let names_task = ID.is_match(list);
        if opened && end.is_some() && LIST.is_match(list) {
            for m in ID.captures_iter(list) {
                let id = m["id"].to_ascii_uppercase();
                let group = m.name("group").map(|m| m.as_str().to_ascii_lowercase());
                let id = match group.filter(|group| group != own) {
                    Some(group) => format!("{group}/{id}"),
                    None => id,
                };
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        } else if opened || names_task {
            let words: Vec<_> = list.split_whitespace().collect();
            unread.push(Unread {
                text: format!("{} {}", phrase.as_str(), words.join(" ")),
                names_task,
            });
        }
    }
    (ids, unread)
}

fn references(text: &str, group: &str) -> Vec<Reference> {
    static REFERENCE: LazyLock<Regex> = LazyLock::new(|| {
        regex(
            r"\b(?:(?P<key>(?:req|dsn):[A-Za-z][\w./-]*\w)(?:#(?P<revision>\d+(?:\.\d+)*))?|(?P<label>(?:FR|SC)-\d+)\b)",
        )
    });
    let mut references: Vec<Reference> = Vec::new();
    for m in REFERENCE.captures_iter(text) {
        let reference = Reference {
            key: match m.name("label") {
                Some(label) => format!("req:{group}/{}", label.as_str().to_ascii_lowercase()),
                None => m["key"].to_string(),
            },
            revision: m.name("revision").map(|m| m.as_str().to_string()),
        };
        // "per FR-003 (`req:.../fr-003#1`)" is one reference
        match references.iter_mut().find(|r| r.key == reference.key) {
            Some(found) if found.revision.is_none() => found.revision = reference.revision,
            Some(found) if reference.revision.is_none() || found.revision == reference.revision => {
            }
            _ => references.push(reference),
        }
    }
    references
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(line: &str) -> Task {
        let text = format!("## Phase 1: Setup\n\n- [ ] T001 {line}\n");
        parse(&text, "login", Path::new("/nowhere")).remove(0)
    }

    #[test]
    fn metadata_is_read_from_the_line() {
        let task = task(
            "[P] [US2] Handle it in `app/[id]/page.tsx`, .github/ci.yml and/or e.g. b per FR-003 \
             (`req:login/fr-003#2`). See https://example.com/a.html",
        );
        assert!(task.parallel);
        assert_eq!(task.story.as_deref(), Some("US2"));
        assert_eq!(task.phase.as_deref(), Some("Phase 1: Setup"));
        assert_eq!(task.files, ["app/[id]/page.tsx", ".github/ci.yml"]);
        let reference = Reference {
            key: "req:login/fr-003".to_string(),
            revision: Some("2".to_string()),
        };
        assert_eq!(task.requirements, [reference]);
        assert!(task.unknown.is_empty());
    }

    #[test]
    fn a_line_number_does_not_hide_a_file() {
        let task = task("Edit src/a.rs:12, `src/b.rs:3-4` at 10:30");
        assert_eq!(task.files, ["src/a.rs", "src/b.rs"]);
    }

    #[test]
    fn names_that_no_file_has_yet_are_kept_apart() {
        let task = task("Create `config.json`, .env and src/a.rs, e.g. with 1.2.3 of it. Done");
        assert_eq!(task.files, ["src/a.rs"]);
        assert_eq!(task.possible_files, ["config.json", ".env"]);
    }

    #[test]
    fn prerequisites_are_lists_of_ids_in_parentheses() {
        let read = |line: &str| {
            let task = task(line);
            let unread = task.unread_prerequisites.into_iter();
            let unread: Vec<_> = unread.map(|u| (u.text, u.names_task)).collect();
            (task.prerequisites.join(" "), unread)
        };
        for line in [
            "Do it (depends on T002, T003) (`req:login/fr-001#1`)",
            "Do it (Depends on: `T002` and t003)",
            "Do it (depends on T002,\n  T003, T002)",
            "Do it (depends on T002) (depends on T003)",
        ] {
            assert_eq!(read(line), ("T002 T003".to_string(), vec![]), "{line}");
        }
        for (line, ids) in [
            ("(depends on shop/T001, T002)", "shop/T001 T002"),
            (
                "(depends on `Shop/t001` and f-2fa/T003)",
                "shop/T001 f-2fa/T003",
            ),
            // the feature itself
            ("(depends on login/T002)", "T002"),
        ] {
            assert_eq!(read(line), (ids.to_string(), vec![]), "{line}");
        }
        for (line, text, names_task) in [
            ("(depends on T002-T004)", "depends on T002-T004", true),
            (
                "(depends on T002 for the API)",
                "depends on T002 for the API",
                true,
            ),
            ("(depends on T002", "depends on T002", true),
            (
                "(depends on 001-shop/T002)",
                "depends on 001-shop/T002",
                true,
            ),
            ("(depends on a/b/T002)", "depends on a/b/T002", true),
            ("It, depends on T002. More", "depends on T002", true),
            ("(depends on the schema)", "depends on the schema", false),
        ] {
            let expected = vec![(text.to_string(), names_task)];
            assert_eq!(read(line), (String::new(), expected), "{line}");
        }
        for line in [
            "Code that depends on the schema",
            "What it depends on. See T002",
        ] {
            assert_eq!(read(line), (String::new(), vec![]), "{line}");
        }
    }

    #[test]
    fn checkboxes_without_an_id_are_found() {
        let text = "- [ ] T001 a\n  - [ ] part\n- [ ] b\n- [x] **T002** c\n<!--\n- [ ] d\n-->\n";
        let expected = [(3, "b".to_string()), (4, "**T002** c".to_string())];
        assert_eq!(without_id(text), expected);
    }

    #[test]
    fn what_the_line_does_not_say_is_unknown() {
        let task = task("Think about it");
        assert_eq!(task.unknown, ["files", "requirements"]);
    }

    #[test]
    fn examples_and_other_lists_are_no_tasks() {
        let text =
            "```\n- [ ] T001 a\n```\n<!--\n- [ ] T002 b\n-->\n- [ ] c\n- [X] T003 d\n  e\n\nf\n";
        let tasks = parse(text, "login", Path::new("/nowhere"));
        assert_eq!(tasks.len(), 1);
        assert_eq!((tasks[0].line, tasks[0].done), (8, true));
        assert_eq!(tasks[0].text, "d\ne");
        assert_eq!(tasks[0].phase, None);
    }
}
