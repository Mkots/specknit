//! Reports as specknit's reporters write them, without running anything. The
//! positions are taken from the sources, so a test has to be declared first.

use std::path::Path;

use jiff::Timestamp;
use serde_json::{Value, json};

use super::Sandbox;
use super::example::after_the_sources;

pub struct Report {
    root: String,
    pub value: Value,
}

impl Report {
    /// A run of everything in the directory `root`, which can be `.`.
    pub fn new(runner: &str, source: &str, root: &str) -> Self {
        let value = json!({
            "schemaVersion": 1,
            "runner": runner,
            "runId": "local",
            "sourceId": source,
            "root": root,
            "startedAt": after_the_sources().to_string(),
            "scope": "full",
            "shard": { "index": 1, "total": 1 },
            "complete": true,
            "status": "passed",
            "errors": [],
            "tests": [],
        });
        Self {
            root: root.to_string(),
            value,
        }
    }

    pub fn started(self, time: Timestamp) -> Self {
        self.with("startedAt", time.to_string())
    }

    pub fn with(mut self, field: &str, value: impl Into<Value>) -> Self {
        self.value[field] = value.into();
        self
    }

    /// Say which files the run tests: those that are there now.
    #[track_caller]
    pub fn tested(mut self, sandbox: &Sandbox) -> Self {
        let result = sandbox.run(&["fingerprint", "--run-id", "of-a-reporter"]);
        result.assert_code(0);
        let tested: Value =
            serde_json::from_str(&sandbox.read(".specknit/runs/of-a-reporter.json")).unwrap();
        for field in ["commit", "workingTree"] {
            if let Some(value) = tested.get(field) {
                self.value[field] = value.clone();
            }
        }
        self
    }

    /// A test in `file`, which starts at the root of the report. `status` is
    /// what `specknit verify` calls it.
    #[track_caller]
    pub fn test(self, sandbox: &Sandbox, file: &str, title: &str, status: &str) -> Self {
        self.test_in(sandbox, file, title, "", status)
    }

    /// A test in a project of the runner.
    #[track_caller]
    pub fn test_in(
        mut self,
        sandbox: &Sandbox,
        file: &str,
        title: &str,
        project: &str,
        status: &str,
    ) -> Self {
        let source = sandbox.read(Path::new(&self.root).join(file));
        let Some((line, column)) = place(&source, title) else {
            panic!("no test \"{title}\" in {file}:\n{source}");
        };
        let (ended, expected, attempts) = match status {
            "passed" => ("passed", "passed", &["passed"][..]),
            "flaky" => ("passed", "passed", &["failed", "passed"][..]),
            "failed" => ("failed", "passed", &["failed"][..]),
            "expected-failure" => ("failed", "failed", &["failed"][..]),
            "skipped" => ("skipped", "skipped", &[][..]),
            "not-run" => ("not-run", "passed", &[][..]),
            _ => panic!("no status {status}"),
        };
        if status == "failed" {
            self.value["status"] = "failed".into();
        }
        let attempts = attempts.iter().enumerate();
        let attempts = attempts.map(|(retry, status)| json!({ "retry": retry, "status": status }));
        let attempts: Vec<_> = attempts.collect();
        let tests = self.value["tests"].as_array_mut().unwrap();
        tests.push(json!({
            "id": format!("{}", tests.len()),
            "file": file, "line": line, "column": column,
            "project": project, "suite": [], "title": title,
            "status": ended, "expectedStatus": expected, "attempts": attempts,
        }));
        self
    }

    pub fn text(&self) -> String {
        self.value.to_string()
    }

    /// Where the reporter would write it.
    #[track_caller]
    pub fn write(&self, sandbox: &Sandbox) {
        let source = self.value["sourceId"].as_str().unwrap();
        sandbox.write(format!(".specknit/results/{source}.json"), self.text());
    }
}

/// Where V8 sees the call with this title: at the last name before the
/// arguments, or at the arguments if a call is before them.
fn place(source: &str, title: &str) -> Option<(usize, usize)> {
    let quoted = ["\"", "'", "`"].map(|quote| format!("({quote}{title}{quote}"));
    let open = quoted.iter().find_map(|call| source.find(call))?;
    let before = source[..open].trim_end_matches(|c: char| c.is_alphanumeric() || c == '_');
    let line = before.rsplit('\n').next()?;
    let lines = before.matches('\n').count();
    Some((lines + 1, line.encode_utf16().count() + 1))
}
