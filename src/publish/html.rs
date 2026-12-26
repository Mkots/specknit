//! The standalone HTML file.

use minijinja::value::Serde;
use minijinja::{Environment, UndefinedBehavior, context};

use super::{Publish, State, label, title};
use crate::error::{Error, Result};

const BASE_TEMPLATE: &str = include_str!("../../assets/reports/base.html");
const OWNERS_TEMPLATE: &str = include_str!("../../assets/reports/owners.html");

// [impl:reports/fr-008#1]
pub fn render<R: Publish>(result: &Result<R>) -> Result<String> {
    let state = State::of(result);
    let (mut title, feature) = title(result);
    if let Some(feature) = feature {
        title += &format!(", feature {feature}");
    }
    let report = result.as_ref().ok();
    let context = context! {
        title,
        outcome => state.name(),
        label => label(result),
        error => result.as_ref().err().map(ToString::to_string),
        counts => Serde(report.map(Publish::counts)),
        report => Serde(report),
    };
    let render = || {
        let mut env = Environment::new();
        env.set_undefined_behavior(UndefinedBehavior::Strict);
        // [impl:reports/fr-009#1]
        // values are escaped because the names end in .html
        env.add_template("base.html", BASE_TEMPLATE)?;
        env.add_template("owners.html", OWNERS_TEMPLATE)?;
        env.add_template("details.html", R::TEMPLATE)?;
        let name = match report {
            Some(_) => "details.html",
            None => "base.html",
        };
        env.get_template(name)?.render(context)
    };
    render().map_err(|error: minijinja::Error| {
        Error::usage(format!("cannot render the HTML report: {error:#}"))
    })
}
