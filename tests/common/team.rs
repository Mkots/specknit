//! People with a clone each, who share a bare repository and nothing else.

use std::path::Path;
use std::process::Command;

use serde_json::Value;

use super::{CliResult, Sandbox};

pub const LEDGER: &str = "refs/heads/specknit/claims";

/// Two features whose tasks wait for each other and share files.
const LOGIN: &str = "# Tasks\n\n## Phase 1: Work\n\n\
    - [ ] T001 [P] Check the password in src/login.rs (`req:login/fr-001#1`)\n\
    - [ ] T002 [P] Keep the session in src/session.rs\n\
    - [ ] T003 [P] Write src/logout.rs (depends on T001)\n";
const BILLING: &str = "# Tasks\n\n## Phase 1: Work\n\n\
    - [ ] T001 [P] Write the invoice in src/billing/invoice.rs\n\
    - [ ] T002 [P] Ask for the password again in src/login.rs\n\
    - [ ] T003 [P] Decide about the currency\n\
    - [ ] T004 [P] Clean up src/billing/\n\
    - [ ] T005 [P] Write src/receipt.rs (depends on login/T001)\n";

pub struct Team {
    pub dir: Sandbox,
}

impl Team {
    pub fn new() -> Self {
        Self::with_settings("")
    }

    /// `settings` is the text of `specknit.toml` on the main branch.
    pub fn with_settings(settings: &str) -> Self {
        let team = Self {
            dir: Sandbox::new(),
        };
        let write = |file: &str, text: &str| team.dir.write(format!("seed/{file}"), text);
        for (number, group, title) in [(1, "login", "Log in"), (2, "billing", "Send invoices")] {
            let spec = format!(
                "# {title}\n\n### FR-001: {title}\n\n`req:{group}/fr-001#1`\n\nThe program MUST do it.\n\n\
                 Needs: impl{}\n",
                if group == "billing" {
                    ", req:login/fr-001#*"
                } else {
                    ""
                }
            );
            write(&format!("specs/00{number}-{group}/spec.md"), &spec);
        }
        write("specs/001-login/tasks.md", LOGIN);
        write("specs/002-billing/tasks.md", BILLING);
        write(".specify/memory/constitution.md", "# Rules\n");
        write("specknit.toml", settings);
        write("src/login.rs", "fn login() {}\n");
        team.dir
            .write("gitconfig", "[init]\n\tdefaultBranch = main\n");
        team.git("", &["init", "-q", "--bare", "remote.git"]);
        team.git("seed", &["init", "-q"]);
        team.name("seed", "seed");
        team.git("seed", &["remote", "add", "origin", "../remote.git"]);
        team.commit("Begin");
        team
    }

    /// A feature with independent tasks.
    pub fn with_tasks(count: usize, settings: &str) -> Self {
        let team = Self::with_settings(settings);
        let tasks: String = (1..=count)
            .map(|n| format!("- [ ] T{n:03} [P] Write src/part{n}.rs\n"))
            .collect();
        let text = format!("# Tasks\n\n## Phase 1: Work\n\n{tasks}");
        team.dir.write("seed/specs/003-many/tasks.md", text);
        team.commit("Add many tasks");
        team
    }

    /// Bring everything in `seed` to the main branch.
    pub fn commit(&self, title: &str) {
        self.git("seed", &["add", "-A"]);
        self.git("seed", &["commit", "-q", "--no-gpg-sign", "-m", title]);
        self.git("seed", &["push", "-q", "origin", "HEAD:refs/heads/main"]);
    }

    /// A clone of its own.
    pub fn join(&self, name: &str) {
        self.git("", &["clone", "-q", "remote.git", name]);
        self.name(name, name);
    }

    fn name(&self, clone: &str, name: &str) {
        self.git(clone, &["config", "user.name", name]);
        let email = format!("{name}@example.com");
        self.git(clone, &["config", "user.email", &email]);
    }

    /// Let somebody sign with a new key, and return the public one.
    pub fn key(&self, clone: &str) -> String {
        let file = self.dir.path().join(format!("{clone}.key"));
        let file = file.to_str().unwrap();
        let args = ["-q", "-t", "ed25519", "-N", "", "-C", clone, "-f", file];
        self.dir.run_program("ssh-keygen", &args).assert_code(0);
        self.git(clone, &["config", "gpg.format", "ssh"]);
        self.git(clone, &["config", "user.signingkey", file]);
        self.dir.read(format!("{clone}.key.pub")).trim().to_string()
    }

    /// Without the settings of the machine that runs the tests.
    fn env(&self) -> [(&'static str, String); 2] {
        let config = self.dir.path().join("gitconfig");
        let config = config.to_str().unwrap().to_string();
        [
            ("GIT_CONFIG_GLOBAL", config),
            ("GIT_CONFIG_NOSYSTEM", "1".to_string()),
        ]
    }

    #[track_caller]
    pub fn git(&self, dir: &str, args: &[&str]) -> String {
        match self.try_git(dir, args) {
            Ok(stdout) => stdout,
            Err(error) => panic!("git {args:?}: {error}"),
        }
    }

    /// What Git prints, or its messages if it fails.
    pub fn try_git(&self, dir: &str, args: &[&str]) -> Result<String, String> {
        let mut command = Command::new("git");
        let command = command.args(args).current_dir(self.dir.path().join(dir));
        let output = command.envs(self.env()).output().expect("git is installed");
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
        match output.status.success() {
            true => Ok(text(&output.stdout)),
            false => Err(text(&output.stderr)),
        }
    }

    /// `specknit claim` in the clone of somebody.
    #[track_caller]
    pub fn claim(&self, clone: &str, args: &[&str]) -> CliResult {
        let env = self.env();
        let env = env.each_ref().map(|(name, value)| (*name, value.as_str()));
        let args = [&["claim"], args].concat();
        self.dir.run_in_with_env(clone, &args, &env)
    }

    #[track_caller]
    pub fn take(&self, clone: &str, tasks: &[&str]) -> CliResult {
        self.claim(clone, &[&["take", "--json"], tasks].concat())
    }

    /// Take one task and return the ID of the claim.
    #[track_caller]
    pub fn taken(&self, clone: &str, task: &str) -> String {
        let result = self.take(clone, &[task]);
        result.assert_code(0);
        id(&result.json())
    }

    #[track_caller]
    pub fn list(&self, clone: &str) -> Value {
        let list = self.claim(clone, &["list", "--all", "--json"]);
        list.assert_code(0);
        list.json()
    }

    /// The commit of the ledger on the remote.
    pub fn tip(&self) -> String {
        self.git(
            "remote.git",
            &["for-each-ref", "--format=%(objectname)", LEDGER],
        )
    }

    /// How often the ledger changed.
    pub fn entries(&self) -> usize {
        match self.tip().as_str() {
            "" => 0,
            tip => self
                .git("remote.git", &["log", "--format=%H", tip])
                .lines()
                .count(),
        }
    }

    /// A program that the remote runs.
    #[cfg(unix)]
    pub fn hook(&self, name: &str, script: &str) {
        use std::os::unix::fs::PermissionsExt;
        let file = format!("remote.git/hooks/{name}");
        self.dir.write(&file, format!("#!/bin/sh\n{script}\n"));
        let path = self.dir.path().join(file);
        std::fs::set_permissions(path, PermissionsExt::from_mode(0o755)).unwrap();
    }

    /// Write an entry without specknit, on top of the ledger.
    pub fn forge(&self, clone: &str, text: &str, is_signed: bool) {
        let commit = self.forged(clone, text, is_signed);
        let refspec = format!("{commit}:{LEDGER}");
        self.git(clone, &["push", "-q", "origin", &refspec]);
    }

    /// The commit with such an entry, which only the clone has.
    pub fn forged(&self, clone: &str, text: &str, is_signed: bool) -> String {
        self.dir.write(format!("{clone}/forged.json"), text);
        let blob = self.git(clone, &["hash-object", "-w", "forged.json"]);
        self.dir.write(
            format!("{clone}/tree"),
            format!("100644 blob {blob}\tentry.json\n"),
        );
        let tree = Command::new("git")
            .arg("mktree")
            .current_dir(self.dir.path().join(clone))
            .stdin(std::fs::File::open(self.dir.path().join(clone).join("tree")).unwrap())
            .output()
            .unwrap();
        let tree = String::from_utf8(tree.stdout).unwrap();
        self.git(clone, &["fetch", "-q", "origin"]);
        let tip = self.tip();
        let mut args = vec!["commit-tree", "-m", "forged", tree.trim()];
        if is_signed {
            args.push("-S");
        }
        if !tip.is_empty() {
            args.extend(["-p", &tip]);
        }
        let commit = self.git(clone, &args);
        for file in ["forged.json", "tree"] {
            std::fs::remove_file(self.dir.path().join(clone).join(file)).unwrap();
        }
        commit
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }
}

/// The ID of the claim in the answer to `take` or `takeover`.
#[track_caller]
pub fn id(answer: &Value) -> String {
    let id = answer["answers"][0]["claim"]["id"].as_str();
    id.unwrap_or_else(|| panic!("nothing was claimed: {answer:#}"))
        .to_string()
}

/// The results of the answers, such as `claimed` or `overlap`.
pub fn results(answer: &Value) -> Vec<String> {
    let answers = answer["answers"].as_array().expect("there are answers");
    let word = |answer: &Value| {
        let why = answer["why"].as_str().or(answer["result"].as_str());
        why.expect("each answer has a result").to_string()
    };
    answers.iter().map(word).collect()
}
