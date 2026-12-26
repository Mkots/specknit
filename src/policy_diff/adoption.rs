//! What the record of `specknit adoption` excuses, before and after.

use std::collections::{BTreeMap, BTreeSet};

use super::report::{Change, Direction};
use crate::adoption::{Mode, RECORD, Record};
use crate::policy::Exempt;
use Direction::{Changed, Strengthened, Weakened};

// [impl:policy-diff/fr-007#1]
/// The modes and the texts of the record are those of the base and of the
/// working tree.
pub fn compare(modes: [Option<Mode>; 2], texts: &[Option<Vec<u8>>; 2]) -> Vec<Change> {
    // Nobody reads the record without the setting, so it excuses nothing.
    let read = |side: usize| match (modes[side], &texts[side]) {
        (Some(_), Some(text)) => Record::parse(text),
        _ => Ok(Record::default()),
    };
    let (Ok(before), Ok(after)) = (read(0), read(1)) else {
        // The gate says what is wrong with it.
        return match texts[0] == texts[1] {
            true => Vec::new(),
            false => vec![change(Changed, "file", RECORD, [None, None])],
        };
    };

    let mut changes = files(modes, &before.files, &after.files);
    let code = "adoption.requirements";
    let [old, new] = [&before, &after].map(checks);
    for entry in new.difference(&old) {
        let entry = Some(shown(entry));
        changes.push(change(Weakened, code, code, [None, entry]));
    }
    for entry in old.difference(&new) {
        let entry = Some(shown(entry));
        changes.push(change(Strengthened, code, code, [entry, None]));
    }
    changes
}

/// Without the setting on one of the sides, no file needs a requirement there,
/// and the change of the setting says so.
fn files(
    modes: [Option<Mode>; 2],
    before: &BTreeMap<String, String>,
    after: &BTreeMap<String, String>,
) -> Vec<Change> {
    let code = "adoption.files";
    let mut changes = Vec::new();
    if modes.contains(&None) {
        return changes;
    }
    // With the mode `new`, a recorded file may have any text.
    let is_text_fixed = modes == [Some(Mode::NewAndChanged); 2];
    for (file, hash) in after {
        let name = format!("`{file}`");
        match before.get(file) {
            None => changes.push(change(Weakened, code, code, [None, Some(name)])),
            Some(known) if is_text_fixed && known != hash => {
                let subject = format!("{code}: the text of {name}");
                let sides = ["as it was recorded", "recorded again"];
                let sides = sides.map(|text| Some(text.to_string()));
                changes.push(change(Weakened, "adoption.changed_file", &subject, sides));
            }
            Some(_) => {}
        }
    }
    for file in before.keys().filter(|file| !after.contains_key(*file)) {
        let name = Some(format!("`{file}`"));
        changes.push(change(Strengthened, code, code, [name, None]));
    }
    changes
}

fn checks(record: &Record) -> BTreeSet<(&str, Exempt)> {
    let requirements = record.requirements.iter();
    requirements
        .flat_map(|(id, checks)| checks.iter().map(move |check| (id.as_str(), *check)))
        .collect()
}

fn shown((requirement, check): &(&str, Exempt)) -> String {
    format!("`{requirement}` from {}", check.as_str())
}

fn change(
    direction: Direction,
    code: &'static str,
    subject: &str,
    [before, after]: [Option<String>; 2],
) -> Change {
    Change {
        direction,
        code,
        subject: subject.to_string(),
        before,
        after,
        profiles: Vec::new(),
        file: RECORD.to_string(),
        line: None,
    }
}
