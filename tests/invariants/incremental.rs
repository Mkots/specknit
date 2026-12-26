//! A partial evaluation hides no defect of an affected requirement.
//!
//! The property tests have a fixed number of cases, and other ones in each run.
//! A failure prints the smallest example and the seed for the same cases.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{Debug, Write};
use std::hash::{BuildHasher, RandomState};

use proptest::collection::{btree_set, vec};
use proptest::option::of;
use proptest::prelude::{Strategy, any};
use proptest::sample::select;
use proptest::test_runner::{Config, RngSeed, TestRunner};
use serde_json::Value;

use crate::common::example::{commit, edit, git};
use crate::common::workspace::{
    Package, affected, code_file, gate, id, result, spec, test_file, workspace, workspace_of,
};
use crate::common::{Sandbox, field};

/// Check `property` for this many cases.
#[track_caller]
fn check<S: Strategy>(cases: u32, strategy: &S, property: impl Fn(S::Value))
where
    S::Value: Debug,
{
    // This reads PROPTEST_RNG_SEED.
    let seed = match Config::default().rng_seed {
        RngSeed::Fixed(seed) => seed,
        RngSeed::Random => RandomState::new().hash_one(()),
    };
    let config = Config {
        cases,
        max_shrink_iters: 100,
        rng_seed: RngSeed::Fixed(seed),
        failure_persistence: None,
        ..Config::default()
    };
    let checked = TestRunner::new(config).run(strategy, |case| {
        property(case);
        Ok(())
    });
    if let Err(error) = checked {
        panic!("{error}\nthe same cases again: PROPTEST_RNG_SEED={seed}");
    }
}

/// `starts` and everything from which a link leads to them.
fn reaching(starts: &BTreeSet<usize>, links: &BTreeSet<(usize, usize)>) -> BTreeSet<usize> {
    let mut reached = starts.clone();
    loop {
        let from = links.iter().filter(|(_, to)| reached.contains(to));
        let from: BTreeSet<usize> = from.map(|(from, _)| *from).collect();
        let before = reached.len();
        reached.extend(from);
        if reached.len() == before {
            return reached;
        }
    }
}

mod selection {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    enum Change {
        Code,
        Untagged,
        Assertion,
        Manifest,
        Page,
        Text,
        Contract,
        Scenario,
        Decision,
    }

    impl Change {
        const ALL: [Self; 9] = [
            Self::Code,
            Self::Untagged,
            Self::Assertion,
            Self::Manifest,
            Self::Page,
            Self::Text,
            Self::Contract,
            Self::Scenario,
            Self::Decision,
        ];

        /// Whether it can change what the packages that depend on it do.
        fn is_in_package(self) -> bool {
            matches!(
                self,
                Self::Code | Self::Untagged | Self::Assertion | Self::Manifest | Self::Page
            )
        }

        fn apply(self, project: &Sandbox, package: &str) {
            let document = |name: &str| format!("specs/001-{package}/{name}");
            let (file, from, to) = match self {
                Self::Code => (code_file(package), "=> 1", "=> 2 - 1"),
                Self::Untagged => (code_file(package), "[impl:", "[was:"),
                Self::Assertion => (test_file(package), "toBe(1)", "toBeTruthy()"),
                Self::Manifest => (
                    format!("packages/{package}/package.json"),
                    "vitest run",
                    "vitest run --bail 1",
                ),
                // No import leads to Markdown that the application loads.
                Self::Page => {
                    let page = format!("packages/{package}/content/new.md");
                    return project.write(page, "# New\n");
                }
                Self::Text => (spec(package), "It MUST", "It really MUST"),
                Self::Contract => (document("contracts/api.md"), "API", "New API"),
                Self::Scenario => (document("scenarios.md"), " works |", " runs |"),
                Self::Decision => (document("edges.md"), "| accepted |", "| open |"),
            };
            edit(project, &file, from, to);
        }
    }

    /// Packages, the links between them, and what happens to them.
    #[derive(Debug, Clone)]
    struct Case {
        packages: usize,
        /// Imports and references from one package to one before it.
        uses: BTreeSet<(usize, usize)>,
        relies: BTreeSet<(usize, usize)>,
        changes: BTreeSet<(usize, Change)>,
        /// Tests that fail then, if the change can reach them.
        failing: BTreeSet<usize>,
    }

    fn cases() -> impl Strategy<Value = Case> {
        let links = |packages: usize| {
            let link = (0..packages, 0..packages);
            btree_set(link, 0..=packages)
                .prop_map(|links| links.into_iter().filter(|(from, to)| from > to).collect())
        };
        (2..=5usize).prop_flat_map(move |packages| {
            let change = (0..packages, select(&Change::ALL[..]));
            (
                links(packages),
                links(packages),
                btree_set(change, 1..=3),
                btree_set(0..packages, 0..=2),
            )
                .prop_map(move |(uses, relies, changes, failing)| Case {
                    packages,
                    uses,
                    relies,
                    changes,
                    failing,
                })
        })
    }

    fn name(package: usize) -> String {
        format!("p{package}")
    }

    fn workspace(case: &Case) -> Sandbox {
        let targets = |links: &BTreeSet<(usize, usize)>, package: usize| -> Vec<String> {
            let links = links.iter().filter(|(from, _)| *from == package);
            links.map(|(_, to)| name(*to)).collect()
        };
        let packages = (0..case.packages).map(|package| Package {
            name: name(package),
            uses: targets(&case.uses, package),
            relies: targets(&case.relies, package),
        });
        let project = workspace_of(&packages.collect::<Vec<_>>());
        let config = project.read("specknit.toml");
        let rule = "\n[policy]\nrequire_revision_on_change = true\n";
        project.write("specknit.toml", config + rule);
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        project
    }

    /// Before the change everything passes, so whatever a full evaluation finds
    /// afterwards is because of the change.
    #[test]
    fn finds_what_a_full_evaluation_finds() {
        check(24, &cases(), |case| {
            let project = workspace(&case);
            assert_eq!(gate(&project, &[])["verdict"], "pass");
            for (package, change) in &case.changes {
                change.apply(&project, &name(*package));
            }
            let in_packages = case.changes.iter();
            let in_packages = in_packages.filter(|(_, change)| change.is_in_package());
            let in_packages = in_packages.map(|(package, _)| *package).collect();
            let touched = reaching(&in_packages, &case.uses);
            for package in 0..case.packages {
                let fails = case.failing.contains(&package) && touched.contains(&package);
                let status = if fails { "failed" } else { "passed" };
                result(&project, &name(package), status);
            }

            let mut starts = touched;
            starts.extend(case.changes.iter().map(|(package, _)| *package));
            let expected = reaching(&starts, &case.relies);
            let expected: Vec<_> = expected.iter().map(|package| id(&name(*package))).collect();
            // Only the comparison knows whether a text changed.
            let full = gate(&project, &["--revision-base", "main"]);
            let part = affected(&project);
            assert_eq!(part["scope"]["effective"], "affected");
            let mut selected = field(&part["requirements"], "id");
            selected.sort_unstable();
            assert_eq!(selected, expected);
            assert_eq!(part["findings"], full["findings"]);
            assert_eq!(part["verdict"], full["verdict"]);

            // The plan has the tests of all of them.
            let plan = project.run(&["tests", "--base", "main", "--json"]).json();
            let planned = field(&plan["packages"], "name");
            for package in starts {
                let name = format!("@x/{}", name(package));
                assert!(planned.contains(&name.as_str()), "{name}: {planned:?}");
            }
        });
    }
}

mod references {
    use super::*;

    /// Requirements by number, and the references between them with their
    /// revisions. Circles are possible.
    type Links = BTreeMap<(usize, usize), &'static str>;

    const REQUIREMENTS: usize = 6;

    fn links() -> impl Strategy<Value = Links> {
        // the revision that there is, any one, and one that does not exist
        let revision = select(vec!["1", "*", "2"]);
        let link = ((0..REQUIREMENTS, 0..REQUIREMENTS), revision);
        vec(link, 0..=9).prop_map(|links| {
            let links = links.into_iter().filter(|((from, to), _)| from != to);
            links.collect()
        })
    }

    fn req(number: usize) -> String {
        // two features
        let group = ["even", "odd"][number % 2];
        format!("req:{group}/fr-00{number}#1")
    }

    /// All requirements except for `without`.
    fn write(project: &Sandbox, links: &Links, without: Option<usize>) {
        for group in 0..2 {
            let mut text = String::new();
            let numbers = (group..REQUIREMENTS).step_by(2);
            for number in numbers.filter(|number| Some(*number) != without) {
                let id = req(number);
                write!(text, "`{id}`\n\nIt MUST work.\n\nNeeds: impl").unwrap();
                for ((_, to), revision) in links.iter().filter(|((from, _), _)| *from == number) {
                    let to = req(*to);
                    let key = to.strip_suffix('1').unwrap();
                    write!(text, ", {key}{revision}").unwrap();
                }
                text += "\n\n";
            }
            project.write(format!("specs/00{group}/{}", "spec.md"), text);
        }
    }

    fn pairs(links: &Links) -> BTreeSet<(usize, usize)> {
        links.keys().copied().collect()
    }

    fn sorted(list: &Value) -> Vec<&str> {
        let mut ids = field(list, "id");
        ids.sort_unstable();
        ids
    }

    fn ids(numbers: &BTreeSet<usize>) -> Vec<String> {
        let mut ids: Vec<_> = numbers.iter().map(|number| req(*number)).collect();
        ids.sort_unstable();
        ids
    }

    #[test]
    fn lead_to_everything_that_relies_on_a_requirement() {
        check(48, &(links(), 0..REQUIREMENTS), |(links, start)| {
            let project = Sandbox::new();
            write(&project, &links, None);
            let id = req(start);
            let walk = |direction: &str| {
                let args = ["query", &id, &format!("--{direction}"), "--json"];
                project.run(&args).assert_code(0).json()[direction]["nodes"].take()
            };
            let pairs = pairs(&links);
            let starts = BTreeSet::from([start]);
            let mut users = reaching(&starts, &pairs);
            assert_eq!(sorted(&walk("downstream")), ids(&users));
            let back = pairs.iter().map(|(from, to)| (*to, *from)).collect();
            assert_eq!(sorted(&walk("upstream")), ids(&reaching(&starts, &back)));

            let args = ["impact", "--requirement", &id, "--json"];
            let impact = project.run(&args).assert_code(0).json();
            users.remove(&start);
            assert_eq!(sorted(&impact["affected"]), ids(&users));
        });
    }

    /// A pull request can take away what others rely on, or their reference.
    #[test]
    fn count_on_both_sides_of_a_change() {
        // The new links are toggled, so most of the old ones stay.
        let case = (links(), links(), of(0..REQUIREMENTS), any::<bool>());
        let case = case.prop_map(|(before, toggled, removed, is_committed)| {
            let mut after = before.clone();
            for (pair, revision) in toggled.into_iter().take(2) {
                if after.remove(&pair).is_none() {
                    after.insert(pair, revision);
                }
            }
            (before, after, removed, is_committed)
        });
        check(24, &case, |(before, mut after, removed, is_committed)| {
            let project = Sandbox::new();
            write(&project, &before, None);
            git(&project, &["init", "--quiet", "--initial-branch=main"]);
            commit(&project);
            git(&project, &["switch", "--quiet", "--create", "work"]);
            write(&project, &after, removed);
            project.write("notes.md", "New.\n");
            if is_committed {
                commit(&project);
            }
            let needs = |links: &Links, number: usize| -> Vec<_> {
                let links = links.iter().filter(|((from, _), _)| *from == number);
                links.map(|((_, to), revision)| (*to, *revision)).collect()
            };
            let changed = 0..REQUIREMENTS;
            let changed =
                changed.filter(|n| removed == Some(*n) || needs(&before, *n) != needs(&after, *n));
            let changed: BTreeSet<_> = changed.collect();
            // Those of a removed requirement are gone with it.
            after.retain(|(from, _), _| Some(*from) != removed);
            let either = pairs(&before).union(&pairs(&after)).copied().collect();
            let users = reaching(&changed, &either);
            let args = ["impact", "--base", "main", "--json"];
            let impact = project.run(&args).assert_code(0).json();
            assert_eq!(sorted(&impact["changed"]), ids(&changed));
            let affected = users.difference(&changed).copied().collect();
            assert_eq!(sorted(&impact["affected"]), ids(&affected));
        });
    }
}

mod doubt {
    use super::*;

    /// Issue 104: the package reads a directory, and nothing says so.
    #[test]
    fn about_markdown_in_a_package_selects_the_package() {
        let project = workspace();
        let page = "packages/lone/content/a.md";
        project.write(page, "# A page\n");
        let read = "import { readdirSync } from 'node:fs';\nreaddirSync('content');\n";
        let code = project.read(code_file("lone"));
        project.write(code_file("lone"), read.to_string() + &code);
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        project.write(page, "# Another page\n");
        result(&project, "lone", "failed");
        let report = affected(&project);
        assert_eq!(report["scope"]["no_impact"], false);
        let ids = field(&report["requirements"], "id");
        assert_eq!(ids, [id("gift"), id("lone")]);
        assert_eq!(report["verdict"], "fail");
        assert_eq!(report["findings"], gate(&project, &[])["findings"]);
        let plan = project.run(&["tests", "--base", "main", "--json"]).json();
        assert!(field(&plan["packages"], "name").contains(&"@x/lone"));
    }

    #[test]
    fn about_an_import_selects_what_has_it() {
        let project = workspace();
        let import = "import { work } from";
        let unknown = format!("import '@x/unknown';\n{import}");
        edit(&project, &test_file("lone"), import, &unknown);
        commit(&project);
        git(&project, &["branch", "--force", "main"]);
        // Nothing leads from here to the package.
        edit(&project, &code_file("cart"), "=> 1", "=> 2 - 1");
        let report = affected(&project);
        let requirements = report["requirements"].as_array().unwrap();
        let lone = requirements.iter().find(|found| found["id"] == id("lone"));
        let reason = &lone.expect("it is selected")["selected_by"][0];
        assert_eq!(reason["kind"], "unresolved");
        assert_eq!(reason["way"][0], test_file("lone"));
        // What cannot be followed cannot be reviewed for good, in both modes.
        assert_eq!(report["verdict"], "fail");
        assert_eq!(gate(&project, &[])["findings"], report["findings"]);
    }

    #[test]
    fn about_the_packages_or_the_base_evaluates_everything() {
        type Attack = (&'static str, &'static str, fn(&Sandbox));
        let attacks: [Attack; 4] = [
            ("main", "is in no package", |project| {
                edit(project, "pnpm-lock.yaml", "9", "10");
            }),
            ("main", "is no pnpm workspace", |project| {
                std::fs::remove_file(project.path().join("pnpm-workspace.yaml")).unwrap();
            }),
            ("main", "cannot be compared", |project| {
                project.write("packages/lone/package.json", "{");
            }),
            ("gone", "gone is not in this repository", |_| {}),
        ];
        for (base, reason, attack) in attacks {
            let project = workspace();
            attack(&project);
            // no change leads from here to the defect
            result(&project, "gift", "failed");
            let report = gate(&project, &["--base", base]);
            assert_eq!(report["scope"]["effective"], "full", "{reason}");
            let said = report["scope"]["fallback"][0].as_str().unwrap();
            assert!(said.contains(reason), "{said}");
            assert_eq!(report["findings"], gate(&project, &[])["findings"]);
            assert_eq!(report["verdict"], "fail", "{reason}");
        }
    }
}
