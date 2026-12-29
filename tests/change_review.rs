//! Signed reviews of a change: the settings, `specknit review accept`, `reject` and
//! `check`, and what the gate demands.

mod common;

use serde_json::Value;

use common::team::Team;
use common::{CliResult, Sandbox, tag};

const DIR: &str = ".specify/change-reviews";
/// Everything needs a review, and what is about money that of a person.
const RULES: &str = "\
    [[coordination.reviews]]\npaths = [\"src/**\"]\nreviewers = [\"alice\", \"bob\", \"carol\", \"bot\"]\n\
    [[coordination.reviews]]\npaths = [\"src/money.rs\"]\nrequire_person = true\n";

/// A repository in which Alice changes something on the branch `work`.
struct Shop {
    dir: Sandbox,
}

fn spec(group: &str, number: usize, needs: &str) -> String {
    format!(
        "### FR-00{number}: A rule\n\n`req:{group}/fr-00{number}#1`\n\nThe shop MUST keep rule {number}.\n\n\
         Needs: impl{needs}\n\n"
    )
}

impl Shop {
    /// `head` comes before the lists of people in the settings.
    fn new(head: &str, rules: &str) -> Self {
        let shop = Self {
            dir: Sandbox::new(),
        };
        let write = |file: &str, text: &str| shop.dir.write(file, text);
        write(".specify/memory/constitution.md", "# Rules\n");
        let pay = spec("pay", 1, ", req:pay/fr-002#*") + &spec("pay", 2, "");
        write("specs/001-pay/spec.md", &format!("# Pay\n\n{pay}"));
        let other = spec("other", 1, "");
        write("specs/002-other/spec.md", &format!("# Other\n\n{other}"));
        for (file, id) in [
            ("src/card.rs", "impl:pay/fr-001#1"),
            ("src/money.rs", "impl:pay/fr-002#1"),
            ("src/other.rs", "impl:other/fr-001#1"),
        ] {
            write(file, &(tag(id) + "fn work() {}\n"));
        }
        let mut settings = format!("[coordination]\nagents = [\"bot\"]\n{head}\n");
        settings += "[coordination.members]\n";
        for name in ["alice", "bob", "carol", "bot"] {
            settings += &format!("{name} = [{:?}]\n", shop.key(name));
        }
        write("specknit.toml", &(settings + rules));
        write(".gitignore", "/keys/\n");
        shop.git(&["init", "--quiet", "--initial-branch=main"]);
        // The machine may have settings of its own.
        for (name, value) in [
            ("gpg.format", "ssh"),
            ("gpg.ssh.program", "ssh-keygen"),
            ("commit.gpgsign", "true"),
        ] {
            shop.git(&["config", name, value]);
        }
        shop.commit("carol");
        shop.git(&["switch", "--quiet", "--create", "work"]);
        shop
    }

    /// The change that most tests are about.
    fn changed() -> Self {
        let shop = Self::new("", RULES);
        shop.change("src/card.rs", "fn pay() {}\n");
        shop.commit("alice");
        shop
    }

    /// Make a key pair, and return the public key.
    fn key(&self, name: &str) -> String {
        self.dir.write("keys/.keep", "");
        let file = self.dir.path().join("keys").join(name);
        let file = file.to_str().unwrap();
        let args = ["-q", "-t", "ed25519", "-N", "", "-C", name, "-f", file];
        self.dir.run_program("ssh-keygen", &args).assert_code(0);
        let key = self.dir.read(format!("keys/{name}.pub"));
        key.trim().to_string()
    }

    #[track_caller]
    fn git(&self, args: &[&str]) -> String {
        let result = self.dir.run_program("git", args);
        result.assert_code(0);
        result.stdout().trim().to_string()
    }

    /// Work with the name and the key of somebody.
    fn become_(&self, name: &str) {
        self.git(&["config", "user.name", name]);
        self.git(&["config", "user.email", &format!("{name}@example.com")]);
        let key = self.dir.path().join("keys").join(name);
        self.git(&["config", "user.signingkey", key.to_str().unwrap()]);
    }

    fn change(&self, file: &str, line: &str) {
        self.dir.write(file, self.dir.read(file) + line);
    }

    fn commit(&self, name: &str) {
        self.become_(name);
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--message", "Work"]);
    }

    /// Change the main branch, and take that over into the change.
    fn main_moves(&self, change: impl FnOnce()) {
        if !self.git(&["status", "--porcelain"]).is_empty() {
            self.commit("bob"); // the record of a review
        }
        self.git(&["switch", "--quiet", "main"]);
        change();
        self.commit("carol");
        self.git(&["switch", "--quiet", "work"]);
        self.become_("alice");
        self.git(&["merge", "--quiet", "--no-edit", "main"]);
    }

    /// `specknit review accept` or `reject`, on a terminal where somebody says yes.
    #[track_caller]
    fn verdict(&self, name: &str, args: &[&str]) -> CliResult {
        self.become_(name);
        let args = [&["review"], args, &["--trusted-base", "main"]].concat();
        self.dir.run_with_terminal(&args, "yes")
    }

    #[track_caller]
    fn accept(&self, name: &str) {
        self.verdict(name, &["accept"]).assert_code(0);
    }

    #[track_caller]
    fn check(&self, code: i32) -> Value {
        let args = ["review", "check", "--trusted-base", "main", "--json"];
        self.dir.run(&args).assert_code(code).json()
    }

    fn gate(&self, args: &[&str]) -> CliResult {
        self.dir.run(&[&["gate"], args].concat())
    }

    /// The files in the directory of the records.
    fn records(&self) -> Vec<String> {
        let Ok(files) = std::fs::read_dir(self.dir.path().join(DIR)) else {
            return Vec::new();
        };
        let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<String> = names.collect();
        names.sort();
        names
    }
}

/// The state of the only verdict, and its notes.
#[track_caller]
fn only(reviews: &Value) -> (String, String) {
    let verdicts = reviews["verdicts"].as_array().unwrap();
    assert_eq!(verdicts.len(), 1, "{reviews:#}");
    let notes = verdicts[0]["notes"].as_array().into_iter().flatten();
    let notes: Vec<&str> = notes.map(|note| note.as_str().unwrap()).collect();
    let state = verdicts[0]["state"].as_str().unwrap();
    (state.to_string(), notes.join("; "))
}

fn authors(reviews: &Value) -> Vec<&str> {
    let authors = reviews["authors"].as_array().unwrap().iter();
    authors
        .map(|author| author["name"].as_str().unwrap())
        .collect()
}

fn codes(gate: &CliResult) -> Vec<String> {
    let findings = gate.json()["findings"].clone();
    let findings = findings.as_array().unwrap().iter();
    findings
        .map(|finding| finding["code"].as_str().unwrap().to_string())
        .collect()
}

// [test:change-review/fr-001#1]
#[test]
fn rules_that_nobody_can_satisfy_are_refused() {
    let key = |name: &str| {
        format!("{name} = [\"ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI{name}5ovcYMOK5D\"]\n")
    };
    let settings = |agents: &str, rules: &str| {
        let project = Sandbox::new();
        let people = key("alice") + &key("bot");
        let text = format!(
            "[coordination]\nagents = [{agents}]\n[coordination.members]\n{people}\
             [coordination.verifiers]\n{}{rules}",
            key("ci")
        );
        project.write("specknit.toml", text);
        project.run(&["check", "--json"])
    };
    let rule = |text: &str| format!("[[coordination.reviews]]\n{text}\n");
    let person = "paths = [\"src/**\"]\nrequire_person = true\n";
    for (agents, rules, message) in [
        ("\"eve\"", String::new(), "agents has eve"),
        ("", rule("paths = []"), "needs `paths`"),
        ("", rule("reviewers = [\"alice\"]"), "paths"),
        ("", rule("paths = [\"/src\"]"), "invalid pattern"),
        (
            "",
            rule("paths = [\"a\"]\nreviewers = [\"eve\"]"),
            "reviews has eve",
        ),
        ("", rule("paths = [\"a\"]\nreviewers = []"), "nobody"),
        (
            "\"bot\"",
            rule(&format!("{person}reviewers = [\"alice\", \"bot\"]")),
            "reviews has bot",
        ),
        ("\"bot\", \"alice\"", rule(person), "nobody"),
        (
            "",
            rule("paths = [\"a\"]") + &rule("paths = [\"a\"]"),
            "`a` twice",
        ),
    ] {
        let result = settings(agents, &rules);
        result.assert_code(2);
        assert!(result.stderr().contains(message), "{rules}\n{result}");
    }

    // Without a list, all members may review, and agents only what needs no person.
    let rules = rule("paths = [\"docs/**\"]") + &rule(person);
    let result = settings("\"bot\"", &rules).json();
    let rules = &result["config"]["coordination"]["reviews"];
    assert_eq!(rules[0]["reviewers"], serde_json::json!(["alice", "bot"]));
    assert_eq!(rules[1]["reviewers"], serde_json::json!(["alice"]));
}

// [test:change-review/fr-002#1]
#[test]
fn fewer_reviews_are_weaker_checks() {
    let shop = Shop::new("", "");
    let settings = shop.dir.read("specknit.toml");
    let with = |agents: &str, rules: &str| settings.replace("[\"bot\"]", agents) + rules;
    let strict = with(
        "[\"bot\"]",
        "[[coordination.reviews]]\npaths = [\"a\", \"b\"]\nreviewers = [\"bob\"]\nrequire_person = true\n",
    );
    let weak = with(
        "[]",
        "[[coordination.reviews]]\npaths = [\"a\"]\nreviewers = [\"bob\", \"alice\"]\n",
    );
    let changes = |before: &str, after: &str, direction: &str| -> Vec<String> {
        shop.dir.write("specknit.toml", before);
        shop.git(&["commit", "--quiet", "--all", "--message", "Settings"]);
        shop.dir.write("specknit.toml", after);
        let args = ["policy", "diff", "--base", "HEAD", "--json"];
        let report = shop.dir.run(&args).json();
        let changes = report[direction].as_array().unwrap().iter();
        let mut codes: Vec<String> = changes
            .map(|change| change["code"].as_str().unwrap().to_string())
            .collect();
        codes.sort();
        codes
    };
    let expected = [
        "coordination.agents",
        "coordination.reviews",
        "coordination.reviews.require_person",
        "coordination.reviews.reviewers",
    ];
    assert_eq!(changes(&strict, &weak, "weakened"), expected);
    assert_eq!(changes(&weak, &strict, "strengthened"), expected);
}

// [test:change-review/fr-003#1]
mod a_verdict {
    use super::*;

    #[test]
    fn ends_with_a_changed_line() {
        let shop = Shop::changed();
        shop.accept("bob");
        shop.check(0);
        shop.change("src/card.rs", "// one more\n");
        shop.dir.write("notes.txt", "new\n");
        shop.commit("alice");
        let (state, notes) = only(&shop.check(1));
        assert_eq!(state, "outdated");
        assert!(notes.contains("src/card.rs changed since"), "{notes}");
        assert!(notes.contains("notes.txt was not in the change"), "{notes}");
    }

    #[cfg(unix)]
    #[test]
    fn ends_with_another_mode() {
        use std::os::unix::fs::PermissionsExt;
        let shop = Shop::changed();
        shop.accept("bob");
        let file = shop.dir.path().join("src/card.rs");
        std::fs::set_permissions(file, PermissionsExt::from_mode(0o755)).unwrap();
        shop.commit("alice");
        assert_eq!(only(&shop.check(1)).0, "outdated");
    }

    #[test]
    fn ends_with_a_new_revision_of_a_requirement() {
        let shop = Shop::changed();
        shop.accept("bob");
        // The changed file is for FR-001, which relies on FR-002.
        shop.main_moves(|| {
            let spec = shop.dir.read("specs/001-pay/spec.md");
            let spec = spec.replace("fr-002#1", "fr-002#2");
            shop.dir.write("specs/001-pay/spec.md", spec);
        });
        let (state, notes) = only(&shop.check(1));
        assert_eq!(state, "outdated");
        assert_eq!(notes, "req:pay/fr-002 is at #2, and was at #1");
    }

    #[test]
    fn ends_with_another_text_of_a_requirement() {
        let shop = Shop::changed();
        shop.accept("bob");
        shop.main_moves(|| {
            let spec = shop.dir.read("specs/001-pay/spec.md");
            let spec = spec.replace("keep rule 1", "break rule 1");
            shop.dir.write("specs/001-pay/spec.md", spec);
        });
        assert_eq!(only(&shop.check(1)).1, "req:pay/fr-001 has another text",);
    }

    #[test]
    fn ends_with_other_settings() {
        let shop = Shop::changed();
        shop.accept("bob");
        shop.main_moves(|| shop.change("specknit.toml", "# only a comment\n"));
        shop.check(0);
        shop.main_moves(|| shop.change("specknit.toml", "[lint]\nfail_on = \"warning\"\n"));
        assert_eq!(
            only(&shop.check(1)).1,
            "the settings of the trusted base changed",
        );
    }

    #[test]
    fn ends_if_the_main_branch_changes_the_same_file() {
        let shop = Shop::changed();
        shop.accept("bob");
        shop.main_moves(|| {
            let text = shop.dir.read("src/card.rs");
            shop.dir
                .write("src/card.rs", format!("// first\n\n\n\n{text}"));
        });
        let (state, notes) = only(&shop.check(1));
        assert_eq!(state, "outdated", "{notes}");
    }

    #[test]
    fn survives_everything_else() {
        let shop = Shop::changed();
        shop.accept("bob");
        shop.main_moves(|| {
            shop.change("src/other.rs", "fn unrelated() {}\n");
            shop.change("specs/002-other/spec.md", "More.\n");
        });
        let reviews = shop.check(0);
        // The merge is that of Git, so nobody made it.
        assert_eq!(authors(&reviews), ["alice"]);
        // Also the same commits on a new base.
        shop.git(&["rebase", "--quiet", "main"]);
        shop.check(0);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn needs_names_that_everybody_can_read() {
        use std::os::unix::ffi::OsStrExt;
        let shop = Shop::changed();
        let name = std::ffi::OsStr::from_bytes(b"src/\xff.rs");
        std::fs::write(shop.dir.path().join(name), "").unwrap();
        shop.commit("alice");
        let result = shop.dir.run(&["review", "check", "--trusted-base", "main"]);
        result.assert_code(2);
        assert!(result.stderr().contains("not UTF-8"), "{result}");
    }

    #[test]
    fn needs_one_merge_base() {
        let shop = Shop::changed();
        // Each side takes over the other one as it was.
        shop.git(&["branch", "old-work"]);
        shop.main_moves(|| shop.change("src/other.rs", "fn unrelated() {}\n"));
        shop.git(&["switch", "--quiet", "main"]);
        shop.git(&["merge", "--quiet", "--no-ff", "--no-edit", "old-work"]);
        shop.git(&["switch", "--quiet", "work"]);
        let args = ["review", "check", "--trusted-base", "main"];
        let result = shop.dir.run(&args);
        result.assert_code(2);
        assert!(result.stderr().contains("several merge bases"), "{result}");
        shop.git(&["merge", "--quiet", "--no-edit", "main"]);
        // The main branch has the change now.
        shop.check(0);
    }
}

// [test:change-review/fr-004#1]
mod the_record {
    use super::*;

    #[test]
    fn can_be_checked_without_specknit() {
        let shop = Shop::changed();
        shop.accept("bob");
        let records = shop.records();
        let [record, signature] = &records[..] else {
            panic!("{records:?}");
        };
        assert_eq!(*signature, format!("{record}.sig"));
        let text = shop.dir.read(format!("{DIR}/{record}"));
        let statement: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(statement["reviewer"], "bob");
        let files = statement["about"]["files"].as_object().unwrap();
        assert_eq!(files.keys().collect::<Vec<_>>(), ["src/card.rs"]);
        let requirements = statement["about"]["requirements"].as_object().unwrap();
        let requirements: Vec<_> = requirements.keys().collect();
        assert_eq!(requirements, ["req:pay/fr-001", "req:pay/fr-002"]);

        let key = shop.dir.read("keys/bob.pub");
        shop.dir.write("keys/allowed", format!("bob {key}"));
        let verify = |namespace: &str| {
            let script = format!(
                "ssh-keygen -Y verify -f keys/allowed -I bob -n {namespace} -s {DIR}/{signature} < {DIR}/{record}"
            );
            shop.dir.run_program("sh", &["-c", &script]).code()
        };
        assert_eq!(verify("specknit-change-review"), 0);
        // That of commits
        assert_ne!(verify("git"), 0);
    }

    #[test]
    fn must_not_change() {
        let shop = Shop::changed();
        let reason = ["reject", "--reason", "It is wrong"];
        shop.verdict("bob", &reason).assert_code(0);
        let file = format!("{DIR}/{}", shop.records()[0]);
        let text = shop.dir.read(&file).replace("rejected", "accepted");
        shop.dir.write(&file, text);
        let (state, notes) = only(&shop.check(1));
        assert_eq!((&*state, &*notes), ("unsigned", "its signature is wrong"));

        // A signature for something else, and none at all.
        let sign = |namespace: &str| {
            let signature = shop.dir.path().join(format!("{file}.sig"));
            let _ = std::fs::remove_file(signature);
            let args = ["-Y", "sign", "-n", namespace, "-f", "keys/bob", &file];
            shop.dir.run_program("ssh-keygen", &args).assert_code(0);
        };
        sign("git");
        assert_eq!(only(&shop.check(1)).0, "unsigned");
        sign("specknit-change-review");
        shop.check(0);
        std::fs::remove_file(shop.dir.path().join(format!("{file}.sig"))).unwrap();
        assert!(only(&shop.check(1)).1.contains("there is no signature"));

        shop.dir.write(&file, "{\"version\": 2}");
        let (state, notes) = only(&shop.check(1));
        assert_eq!(state, "unreadable");
        assert!(notes.contains("the format 2"), "{notes}");
    }

    #[test]
    fn belongs_to_no_claim() {
        let team = Team::new();
        team.join("alice");
        let claim = team.taken("alice", "login/T001");
        team.dir.write("alice/src/login.rs", "fn login() { }\n");
        for name in ["bob-1.json", "bob-1.json.sig"] {
            team.dir.write(format!("alice/{DIR}/{name}"), "{}\n");
        }
        team.claim("alice", &["check", &claim]).assert_code(0);
        // Only records are left out.
        team.dir.write(format!("alice/{DIR}/notes.md"), "Hello\n");
        team.claim("alice", &["check", &claim]).assert_code(1);
    }
}

// [test:change-review/fr-005#1]
mod whoever_reviews {
    use super::*;

    #[track_caller]
    fn assert_refused(shop: &Shop, result: &CliResult, message: &str) {
        result.assert_code(2);
        let output = result.stdout().to_string() + result.stderr();
        assert!(output.contains(message), "{message}\n{result}");
        assert_eq!(shop.records(), [""; 0]);
    }

    #[test]
    fn has_to_be_asked_if_it_is_a_person() {
        let shop = Shop::changed();
        let args = ["review", "accept", "--trusted-base", "main"];
        shop.become_("bob");
        let result = shop.dir.run_without_terminal(&args);
        assert_refused(&shop, &result, "a person has to run");
        let result = shop.dir.run_with_terminal(&args, "no");
        assert_refused(&shop, &result, "the answer was not yes");
        // The person sees what it is about.
        for text in ["src/card.rs  modified", "req:pay/fr-002#1", "Made by alice"] {
            assert!(result.stdout().contains(text), "{result}");
        }
        let preview = shop.dir.run(&[&args[..], &["--preview"]].concat());
        preview.assert_code(0);
        assert_eq!(shop.records(), [""; 0]);

        // An agent has a key of its own.
        shop.become_("bot");
        shop.dir.run_without_terminal(&args).assert_code(0);
        assert_eq!(shop.records().len(), 2);
    }

    #[test]
    fn may_not_be_the_author_or_a_stranger() {
        let shop = Shop::changed();
        let result = shop.verdict("alice", &["accept"]);
        assert_refused(&shop, &result, "alice has a part in the change");
        shop.key("eve");
        let result = shop.verdict("eve", &["accept"]);
        assert_refused(&shop, &result, "belongs to nobody");
        shop.git(&["config", "--unset", "user.signingkey"]);
        shop.git(&["config", "gpg.format", "openpgp"]);
        let args = ["review", "accept", "--trusted-base", "main"];
        let result = shop.dir.run_with_terminal(&args, "yes");
        assert_refused(&shop, &result, "nothing can be signed");
    }

    #[test]
    fn may_need_to_be_a_person() {
        let rules = RULES.replace("\"src/**\"", "\"docs/**\"");
        let shop = Shop::new("", &rules);
        shop.change("src/money.rs", "fn pay() {}\n");
        shop.commit("alice");
        let result = shop.verdict("bot", &["accept"]);
        assert_refused(&shop, &result, "bot may review none");
        shop.accept("bob");
    }

    #[test]
    fn sees_only_what_is_committed() {
        let shop = Shop::changed();
        shop.dir.write("notes.txt", "not committed\n");
        let result = shop.verdict("bob", &["accept"]);
        assert_refused(&shop, &result, "notes.txt is not committed");
    }

    #[test]
    fn can_think_again() {
        let shop = Shop::changed();
        let result = shop.verdict("bob", &["reject", "--reason", " "]);
        assert_refused(&shop, &result, "a rejection needs a reason");
        let args = ["reject", "--reason", "No tests"];
        shop.verdict("bob", &args).assert_code(0);
        shop.check(1);
        shop.accept("bob");
        assert_eq!(shop.records().len(), 2);
        shop.check(0);
    }

    #[test]
    fn needs_something_to_review() {
        let shop = Shop::new("", RULES);
        shop.dir.write("notes.txt", "new\n");
        shop.commit("alice");
        let result = shop.verdict("bob", &["accept"]);
        assert_refused(&shop, &result, "no committed file of this change needs");
    }
}

// [test:change-review/fr-006#1]
mod the_authors {
    use super::*;

    #[test]
    fn are_all_who_have_a_commit() {
        let shop = Shop::changed();
        shop.accept("bob");
        // Bob commits the record, which makes him no author.
        shop.commit("bob");
        let reviews = shop.check(0);
        assert_eq!(authors(&reviews), ["alice"]);
        assert_eq!(reviews["authors"][0]["confirmed"], true);

        // Now he helps, and takes it back.
        shop.change("src/card.rs", "// help\n");
        shop.commit("bob");
        shop.git(&["revert", "--no-edit", "HEAD"]);
        let reviews = shop.check(1);
        assert_eq!(authors(&reviews), ["alice", "bob"]);
        assert_eq!(only(&reviews).0, "by_author");
    }

    #[test]
    fn have_several_keys() {
        let shop = Shop::new("", RULES);
        let laptop = shop.key("laptop");
        let settings = shop.dir.read("specknit.toml");
        let settings = settings.replace("alice = [", &format!("alice = [{laptop:?}, "));
        shop.dir.write("specknit.toml", settings);
        shop.git(&["switch", "--quiet", "main"]);
        shop.commit("carol");
        shop.git(&["switch", "--quiet", "-C", "work"]);
        shop.change("src/card.rs", "fn pay() {}\n");
        shop.commit("alice");
        let result = shop.verdict("laptop", &["accept"]);
        result.assert_code(2);
        assert!(result.stdout().contains("alice has a part"), "{result}");
    }

    #[test]
    fn are_also_those_whom_a_commit_names() {
        for (args, expected) in [
            (vec!["--author", "Bob <b@example.com>"], "bob"),
            (vec!["--author", "Robert <bob@example.com>"], "alice"),
            (
                vec!["--trailer", "Co-authored-by: carol <c@example.com>"],
                "carol",
            ),
        ] {
            let shop = Shop::changed();
            let amend = ["commit", "--quiet", "--amend", "--no-edit"];
            shop.git(&[&amend[..], &args].concat());
            let reviews = shop.check(1);
            assert!(authors(&reviews).contains(&expected), "{reviews:#}");
        }
    }

    #[test]
    fn are_unconfirmed_without_a_signature() {
        for required in [false, true] {
            let head = format!("require_signatures = {required}");
            let shop = Shop::new(&head, RULES);
            shop.change("src/card.rs", "fn pay() {}\n");
            shop.git(&["config", "commit.gpgsign", "false"]);
            shop.commit("mallory");
            shop.accept("bob");
            let reviews = shop.check(i32::from(required));
            assert_eq!(authors(&reviews), ["mallory"]);
            assert_eq!(reviews["authors"][0]["confirmed"], false);
            let gate = shop.gate(&["--trusted-base", "main", "--json"]);
            let expected = match required {
                true => vec!["change_review.unknown_author"],
                false => vec![],
            };
            assert_eq!(codes(&gate), expected, "{gate}");
        }
    }

    #[test]
    fn include_whoever_resolved_a_conflict() {
        let shop = Shop::changed();
        shop.git(&["switch", "--quiet", "main"]);
        shop.change("src/card.rs", "fn other() {}\n");
        shop.commit("carol");
        shop.git(&["switch", "--quiet", "work"]);
        shop.become_("bob");
        shop.dir.run_program("git", &["merge", "main"]);
        shop.dir.write("src/card.rs", tag("impl:pay/fr-001#1"));
        shop.git(&["add", "--all"]);
        shop.git(&["commit", "--quiet", "--no-edit"]);
        assert_eq!(authors(&shop.check(1)), ["alice", "bob"]);
    }

    #[test]
    fn are_unknown_in_a_part_of_the_history() {
        let shop = Shop::changed();
        shop.change("src/card.rs", "// more\n");
        shop.commit("alice");
        let from = format!("file://{}", shop.dir.path().display());
        let clone = [
            "clone",
            "--quiet",
            "--depth=2",
            "--no-single-branch",
            &from,
            "part",
        ];
        shop.git(&clone);
        let args = ["review", "check", "--trusted-base", "origin/main"];
        let result = shop.dir.run_in("part", &args);
        result.assert_code(2);
        assert!(result.stderr().contains("--unshallow"), "{result}");
    }
}

// [test:change-review/fr-007#1]
mod a_verdict_does_not_count {
    use super::*;

    #[test]
    fn in_the_name_of_somebody_else() {
        let shop = Shop::changed();
        shop.accept("bob");
        let file = format!("{DIR}/{}", shop.records()[0]);
        let signature = shop.dir.path().join(format!("{file}.sig"));
        shop.key("eve");
        for (key, expected) in [
            ("alice", "alice signed it in the name of bob"),
            ("eve", "nobody in [coordination]"),
        ] {
            std::fs::remove_file(&signature).unwrap();
            let key = format!("keys/{key}");
            let namespace = "specknit-change-review";
            let args = ["-Y", "sign", "-n", namespace, "-f", &key, &file];
            shop.dir.run_program("ssh-keygen", &args).assert_code(0);
            let (state, notes) = only(&shop.check(1));
            assert_eq!(state, "unsigned");
            assert!(notes.contains(expected), "{notes}");
        }
    }

    #[test]
    fn for_another_change() {
        let shop = Shop::changed();
        shop.accept("bob");
        shop.commit("bob");
        let records = shop.git(&["rev-parse", "HEAD"]);
        shop.git(&["switch", "--quiet", "--create", "next", "main"]);
        shop.change("src/other.rs", "fn next() {}\n");
        shop.commit("alice");
        shop.git(&["checkout", "--quiet", &records, "--", DIR]);
        let (state, notes) = only(&shop.check(1));
        assert_eq!(
            (&*state, &*notes),
            ("outdated", "it is about another change")
        );

        // What the main branch has was about a change that is over.
        shop.git(&["reset", "--quiet", "--hard"]);
        shop.git(&["switch", "--quiet", "main"]);
        shop.git(&["merge", "--quiet", "--no-edit", "work"]);
        shop.git(&["switch", "--quiet", "next"]);
        shop.git(&["merge", "--quiet", "--no-edit", "main"]);
        assert_eq!(shop.records().len(), 2);
        assert_eq!(shop.check(1)["verdicts"], serde_json::json!([]));
    }

    #[test]
    fn against_a_rejection() {
        let shop = Shop::changed();
        shop.accept("bob");
        shop.check(0);
        let args = ["reject", "--reason", "It loses money"];
        shop.verdict("carol", &args).assert_code(0);
        shop.check(1);
        let gate = shop.gate(&["--trusted-base", "main", "--json"]);
        gate.assert_code(1);
        assert_eq!(codes(&gate), ["change_review.rejected"]);
        assert!(gate.stdout().contains("It loses money"), "{gate}");
    }
}

// [test:change-review/fr-008#1]
mod the_gate {
    use super::*;

    const TRUSTED: [&str; 2] = ["--trusted-base", "main"];

    #[test]
    fn demands_a_person_for_critical_files() {
        let shop = Shop::new("", RULES);
        shop.change("src/money.rs", "fn pay() {}\n");
        shop.commit("alice");
        let gate = shop.gate(&["--trusted-base", "main", "--json"]);
        gate.assert_code(1);
        let missing = "change_review.missing";
        assert_eq!(codes(&gate), [missing, missing]);

        shop.accept("bot");
        let gate = shop.gate(&["--trusted-base", "main", "--json"]);
        gate.assert_code(1);
        assert_eq!(codes(&gate), [missing]);
        let finding = &gate.json()["findings"][0];
        assert_eq!(finding["file"], "src/money.rs");
        let message = finding["message"].as_str().unwrap();
        assert!(message.contains("by a person"), "{message}");
        let note = finding["notes"][0].as_str().unwrap();
        assert!(note.starts_with("bob or carol can run"), "{note}");

        shop.accept("carol");
        let gate = shop.gate(&TRUSTED);
        gate.assert_code(0);
        for text in ["bot (agent)  accepted", "carol  accepted", "proves neither"] {
            assert!(gate.stdout().contains(text), "{text}\n{gate}");
        }
    }

    #[test]
    fn takes_the_reviewers_of_the_base() {
        let shop = Shop::new("", RULES);
        shop.change("src/card.rs", "fn pay() {}\n");
        let eve = shop.key("eve");
        let settings = shop.dir.read("specknit.toml");
        let settings = settings
            .replace("bob = [", &format!("eve = [{eve:?}]\nbob = ["))
            .replace("reviewers = [", "reviewers = [\"eve\", ");
        shop.dir.write("specknit.toml", settings);
        shop.commit("alice");
        let result = shop.verdict("eve", &["accept"]);
        result.assert_code(2);
        shop.gate(&TRUSTED).assert_code(1);
        // No rules at all are no way around it either.
        let settings = shop.dir.read("specknit.toml");
        let end = settings.find("[[coordination.reviews]]").unwrap();
        shop.dir.write("specknit.toml", &settings[..end]);
        shop.commit("alice");
        let gate = shop.gate(&["--trusted-base", "main", "--json"]);
        assert_eq!(codes(&gate), ["change_review.missing"], "{gate}");
    }

    #[test]
    fn needs_a_base_and_a_commit() {
        let shop = Shop::changed();
        let local = shop.gate(&[]);
        local.assert_code(0);
        assert!(local.stdout().contains("change_review.no_base"), "{local}");
        shop.gate(&["--profile", "ci"]).assert_code(2);

        shop.accept("bob");
        shop.gate(&TRUSTED).assert_code(0);
        shop.change("src/other.rs", "fn more() {}\n");
        let gate = shop.gate(&["--trusted-base", "main", "--json"]);
        assert_eq!(codes(&gate), ["change_review.uncommitted"], "{gate}");
    }

    #[test]
    fn says_nothing_if_nobody_asks() {
        let shop = Shop::new("", "");
        shop.change("src/card.rs", "fn pay() {}\n");
        shop.commit("alice");
        let gate = shop.gate(&["--trusted-base", "main", "--json"]);
        gate.assert_code(0);
        assert!(gate.json().get("change_reviews").is_none(), "{gate}");
        let args = ["review", "check", "--trusted-base", "main"];
        shop.dir.run(&args).assert_code(2);
    }
}

// [test:change-review/fr-009#1]
#[test]
fn the_check_shows_where_the_reviews_stand() {
    let shop = Shop::changed();
    let args = ["review", "check", "--trusted-base", "main"];
    let result = shop.dir.run(&args);
    result.assert_code(1);
    for text in [
        "Made by alice",
        "✘ src/** needs a review",
        "src/card.rs",
        "bob or bot or carol can run",
    ] {
        assert!(result.stdout().contains(text), "{text}\n{result}");
    }
    shop.accept("bob");
    let result = shop.dir.run(&args);
    result.assert_code(0);
    assert!(
        result.stdout().contains("✔ src/** accepted by bob"),
        "{result}"
    );
    // Without a command, it is about requirements as before.
    let result = shop.dir.run(&["review", "--base", "main"]);
    result.assert_code(0);
    assert!(
        result.stdout().contains("the merge base with main"),
        "{result}"
    );
}
