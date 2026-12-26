//! Projects with evidence of real test runs, see `tests/fixtures/evidence/README.md`.

use std::path::Path;

use specknit::runners::real;

use super::Sandbox;

pub const REPORT: &str = "target/nextest/default/junit.xml";

/// A copy of a project as if its tests had run there, after all changes.
pub fn fixture(name: &str) -> Sandbox {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/evidence")
        .join(name);
    let project = Sandbox::new();
    let root = real(project.path()).display().to_string();
    let mut directories = vec![source.clone()];
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                directories.push(path);
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let file = path.strip_prefix(&source).unwrap();
            project.write(file, text.replace("/fixture", &root));
        }
    }
    let report = project.read("junit.xml");
    let start = report.find("timestamp=\"").unwrap() + "timestamp=\"".len();
    let end = start + report[start..].find('"').unwrap();
    let report = [&report[..start], "2999-01-01T00:00:00Z", &report[end..]].concat();
    project.write(REPORT, report);
    project
}
