//! What `specknit scenarios approve` does after a person said yes.

use specknit::config::{Config, Profile};
use specknit::project::Project;
use specknit::runners::RUNNERS;
use specknit::scenarios::{Settings, preview, record};
use specknit::verify::Input;

use super::Sandbox;

#[track_caller]
pub fn approve(project: &Sandbox, feature: &str, scenario: &str) {
    if let Err(error) = try_approve(project, feature, scenario) {
        panic!("{scenario} cannot be approved: {error}");
    }
}

pub fn try_approve(project: &Sandbox, feature: &str, scenario: &str) -> Result<(), String> {
    let project = Project::at(project.path());
    let inputs = [Input {
        runner: Some("specknit".into()),
        root: project.root().to_path_buf(),
        ..Input::default()
    }];
    Config::load(&project, Profile::Local, RUNNERS)
        .and_then(|_| {
            let settings = Settings::default();
            preview(
                &project,
                Some(feature),
                scenario,
                RUNNERS,
                &inputs,
                settings,
            )
        })
        .and_then(|preview| record(&project, &preview))
        .map(|_| ())
        .map_err(|error| error.to_string())
}
