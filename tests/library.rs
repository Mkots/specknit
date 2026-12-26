//! Contracts of the library that the command line cannot show.

mod common;

use std::collections::BTreeMap;
use std::error::Error as _;
use std::io::ErrorKind;

use common::Sandbox;
use serde::{Serialize, Serializer};
use specknit::error::Error;
use specknit::runners::RUNNERS;
use specknit::testing::Project;
use specknit::testing::Snapshot;
use specknit::testing::config::{Config, Profile};
use specknit::testing::files;
use specknit::testing::output::{Report, emit, to_json};
use specknit::testing::verify::{Input, verify};

#[test]
fn an_empty_registry_is_an_error() {
    let sandbox = Sandbox::new();
    let project = Project::at(sandbox.path());
    for (runner, message) in [
        (None, "no test runner"),
        (Some("nextest"), "unknown runner"),
    ] {
        let input = Input {
            runner: runner.map(str::to_string),
            root: sandbox.path().into(),
            ..Input::default()
        };
        let error =
            verify(&Snapshot::new(&project, &[], &[input], &[]), sandbox.path()).unwrap_err();
        assert!(matches!(error, Error::Usage(_)), "{error:?}");
        assert!(error.to_string().contains(message), "{error}");
    }
}

#[test]
fn an_io_error_keeps_its_cause() {
    let sandbox = Sandbox::new();
    let project = Project::at(sandbox.path());
    std::fs::create_dir(project.config_file()).unwrap();
    let error = Config::load(&project, Profile::Local, RUNNERS).unwrap_err();
    let Error::Io { source, .. } = &error else {
        panic!("{error:?}");
    };
    assert_eq!(source.kind(), ErrorKind::IsADirectory);
    let cause = error.source().unwrap();
    assert!(cause.is::<std::io::Error>(), "{cause:?}");
    // the message is complete without the cause
    let path = project.config_file();
    let message = format!("cannot read {}: {cause}", path.display());
    assert_eq!(error.to_string(), message);
}

#[test]
fn more_context_does_not_hide_the_cause() {
    let sandbox = Sandbox::new();
    let error = files::read_text_optional(sandbox.path()).unwrap_err();
    let before = error.to_string();
    let error = error.within("while testing");
    assert_eq!(error.to_string(), format!("while testing: {before}"));
    assert!(error.source().is_some());
}

/// A report whose serialization fails.
struct Broken;

impl Serialize for Broken {
    fn serialize<S: Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        Err(serde::ser::Error::custom("no value"))
    }
}

impl Report for Broken {
    fn text(&self) -> String {
        "text".into()
    }
}

#[test]
fn a_report_that_cannot_be_serialized_is_an_error() {
    let keys = BTreeMap::from([((1, 2), "a pair is no key in JSON")]);
    for error in [to_json(&Broken), to_json(&keys)].map(Result::unwrap_err) {
        assert!(matches!(error, Error::Json(_)), "{error:?}");
        assert!(error.source().is_some());
    }
    let error = emit(&Broken, true).unwrap_err();
    assert!(error.to_string().contains("no value"), "{error}");
    assert!(emit(&Broken, false).is_ok());
}
