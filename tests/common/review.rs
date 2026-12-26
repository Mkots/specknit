//! What `specknit scenarios approve` does after a person said yes.

use specknit::runners::RUNNERS;
use specknit::testing::Project;
use specknit::testing::Snapshot;
use specknit::testing::config::{Config, Profile};
use specknit::testing::scenarios::{Preview, Settings, preview, record};
use specknit::testing::verify::Input;

use super::Sandbox;

#[track_caller]
pub fn approve(project: &Sandbox, feature: &str, scenario: &str) {
    if let Err(error) = try_approve(project, feature, scenario) {
        panic!("{scenario} cannot be approved: {error}");
    }
}

pub fn try_approve(project: &Sandbox, feature: &str, scenario: &str) -> Result<(), String> {
    let shown = show(project, feature, scenario, Some("specknit"))?;
    let recorded = record(&Project::at(project.path()), &shown);
    recorded.map(|_| ()).map_err(|error| error.to_string())
}

/// What a person sees before. Without a runner, the tests are in Rust.
pub fn show(
    project: &Sandbox,
    feature: &str,
    scenario: &str,
    runner: Option<&str>,
) -> Result<Preview, String> {
    let project = Project::at(project.path());
    let inputs = [Input {
        runner: runner.map(str::to_string),
        root: project.root().to_path_buf(),
        ..Input::default()
    }];
    Config::load(&project, Profile::Local, RUNNERS)
        .and_then(|config| {
            let settings = Settings {
                declared: &config.scenarios.inputs,
                ..Settings::default()
            };
            preview(
                &Snapshot::new(&project, RUNNERS, &inputs),
                Some(feature),
                scenario,
                settings,
            )
        })
        .map_err(|error| error.to_string())
}
