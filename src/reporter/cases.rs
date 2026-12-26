//! What a reporter has to be able to say, one case for each kind of run.
//!
//! The author of a reporter writes the prescribed tests for the runner, runs
//! them, and keeps the reports. The titles are fixed, so that the reports can
//! be compared with what happened.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::Serialize;

use crate::runners::{Status, TestCase, TestRun};
use crate::verify::reports;

#[derive(Debug, Serialize)]
pub struct Case {
    /// The directory of its reports.
    pub name: &'static str,
    pub requirement: &'static str,
    /// Whether a runner may be unable to do this.
    pub optional: bool,
    pub run: &'static str,
    pub says: &'static str,
    #[serde(skip)]
    pub(super) check: fn(&Written) -> Check,
}

type Check = Result<(), String>;

/// The reports of a case, each with its file and its text.
pub struct Written(pub(super) Vec<(PathBuf, String, TestRun)>);

// [impl:conformance/fr-005#1]
pub const CASES: [Case; 13] = [
    Case {
        name: "passed",
        requirement: "req:reporters/fr-004",
        optional: false,
        run: "a test `passes`",
        says: "a complete run of all tests in which it passed, with its line and column",
        check: |written| {
            let run = written.whole()?;
            clean(&run)?;
            let case = one(&run, "passes", Status::Passed)?;
            match case.place {
                Some(_) => Ok(()),
                None => Err("`passes` has no `line` and `column`".to_string()),
            }
        },
    },
    Case {
        name: "failed",
        requirement: "req:reporters/fr-009",
        optional: false,
        run: "a test `passes` and a test `fails`",
        says: "a complete run that failed, with the outcome of both",
        check: |written| {
            let run = written.whole()?;
            clean(&run)?;
            one(&run, "passes", Status::Passed)?;
            one(&run, "fails", Status::Failed).map(|_| ())
        },
    },
    Case {
        name: "skipped",
        requirement: "req:reporters/fr-009",
        optional: true,
        run: "a test `passes`, and a test `is skipped` that the source marks so",
        says: "a complete run of all tests that lists both",
        check: |written| {
            let run = written.whole()?;
            clean(&run)?;
            one(&run, "passes", Status::Passed)?;
            one(&run, "is skipped", Status::Skipped).map(|_| ())
        },
    },
    Case {
        name: "expected-failure",
        requirement: "req:reporters/fr-009",
        optional: true,
        run: "a test `fails as declared` whose source says that it has to fail, and it does",
        says: "the status `failed` and the same `expectedStatus`, in a run that passed",
        check: |written| {
            let run = written.whole()?;
            clean(&run)?;
            one(&run, "fails as declared", Status::ExpectedFailure).map(|_| ())
        },
    },
    Case {
        name: "retries",
        requirement: "req:reporters/fr-009",
        optional: true,
        run: "a test `passes when repeated` that fails first, with a retry",
        says: "each attempt with its status, in order",
        check: |written| {
            let run = written.whole()?;
            clean(&run)?;
            one(&run, "passes when repeated", Status::Flaky).map(|_| ())
        },
    },
    Case {
        name: "parameters",
        requirement: "req:reporters/fr-005",
        optional: true,
        run: "one test with a table of the parameters 1, 2 and 3 and the titles `row 1` to `row 3`",
        says: "an entry for each row, all at the place of the one declaration",
        check: |written| {
            let run = written.whole()?;
            clean(&run)?;
            let mut places = BTreeSet::new();
            for title in ["row 1", "row 2", "row 3"] {
                let place = one(&run, title, Status::Passed)?.place;
                let place = place.ok_or(format!("`{title}` has no `line` and `column`"))?;
                places.insert((place.line, place.column));
            }
            match places.len() {
                1 => Ok(()),
                _ => Err("the rows are at different places".to_string()),
            }
        },
    },
    Case {
        name: "equal-titles",
        requirement: "req:reporters/fr-004",
        optional: false,
        run: "two tests of one file with the title `has a namesake`, each in a suite of its own if the \
              runner refuses that",
        says: "two entries that differ in `id` and in place",
        check: |written| {
            let run = written.whole()?;
            clean(&run)?;
            let found = named(&run, "has a namesake");
            let places: BTreeSet<_> = found
                .iter()
                .filter_map(|case| case.place)
                .map(|place| (place.line, place.column))
                .collect();
            match (found.len(), places.len()) {
                (2, 2) => Ok(()),
                (2, _) => Err("the two tests do not have two places".to_string()),
                (count, _) => Err(format!("{count} entries have the title, expected 2")),
            }
        },
    },
    Case {
        name: "hooks",
        requirement: "req:reporters/fr-008",
        optional: true,
        run: "a test `passes`, and code after all tests of its file or suite that fails",
        says: "a run that failed, with an entry in `errors` that names the file",
        check: |written| {
            let run = written.whole()?;
            // Some runners blame the test that ran last.
            if named(&run, "passes").len() != 1 {
                return Err("there is not one test `passes`".to_string());
            }
            match run.errors.iter().any(|error| error.file.is_some()) {
                true => Ok(()),
                false => Err("no entry in `errors` names a file".to_string()),
            }
        },
    },
    Case {
        name: "filtered",
        requirement: "req:reporters/fr-007",
        optional: true,
        run: "the tests `passes` and `is left out`, with an option that selects only the first",
        says: "the `scope` `filtered`, or `unknown` if the runner does not tell",
        check: |written| {
            let run = written.whole()?;
            if written.any(|report| report["complete"] == false) {
                return Err("the run came to its end, but is not `complete`".to_string());
            }
            one(&run, "passes", Status::Passed)?;
            match run.partial {
                Some(_) => Ok(()),
                None => Err("the `scope` is `full`, but a test was left out".to_string()),
            }
        },
    },
    Case {
        name: "interrupted",
        requirement: "req:reporters/fr-007",
        optional: false,
        run: "a test `never ends`, and stop the runner with SIGKILL while it runs",
        says: "a run that is not `complete`; the reporter has to write that when the run starts",
        check: |written| {
            written.whole()?;
            match written.any(|report| report["complete"] == false) {
                true => Ok(()),
                false => Err("the run is `complete`".to_string()),
            }
        },
    },
    Case {
        name: "shards",
        requirement: "req:reporters/fr-010",
        optional: true,
        run: "the tests `first` and `second` in two files, as two shards of one run",
        says: "a report for each shard with the same `runId` and `sourceId`, and all tests together",
        check: |written| {
            let run = written.whole()?;
            clean(&run)?;
            if run.origin.as_ref().is_none_or(|origin| origin.shards != 2) {
                return Err("the source does not have 2 shards".to_string());
            }
            one(&run, "first", Status::Passed)?;
            one(&run, "second", Status::Passed).map(|_| ())
        },
    },
    Case {
        name: "mixed-runs",
        requirement: "req:reporters/fr-010",
        optional: false,
        run: "a test `passes` twice, with another SPECKNIT_RUN_ID each time, and keep both reports",
        says: "a `runId` for each run, so that specknit does not take them for one",
        check: |written| {
            let ids: BTreeSet<_> = written.0.iter().map(|(_, _, run)| &run.id).collect();
            match (written.0.len(), ids.len()) {
                (2, 2) => Ok(()),
                (2, _) => Err("both reports have the same `runId`".to_string()),
                (count, _) => Err(format!("{count} reports, expected 2")),
            }
        },
    },
    Case {
        name: "tested-content",
        requirement: "req:fingerprint/fr-002",
        optional: false,
        run: "a test `passes` in a Git repository that has a commit",
        says: "the `commit`, or the `workingTree` if files differ from it",
        check: |written| {
            let run = written.whole()?;
            clean(&run)?;
            match run.tested {
                Some(_) => Ok(()),
                None => Err("neither `commit` nor `workingTree` is there".to_string()),
            }
        },
    },
];

impl Written {
    /// The one run that all reports are about.
    fn whole(&self) -> Result<TestRun, String> {
        let mut runs = reports::joined(self.0.clone())?;
        match (runs.pop(), runs.len()) {
            (Some(run), 0) => Ok(run),
            _ => Err("the reports have different sources, expected one".to_string()),
        }
    }

    fn any(&self, says: impl Fn(&serde_json::Value) -> bool) -> bool {
        self.0.iter().any(|(_, text, _)| {
            // it was read already
            serde_json::from_str(text).is_ok_and(|report| says(&report))
        })
    }
}

/// Whether nothing but the tests can keep the run from proving something.
fn clean(run: &TestRun) -> Check {
    match run.problems.first() {
        Some(problem) => Err(problem.clone()),
        None => Ok(()),
    }
}

fn named<'a>(run: &'a TestRun, title: &str) -> Vec<&'a TestCase> {
    let cases = run.cases.iter();
    cases
        .filter(|case| case.path.last().is_some_and(|last| last == title))
        .collect()
}

/// The only test with this title, if it ended so.
fn one<'a>(run: &'a TestRun, title: &str, expected: Status) -> Result<&'a TestCase, String> {
    match named(run, title).as_slice() {
        [case] if case.status == expected => Ok(case),
        [case] => Err(format!(
            "`{title}` is told as {}, expected {}",
            word(case.status),
            word(expected)
        )),
        [] => Err(format!("there is no test `{title}`")),
        several => Err(format!("{} tests are called `{title}`", several.len())),
    }
}

fn word(status: Status) -> &'static str {
    match status {
        Status::Passed => "passed",
        Status::Flaky => "passed after a retry",
        Status::Failed => "failed",
        Status::ExpectedFailure => "failed as expected",
        Status::Skipped => "skipped",
        Status::NotRun => "not run",
    }
}
