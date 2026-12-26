//! What every adapter in `specknit::runners` has to do. Describe the runner
//! with an [`Example`] and call [`Example::check`].

use std::path::Path;
use std::rc::Rc;

use specknit::runners::{Runner, Selection, Status, TestCase, TestSources, Unresolved};

use super::Sandbox;

/// A project with a test of the runner, and reports about this test.
pub struct Example<'a> {
    pub runner: &'a dyn Runner,
    /// What the runner needs in a workspace, with a test in `file`.
    pub project: &'a Sandbox,
    pub file: &'a str,
    /// Lines of tags at the test, and at something that is not a test.
    pub line: usize,
    pub line_of_nothing: usize,
    /// A report about the test for each outcome that the runner can tell.
    pub reports: Vec<(Status, String)>,
    /// The runner's format, but about no test.
    pub empty: String,
    /// The runner's format without the start of the run, and with a bad one.
    pub without_start: String,
    pub with_bad_start: String,
}

impl Example<'_> {
    #[track_caller]
    pub fn check(&self) {
        let name = self.runner.name();
        assert!(!self.runner.hint().is_empty(), "{name}: no hint");
        let root = self.project.path();
        let sources = match self.runner.sources(&Rc::default(), root, root) {
            Ok(sources) => sources,
            Err(error) => panic!("{name}: {error}"),
        };
        self.check_selection(&*sources, root);

        let selections = sources.select(&root.join(self.file), self.line).unwrap();
        for (status, report) in &self.reports {
            let run = match self.runner.read(report, root) {
                Ok(run) => run,
                Err(error) => panic!("{name}, {status:?}: {error}"),
            };
            let selected: Vec<_> = run
                .cases
                .iter()
                .filter(|case| selections.iter().any(|selection| selects(selection, case)))
                .collect();
            assert!(!selected.is_empty(), "{name}: no case for {status:?}");
            assert!(
                selected.iter().all(|case| case.status == *status),
                "{name}: {selected:?} instead of {status:?}"
            );
        }

        let empty = self.runner.read(&self.empty, root);
        assert_eq!(empty.map(|run| run.cases), Ok(Vec::new()), "{name}");
        for unusable in ["", "{", "<", "{}", "<html/>"] {
            let run = self.runner.read(unusable, root);
            assert!(run.is_err(), "{name} accepts {unusable:?}: {run:?}");
        }
        for unusable in [&self.without_start, &self.with_bad_start] {
            let error = self.runner.read(unusable, root).unwrap_err();
            assert!(error.contains("start") || error.contains("time"), "{error}");
        }
    }

    #[track_caller]
    fn check_selection(&self, sources: &dyn TestSources, root: &Path) {
        let name = self.runner.name();
        let selections = match sources.select(&root.join(self.file), self.line) {
            Ok(selections) => selections,
            Err(reason) => panic!("{name}: {reason:?}"),
        };
        let expected: Vec<_> = selections.iter().flat_map(|s| &s.tests).collect();
        assert!(!expected.is_empty(), "{name}: the test is not found");
        for test in expected {
            assert!(test.cases > 0, "{name}: {test:?} needs no result");
        }

        // a tag that leads nowhere is an error, or a place without tests
        match sources.select(&root.join(self.file), self.line_of_nothing) {
            Ok(selections) => assert!(selections.iter().all(|s| s.tests.is_empty()), "{name}"),
            Err(reason) => assert!(matches!(reason, Unresolved::Here(_)), "{name}: {reason:?}"),
        }

        self.project.write("other/file.unknown", "");
        let reason = sources.select(&root.join("other/file.unknown"), 1);
        assert!(
            matches!(reason, Err(Unresolved::Elsewhere(_))),
            "{name}: {reason:?}"
        );
    }
}

fn selects(selection: &Selection, case: &TestCase) -> bool {
    selection.suite == case.suite && selection.names.contain(case)
}
