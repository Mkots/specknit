//! Whether patterns leave a path to each other.
//!
//! The question is about every path that can ever exist, not about the files
//! of today, so the patterns themselves are compared: all paths are tried at
//! once, letter by letter, and only what the patterns can tell apart counts.

use std::collections::{BTreeSet, HashSet, VecDeque};

use super::Pattern;

/// After so many steps, the answer is the careful one.
const LIMIT: usize = 20_000;

// [impl:policy-diff/fr-001-paths#6]
/// Whether a path matches `pattern` and one of `among`, but none of `except`. If
/// that takes too long to find out, it does.
pub fn has_path(pattern: &Pattern, among: &[&Pattern], except: &[&Pattern]) -> bool {
    let all: Vec<Vec<Part>> = [pattern]
        .into_iter()
        .chain(among.iter().copied())
        .chain(except.iter().copied())
        .map(parts)
        .collect();
    let (first, rest) = all.split_first().expect("there is a pattern");
    let (among, except) = rest.split_at(among.len());
    let search = Search {
        first,
        among,
        except,
        letters: letters(&all),
    };
    search.run()
}

enum Part {
    /// `**`
    Directories,
    Name(Vec<char>),
}

fn parts(pattern: &Pattern) -> Vec<Part> {
    let parts = pattern.as_str().split('/');
    parts
        .map(|part| match part {
            "**" => Part::Directories,
            name => Part::Name(name.chars().collect()),
        })
        .collect()
}

/// Those of the patterns, and one that stands for all others.
fn letters(patterns: &[Vec<Part>]) -> Vec<char> {
    let names = patterns.iter().flatten().filter_map(|part| match part {
        Part::Name(name) => Some(name),
        Part::Directories => None,
    });
    let mut letters: BTreeSet<char> = names.flatten().copied().collect();
    letters.remove(&'*');
    let other = ('a'..).find(|letter| !letters.contains(letter));
    letters.extend(other);
    letters.into_iter().collect()
}

/// Every place in a pattern that the path so far can lead to: a part, and a
/// letter in its name.
type Places = BTreeSet<(usize, usize)>;

/// Where a path leads in each pattern.
#[derive(Clone, PartialEq, Eq, Hash)]
struct State {
    /// The last name of the path has no letter yet.
    at_start: bool,
    first: Places,
    among: Vec<Places>,
    except: Vec<Places>,
}

struct Search<'a> {
    first: &'a [Part],
    among: &'a [Vec<Part>],
    except: &'a [Vec<Part>],
    letters: Vec<char>,
}

impl Search<'_> {
    fn run(&self) -> bool {
        let start = |pattern: &Vec<Part>| open(pattern, 0);
        let start = State {
            at_start: true,
            first: open(self.first, 0),
            among: self.among.iter().map(start).collect(),
            except: self.except.iter().map(start).collect(),
        };
        let mut known = HashSet::from([start.clone()]);
        let mut next = VecDeque::from([start]);
        while let Some(state) = next.pop_front() {
            if self.is_found(&state) || known.len() > LIMIT {
                return true;
            }
            let slash = (!state.at_start).then_some('/');
            for letter in self.letters.iter().copied().chain(slash) {
                let after = self.after(&state, letter);
                let is_possible =
                    !after.first.is_empty() && after.among.iter().any(|places| !places.is_empty());
                if is_possible && known.insert(after.clone()) {
                    next.push_back(after);
                }
            }
        }
        false
    }

    fn is_found(&self, state: &State) -> bool {
        let any = |patterns: &[Vec<Part>], places: &[Places]| {
            let mut pairs = patterns.iter().zip(places);
            pairs.any(|(pattern, places)| is_end(pattern, places))
        };
        !state.at_start
            && is_end(self.first, &state.first)
            && any(self.among, &state.among)
            && !any(self.except, &state.except)
    }

    fn after(&self, state: &State, letter: char) -> State {
        let all = |patterns: &[Vec<Part>], places: &[Places]| {
            let pairs = patterns.iter().zip(places);
            pairs
                .map(|(pattern, places)| step(pattern, places, letter))
                .collect()
        };
        State {
            at_start: letter == '/',
            first: step(self.first, &state.first, letter),
            among: all(self.among, &state.among),
            except: all(self.except, &state.except),
        }
    }
}

/// The places at the start of a name that belongs to `part`, or to a later one
/// if `**` stands for nothing.
fn open(pattern: &[Part], mut part: usize) -> Places {
    let mut places = Places::new();
    while let Some(Part::Directories) = pattern.get(part) {
        places.insert((part, 0));
        part += 1;
    }
    if let Some(Part::Name(name)) = pattern.get(part) {
        enter(&mut places, name, part, 0);
    }
    places
}

/// A `*` can stand for nothing.
fn enter(places: &mut Places, name: &[char], part: usize, mut at: usize) {
    places.insert((part, at));
    while name.get(at) == Some(&'*') {
        at += 1;
        places.insert((part, at));
    }
}

fn step(pattern: &[Part], places: &Places, letter: char) -> Places {
    let mut after = Places::new();
    for &(part, at) in places {
        match &pattern[part] {
            Part::Directories if letter == '/' => after.extend(open(pattern, part)),
            Part::Directories => {
                after.insert((part, 0));
            }
            Part::Name(name) if letter == '/' => {
                if at == name.len() {
                    after.extend(open(pattern, part + 1));
                }
            }
            Part::Name(name) => match name.get(at) {
                Some('*') => enter(&mut after, name, part, at),
                Some(own) if *own == letter => enter(&mut after, name, part, at + 1),
                _ => {}
            },
        }
    }
    after
}

/// Whether a path that ends here matches. `a/**` also stands for `a`.
fn is_end(pattern: &[Part], places: &Places) -> bool {
    places.iter().any(|&(part, at)| {
        let is_whole = match &pattern[part] {
            Part::Directories => true,
            Part::Name(name) => at == name.len(),
        };
        let mut rest = pattern[part + 1..].iter();
        is_whole && rest.all(|part| matches!(part, Part::Directories))
    })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn pattern(text: &str) -> Pattern {
        Pattern::new(text.to_string(), "a test").unwrap()
    }

    #[test]
    fn a_path_is_found_between_patterns() {
        for (text, among, except, expected) in [
            // narrower, wider, partly the same, and nothing in common
            ("specs/a/**", &["specs/**"][..], &[][..], true),
            ("**", &["specs/**"], &[], true),
            ("specs/*/spec.md", &["specs/a/**"], &[], true),
            ("docs/**", &["specs/**"], &[], false),
            ("*.md", &["docs/*.md"], &[], false),
            // what is left
            ("specs/a/**", &["specs/**"], &["specs/**"], false),
            ("specs/**", &["specs/**"], &["specs/a/**"], true),
            ("a*c", &["*"], &["ab*", "a*"], false),
            ("a*c", &["*"], &["ab*"], true),
            ("a/**", &["**"], &["a", "a/**/*"], false),
            ("a/**", &["**"], &["a/*/**"], true),
        ] {
            let list = |list: &[&str]| list.iter().map(|text| pattern(text)).collect::<Vec<_>>();
            let (among, except) = (list(among), list(except));
            let found = has_path(
                &pattern(text),
                &among.iter().collect::<Vec<_>>(),
                &except.iter().collect::<Vec<_>>(),
            );
            assert_eq!(found, expected, "{text}");
        }
    }

    /// Every path of up to three names of up to three letters.
    fn paths() -> Vec<String> {
        let longer = |names: &[String]| -> Vec<String> {
            let names = names.iter();
            names
                .flat_map(|name| ["a", "b"].map(|letter| format!("{name}{letter}")))
                .collect()
        };
        let one = longer(&[String::new()]);
        let two = longer(&one);
        let names = [longer(&two), two, one].concat();
        let mut paths = names.clone();
        for _ in 0..2 {
            let longer = paths.iter().flat_map(|path| {
                let names = names.iter();
                names.map(move |name| format!("{path}/{name}"))
            });
            let longer: Vec<String> = longer.collect();
            paths.extend(longer);
            paths.sort();
            paths.dedup();
        }
        paths
    }

    #[test]
    fn it_agrees_with_the_paths_that_match() {
        let paths = paths();
        let patterns =
            || prop::collection::vec("(\\*\\*|[ab]|\\*|a\\*|\\*b)(/(\\*\\*|[ab]|\\*))?", 0..3);
        let config = ProptestConfig {
            cases: 300,
            failure_persistence: None,
            rng_seed: prop::test_runner::RngSeed::Fixed(173),
            ..ProptestConfig::default()
        };
        let mut runner = prop::test_runner::TestRunner::new(config);
        let sides = (patterns(), patterns(), patterns());
        let result = runner.run(&sides, |(first, among, except)| {
            let list =
                |list: Vec<String>| list.iter().map(|text| pattern(text)).collect::<Vec<_>>();
            let (first, among, except) = (list(first), list(among), list(except));
            let (among, except) = (
                among.iter().collect::<Vec<_>>(),
                except.iter().collect::<Vec<_>>(),
            );
            for one in &first {
                let any = |list: &[&Pattern], path: &str| list.iter().any(|p| p.matches(path));
                let expected = paths
                    .iter()
                    .any(|path| one.matches(path) && any(&among, path) && !any(&except, path));
                prop_assert_eq!(has_path(one, &among, &except), expected);
            }
            Ok(())
        });
        result.unwrap();
    }
}
