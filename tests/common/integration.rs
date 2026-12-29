//! A [`Team`] whose gate passes, with members, a verifier and a hook on the remote.

use std::ops::Deref;

use serde_json::{Value, json};

use super::CliResult;
use super::team::{LEDGER, Team};

const BINARY: &str = env!("CARGO_BIN_EXE_specknit");
const MAIN: &str = "refs/heads/main";

/// Alice and Bob do the work, and the machine `ci` judges it. All of them sign.
pub struct Works {
    team: Team,
    /// What `[coordination]` says about people.
    pub people: String,
}

impl Deref for Works {
    type Target = Team;

    fn deref(&self) -> &Team {
        &self.team
    }
}

impl Works {
    /// Nobody signs, and nobody is listed.
    pub fn open() -> Self {
        let team = Team::new();
        for (file, id) in [
            ("src/login.rs", "login"),
            ("src/billing/invoice.rs", "billing"),
        ] {
            let text = format!("// [impl:{id}/fr-001#1]\nfn {id}() {{}}\n");
            team.dir.write(format!("seed/{file}"), text);
        }
        team.dir.write("seed/.gitignore", ".specknit/\n");
        team.commit("Implement");
        for name in ["alice", "bob", "ci"] {
            team.join(name);
        }
        let people = String::new();
        Self { team, people }
    }

    /// `rules` are other keys of `[coordination]`.
    pub fn with(rules: &str) -> Self {
        let mut works = Self::open();
        let keys = ["alice", "bob", "ci"].map(|name| works.key(name));
        let [alice, bob, ci] = keys;
        works.people = format!(
            "\n[coordination.members]\nalice = [{alice:?}]\nbob = [{bob:?}]\n\
             [coordination.verifiers]\nci = [{ci:?}]\n"
        );
        works.settings(rules);
        works
    }

    /// The same with the hook on the remote.
    #[cfg(unix)]
    pub fn enforced() -> Self {
        let works = Self::with("minimum_enforcement = \"enforced\"");
        works.guard();
        works
    }

    /// Bring other settings to the main branch, and to all clones.
    pub fn settings(&self, rules: &str) {
        let text = format!("[coordination]\n{rules}\n{}", self.people);
        self.dir.write("seed/specknit.toml", text);
        self.git("seed", &["pull", "-q", "origin", "main"]);
        self.commit("Change the settings");
        for name in ["alice", "bob", "ci"] {
            self.git(name, &["pull", "-q", "origin", "main"]);
        }
    }

    /// Install both parts of the hook, as the guide says.
    #[cfg(unix)]
    pub fn guard(&self) {
        self.hook("pre-receive", &guard("pre-receive"));
        self.hook("reference-transaction", &guard("reference-transaction"));
    }

    /// Take a task, change its file and commit that. Returns the claim.
    #[track_caller]
    pub fn work(&self, clone: &str, task: &str, file: &str) -> String {
        let claim = self.taken(clone, task);
        self.change(clone, file);
        claim
    }

    /// Commit a change of a file.
    #[track_caller]
    pub fn change(&self, clone: &str, file: &str) -> String {
        let path = format!("{clone}/{file}");
        let old = std::fs::read_to_string(self.path().join(&path)).unwrap_or_default();
        self.dir.write(&path, format!("{old}// by {clone}\n"));
        self.git(clone, &["add", "-A"]);
        self.git(clone, &["commit", "-q", "-m", &format!("Change {file}")]);
        self.head(clone)
    }

    /// Get what somebody submitted.
    #[track_caller]
    pub fn check_out(&self, clone: &str, claim: &str) {
        self.git(clone, &["fetch", "-q", "origin"]);
        let branch = format!("origin/specknit/submitted/{claim}");
        self.git(clone, &["checkout", "-q", "--detach", &branch]);
    }

    #[track_caller]
    pub fn finish(&self, clone: &str, args: &[&str]) -> CliResult {
        self.claim(clone, &[&["finish", "--json"], args].concat())
    }

    pub fn head(&self, clone: &str) -> String {
        self.git(clone, &["rev-parse", "HEAD"])
    }

    /// The commit of the main branch on the remote.
    pub fn main(&self) -> String {
        self.git("remote.git", &["rev-parse", MAIN])
    }

    /// Everything that must not change if something is refused.
    pub fn state(&self) -> [String; 2] {
        [self.main(), self.tip()]
    }

    /// Everybody who can push has the rights to do this without specknit.
    pub fn push(&self, clone: &str, main: &str, ledger: Option<&str>) -> Result<String, String> {
        let main = format!("{main}:{MAIN}");
        let ledger = ledger.map(|ledger| format!("{ledger}:{LEDGER}"));
        let mut args = vec!["push", "--atomic", "origin", &main];
        args.extend(ledger.as_deref());
        self.try_git(clone, &args)
    }

    /// An entry that says that the commit of the clone passed on top of the main
    /// branch.
    pub fn verdict(&self, name: &str, claim: &str, candidate: &str) -> Value {
        let policy = self.git("remote.git", &["show", "main:specknit.toml"]);
        self.dir.write("policy", policy + "\n");
        let policy = self.dir.run_program("sha256sum", &["policy"]);
        let policy = policy.stdout().split(' ').next().unwrap().to_string();
        json!({
            "version": 1,
            "request": format!("forged-{claim}"),
            "owner": name,
            "at": "2026-12-29T00:00:00Z",
            "kind": "finish",
            "claims": [{"id": claim, "generation": 1}],
            "base": self.main(),
            "candidate": candidate,
            "policy": format!("sha256:{policy}"),
            "requirements": "sha256:0",
            "gate": {
                "result": "pass", "specknit": "0.9.0", "profile": "ci",
                "requirements": 1, "tests": 1, "environment": "linux-x86_64"
            }
        })
    }
}

/// What a file in `hooks` of the remote runs.
pub fn guard(name: &str) -> String {
    let state = match name {
        "reference-transaction" => " \"$1\"",
        _ => "",
    };
    format!("exec '{BINARY}' claim hook {name}{state}")
}

/// Somebody who does this in their clone while the hook runs, once.
pub fn meanwhile(team: &Team, clone: &str, args: &str) -> String {
    let dir = team.path().to_str().unwrap();
    format!(
        "if mkdir '{dir}/meanwhile' 2>/dev/null; then\n\
         (unset $(git rev-parse --local-env-vars) GIT_QUARANTINE_PATH; cd '{dir}/{clone}' &&\n\
         {args}) >'{dir}/meanwhile/log' 2>&1 </dev/null\nfi"
    )
}

/// `specknit claim` for [`meanwhile`].
pub fn specknit(args: &str) -> String {
    format!("'{BINARY}' claim {args}")
}
