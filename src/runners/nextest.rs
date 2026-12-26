//! cargo-nextest: Rust tests, reported as JUnit XML.

use std::path::Path;
use std::rc::Rc;

use super::rust_tests::{self, RustTests};
use super::{Runner, Suite, TestCase, TestRun, TestSources, junit};
use crate::error::Result;
use crate::sources::Sources;

pub struct Nextest;

impl Runner for Nextest {
    fn name(&self) -> &'static str {
        "nextest"
    }

    fn hint(&self) -> &'static str {
        "Run `cargo nextest run --no-fail-fast`, with these lines in .config/nextest.toml:\n  \
         [profile.default.junit]\n  path = \"junit.xml\"\n  report-skipped = \"all\""
    }

    fn fingerprint_hint(&self) -> &'static str {
        "the report does not say which files were tested. Let nextest start `specknit fingerprint` \
         before the tests\nAdd these lines to .config/nextest.toml:\n  \
         experimental = [\"setup-scripts\"]\n  \
         [scripts.setup.specknit]\n  command = \"specknit fingerprint\"\n  \
         [[profile.default.scripts]]\n  filter = \"all()\"\n  setup = \"specknit\""
    }

    fn separator(&self) -> &'static str {
        rust_tests::SEPARATOR
    }

    fn sources(
        &self,
        files: &Rc<Sources>,
        _project: &Path,
        root: &Path,
    ) -> Result<Box<dyn TestSources>> {
        Ok(Box::new(RustTests::load(files, root)?))
    }

    /// A suite is a test binary, and a case is the module path of a test.
    fn read(&self, report: &str, _root: &Path) -> std::result::Result<TestRun, String> {
        let report = junit::parse(report)?;
        // The report has them next to the tests.
        let is_test = |suite: &str| !suite.starts_with("@setup-script:");
        let results = report.results.into_iter();
        let results = results.filter(|result| is_test(&result.suite));
        let cases = results.map(|result| TestCase {
            suite: Suite::Name(result.suite),
            path: rust_tests::split(&result.name),
            place: None,
            suites: Vec::new(),
            context: None,
            status: result.status,
            passing_attempt: result.passing_attempt,
            tells_attempts: true,
        });
        Ok(TestRun::new(report.id, report.started, cases.collect()))
    }
}
