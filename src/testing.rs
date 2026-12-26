//! What the tests and benchmarks of this repository use besides the interface,
//! because the command line cannot show it. Each item is named here, so that the
//! compiler finds code that nobody uses.

pub use crate::project::Project;
pub use crate::snapshot::Snapshot;

pub mod approval {
    pub use crate::approval::{Approvals, approve};
}

pub mod codeowners {
    pub use crate::codeowners::{Codeowners, Format};
}

pub mod config {
    pub use crate::config::{Codeowners, Config, Profile, configured_evidence, configured_inputs};
}

pub mod export {
    pub use crate::export::{Handoff, Request, prepare, write};
}

pub mod files {
    pub use crate::files::read_text_optional;
}

pub mod gate {
    pub use crate::gate::{GateReport, Request, gate};
}

pub mod lint {
    pub use crate::lint::{LintReport, Rule, Severity, lint};
}

pub mod output {
    pub use crate::output::{Report, emit, to_json};
}

pub mod publish {
    pub use crate::publish::{code, place, prose};
}

pub mod scaffold {
    pub use crate::scaffold::init::hash;
    pub use crate::scaffold::skills::agent;
    pub use crate::scaffold::templates::TASKS;
}

pub mod scenarios {
    pub use crate::scenarios::{Preview, Settings, preview, record};
}

pub mod sources {
    pub use crate::sources::observe::{Parsed, watch};
}

pub mod trace {
    pub use crate::trace::Direction;
}

pub mod verify {
    pub use crate::verify::{Input, verify};
}
