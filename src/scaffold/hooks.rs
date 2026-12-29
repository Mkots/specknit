//! The entry in the settings of Claude Code that calls `specknit hook`.
//!
//! The file belongs to the user. The entry is inserted into its text, and
//! nothing else is written, so the order of the keys and the layout stay.

use std::fmt;
use std::ops::Range;

use serde::de::{Error as _, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use serde_json::ser::{PrettyFormatter, Serializer};
use serde_json::value::RawValue;

pub const SETTINGS: &str = ".claude/settings.json";
const HOOKS: &str = "hooks";
const EVENT: &str = "PreToolUse";
/// What every version of the entry has in its command.
const NAME: &str = "specknit hook pre-tool-use";

#[derive(Debug, Serialize)]
struct Entry {
    matcher: &'static str,
    hooks: [Handler; 1],
}

#[derive(Debug, Serialize)]
struct Handler {
    r#type: &'static str,
    command: &'static str,
    /// In seconds.
    timeout: u32,
}

// [impl:edit-hook/fr-004#1]
/// Claude Code refuses the edit if a hook ends with 2, which is also what a
/// specknit that does not know the command does. Any other failure is shown and
/// the edit goes on.
const ENTRY: Entry = Entry {
    matcher: "Read|Edit|Write|NotebookEdit",
    hooks: [Handler {
        r#type: "command",
        command: "specknit hook pre-tool-use --json || exit 1",
        timeout: 10,
    }],
};

/// What to do with the file.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Integration {
    /// The settings with the hook. `None` if the file stays as it is.
    pub content: Option<String>,
    pub warning: Option<String>,
}

// [impl:edit-hook/fr-007#1]
/// Decide about the settings with the content `found`.
pub fn integrate(found: Option<&[u8]>) -> Integration {
    let added = match found.map(std::str::from_utf8) {
        None => add("{}").map(|text| text.map(|text| text + "\n")),
        Some(Ok(text)) => add(text),
        Some(Err(_)) => Err("it is not a text in UTF-8".to_string()),
    };
    match added {
        Ok(content) => Integration {
            warning: found.and_then(is_switched_off),
            content,
        },
        Err(reason) => Integration {
            warning: Some(format!("{SETTINGS} was left as it is: {reason}")),
            content: None,
        },
    }
}

fn is_switched_off(settings: &[u8]) -> Option<String> {
    let settings: Value = serde_json::from_slice(settings).ok()?;
    let is_off = settings["disableAllHooks"] == true;
    is_off.then(|| format!("`disableAllHooks` in {SETTINGS} switches all hooks off"))
}

/// The settings with the hook, `None` if they have it, or why it cannot be
/// added.
fn add(text: &str) -> Result<Option<String>, String> {
    let root: &RawValue = serde_json::from_str(text)
        .map_err(|error| format!("it is not valid JSON ({error}); repair it by hand"))?;
    let layout = Layout::of(text);
    let Some(hooks) = member(root, HOOKS, "the settings")? else {
        let hooks = layout.member(HOOKS, &serde_json::json!({ EVENT: [] }), 1);
        // The empty list gets the entry in the same way as an existing one.
        return add(&layout.append(text, root, &hooks, 1));
    };
    let Some(event) = member(hooks, EVENT, "`hooks`")? else {
        let event = layout.member(EVENT, &serde_json::json!([]), 2);
        return add(&layout.append(text, hooks, &event, 2));
    };
    let entries: Vec<Value> = serde_json::from_str(event.get())
        .map_err(|_| format!("`{EVENT}` in it is not a list; repair it by hand"))?;
    let handlers = entries.iter().flat_map(|entry| {
        let handlers = entry[HOOKS].as_array().into_iter().flatten();
        handlers.map(move |handler| (&entry["matcher"], handler))
    });
    let mut own = handlers.filter(|(_, handler)| runs_specknit(handler));
    let shipped = serde_json::json!(ENTRY.hooks[0]);
    match own.next() {
        None => {
            let entry = layout.render(&ENTRY, 3);
            Ok(Some(layout.append(text, event, &entry, 3)))
        }
        Some((matcher, handler)) if *matcher == ENTRY.matcher && *handler == shipped => Ok(None),
        Some(_) => Err(format!(
            "it has another hook with `{NAME}`. To get the one of this version, delete that entry and run the \
             command again"
        )),
    }
}

/// Whether a handler runs the hook in any way, such as through `npx`.
fn runs_specknit(handler: &Value) -> bool {
    let command = handler["command"].as_str().unwrap_or_default();
    let args = handler["args"].as_array().into_iter().flatten();
    let args = args.filter_map(Value::as_str);
    let words: Vec<&str> = std::iter::once(command).chain(args).collect();
    words.join(" ").contains(NAME)
}

/// The value of a key in an object.
fn member<'a>(object: &'a RawValue, key: &str, name: &str) -> Result<Option<&'a RawValue>, String> {
    let members: Members = serde_json::from_str(object.get())
        .map_err(|error| format!("{name} cannot be extended ({error}); repair it by hand"))?;
    let found = members.0.into_iter().find(|(name, _)| name == key);
    Ok(found.map(|(_, value)| value))
}

/// The members of an object with their texts. A key that is there twice is an
/// error, because nobody can say which one counts.
struct Members<'a>(Vec<(String, &'a RawValue)>);

impl<'de> Deserialize<'de> for Members<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Object;
        impl<'de> Visitor<'de> for Object {
            type Value = Members<'de>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut members: Vec<(String, &RawValue)> = Vec::new();
                while let Some((key, value)) = map.next_entry::<String, _>()? {
                    if members.iter().any(|(known, _)| *known == key) {
                        return Err(A::Error::custom(format!(
                            "the key \"{key}\" is there twice"
                        )));
                    }
                    members.push((key, value));
                }
                Ok(Members(members))
            }
        }
        deserializer.deserialize_map(Object)
    }
}

/// How the file is written.
struct Layout {
    indent: String,
    line_end: &'static str,
}

impl Layout {
    fn of(text: &str) -> Self {
        let indented = text.lines().find_map(|line| {
            let content = line.trim_start_matches([' ', '\t']);
            (content.starts_with('"') && content.len() < line.len())
                .then(|| line[..line.len() - content.len()].to_string())
        });
        Self {
            indent: indented.unwrap_or_else(|| "  ".to_string()),
            line_end: if text.contains("\r\n") { "\r\n" } else { "\n" },
        }
    }

    /// The JSON of a value whose first line is already indented.
    fn render(&self, value: &impl Serialize, depth: usize) -> String {
        let mut json = Vec::new();
        let formatter = PrettyFormatter::with_indent(self.indent.as_bytes());
        let mut serializer = Serializer::with_formatter(&mut json, formatter);
        let written = value.serialize(&mut serializer);
        written.expect("these values have a JSON form");
        let json = String::from_utf8(json).expect("JSON is UTF-8");
        let line_start = format!("{}{}", self.line_end, self.indent.repeat(depth));
        json.replace('\n', &line_start)
    }

    fn member(&self, key: &str, value: &Value, depth: usize) -> String {
        format!("\"{key}\": {}", self.render(value, depth))
    }

    /// `text` with one more element at the end of an object or a list in it.
    fn append(&self, text: &str, container: &RawValue, element: &str, depth: usize) -> String {
        let Range { start, end } = place(text, container.get());
        let bracket = end - 1;
        let last = start + 1 + text[start + 1..bracket].trim_end().len();
        let separator = if last == start + 1 { "" } else { "," };
        let space = &text[last..bracket];
        let closing = match space.contains('\n') {
            true => space.to_string(),
            false => format!("{}{}", self.line_end, self.indent.repeat(depth - 1)),
        };
        format!(
            "{}{separator}{}{}{element}{closing}{}",
            &text[..last],
            self.line_end,
            self.indent.repeat(depth),
            &text[bracket..]
        )
    }
}

/// Where `part` is in `text`, of which it is a slice.
fn place(text: &str, part: &str) -> Range<usize> {
    let start = part.as_ptr().addr() - text.as_ptr().addr();
    start..start + part.len()
}
