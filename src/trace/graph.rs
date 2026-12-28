//! Which requirements rely on which, and walks along these links.
//!
//! The links are the `Needs:` references and forwardings that flashtrace
//! resolves. A link always points from the item that states it to the one that
//! it asks for, whatever the direction of a walk.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use flashtrace::analyze::status_of;
use flashtrace::ids::{Forward, Item, Origin, compare_rev, id_matches, key_of, rev_of};
use serde::Serialize;

use super::requirements::{Index, need_line, same_id};

/// The part of an item that identifies it for a reader.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct Node {
    pub id: String,
    pub title: Option<String>,
    /// From the root of the project, like every path here.
    pub file: String,
    pub line: usize,
    /// flashtrace's word for it: `defective`, `shallow-covered` or
    /// `deep-covered`.
    pub status: &'static str,
    /// Whether everything below it is covered, too.
    pub deep_covered: bool,
    /// Only the base of a comparison has it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub removed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Relation {
    /// The item hands its obligations over.
    Forward,
    /// The item needs a design item of its own feature.
    Design,
    /// The item relies on another requirement, or on another feature.
    Dependency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Resolution {
    /// There is an item at a revision that the reference accepts. It may still
    /// lack coverage of its own.
    Matched,
    /// The item exists, but at other revisions only.
    RevisionMismatch,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct Edge {
    pub relation: Relation,
    /// The item that states the reference.
    pub from: String,
    /// The position of that item in the graph, since an ID can be defined twice.
    #[serde(skip)]
    pub source: usize,
    /// As flashtrace completes it: with a name and a revision.
    pub reference: String,
    pub resolution: Resolution,
    /// What the reference leads to. After a mismatch, what there is instead.
    pub to: Option<Node>,
    /// The revisions that exist, if none of them matches.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub available_revisions: Vec<String>,
    /// Where the reference is.
    pub file: String,
    pub line: usize,
    /// Only the base of a comparison has it, and `file` and `line` are there.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub removed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    /// To what an item relies on.
    Upstream,
    /// To what relies on an item.
    Downstream,
}

/// The items within reach of others.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Traversal {
    pub direction: Direction,
    /// The limit, counted in dependencies. A forwarding or a step to an item's
    /// own design does not count.
    pub depth: Option<usize>,
    /// There is more beyond the limit.
    pub truncated: bool,
    /// Each one once, at its shortest distance.
    pub nodes: Vec<Reached>,
    /// Every link between the nodes, which explains all paths.
    pub edges: Vec<Edge>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reached {
    #[serde(flatten)]
    pub node: Node,
    pub depth: usize,
    /// In the graph.
    #[serde(skip)]
    pub index: usize,
}

#[derive(Debug, Clone)]
struct Link {
    from: usize,
    to: Option<usize>,
    edge: Edge,
}

impl Link {
    fn is_dependency(&self) -> bool {
        self.edge.relation == Relation::Dependency
    }
}

/// The items of documents and the links between them.
#[derive(Debug, Clone, Default)]
pub struct Graph {
    nodes: Vec<Node>,
    links: Vec<Link>,
    /// Links by the index of the node that they start or end at.
    outgoing: Vec<Vec<usize>>,
    incoming: Vec<Vec<usize>>,
    /// The nodes with each ID, whatever their revision.
    by_key: HashMap<String, Vec<usize>>,
}

/// The feature that an ID belongs to: the first part of its group.
pub fn feature_of(id: &str) -> Option<&str> {
    let (_, path) = id.split_once(':')?;
    path.split_once('/').map(|(group, _)| group)
}

fn kind_of(id: &str) -> &str {
    id.split_once(':').map_or(id, |(kind, _)| kind)
}

impl Graph {
    // [impl:dependencies/fr-002#1]
    /// The first nodes are the items of `index` that documents define, in
    /// their order. `texts` are the lines of these documents.
    pub(super) fn new<'a>(index: &'a Index<'a>, texts: &'a HashMap<&'a str, Vec<String>>) -> Self {
        let mut builder = Builder {
            index,
            texts,
            positions: HashMap::new(),
            graph: Self::default(),
        };
        let documents = index.traced.items.iter();
        let documents: Vec<_> = documents
            .filter(|item| item.origin == Origin::Spec)
            .collect();
        for item in &documents {
            builder.position(item);
        }
        for item in documents {
            let from = builder.position(item);
            builder.collect(from, item, &mut HashSet::new());
        }
        let mut graph = builder.graph;
        graph.connect();
        graph
    }

    fn connect(&mut self) {
        self.outgoing = vec![Vec::new(); self.nodes.len()];
        self.incoming = vec![Vec::new(); self.nodes.len()];
        self.by_key.clear();
        for (at, node) in self.nodes.iter().enumerate() {
            let key = key_of(&node.id).to_string();
            self.by_key.entry(key).or_default().push(at);
        }
        for (at, link) in self.links.iter_mut().enumerate() {
            link.edge.source = link.from;
            self.outgoing[link.from].push(at);
            if let Some(to) = link.to {
                self.incoming[to].push(at);
            }
        }
    }

    pub fn node(&self, index: usize) -> &Node {
        &self.nodes[index]
    }

    // [impl:scale/fr-008#1]
    /// An item with this ID, whatever its revision.
    pub fn position(&self, key: &str) -> Option<usize> {
        self.by_key.get(key)?.first().copied()
    }

    /// The item with this ID and revision that is defined there.
    pub fn defined_at(&self, id: &str, file: &str, line: usize) -> Option<usize> {
        let mut nodes = self.by_key.get(key_of(id))?.iter().copied();
        nodes.find(|&at| {
            let node = &self.nodes[at];
            (node.id.as_str(), node.file.as_str(), node.line) == (id, file, line)
        })
    }

    /// `start` and the items that it hands its obligations to. With `own`, it
    /// ends at other requirements.
    fn design(&self, start: usize, own: bool) -> Vec<usize> {
        let mut found = vec![start];
        let mut at = 0;
        while let Some(&index) = found.get(at) {
            at += 1;
            for &link in &self.outgoing[index] {
                let link = &self.links[link];
                if let Some(to) = link.to
                    && !link.is_dependency()
                    && !(own && kind_of(&self.nodes[to].id) == "req")
                    && !found.contains(&to)
                {
                    found.push(to);
                }
            }
        }
        found
    }

    fn stated_by_design(&self, index: usize, dependencies: bool) -> Vec<Edge> {
        let design = self.design(index, false);
        let links = design.iter().flat_map(|&index| &self.outgoing[index]);
        let links = links.map(|&link| &self.links[link]);
        let links = links.filter(|link| link.is_dependency() == dependencies);
        links.map(|link| link.edge.clone()).collect()
    }

    /// The links to the design of an item, in the order in which they lead
    /// away from it.
    pub fn design_links(&self, index: usize) -> Vec<Edge> {
        self.stated_by_design(index, false)
    }

    // [impl:dependencies/fr-005#1]
    /// What an item relies on directly. If its design states that, `from` names
    /// the design item.
    pub fn dependencies(&self, index: usize) -> Vec<Edge> {
        self.stated_by_design(index, true)
    }

    /// What relies directly on an item or its design. Links that only the base
    /// has do not count.
    pub fn dependents(&self, index: usize) -> Vec<Edge> {
        let design = self.design(index, true);
        let links = design.iter().flat_map(|&index| &self.incoming[index]);
        let links = links.map(|&link| &self.links[link]);
        let links = links.filter(|link| link.is_dependency() && !link.edge.removed);
        sorted(links.map(|link| &link.edge))
    }

    /// Whether another item hands obligations to this one, so that it is a part
    /// of that.
    pub fn is_design(&self, index: usize) -> bool {
        let mut links = self.incoming[index].iter().map(|&link| &self.links[link]);
        kind_of(&self.nodes[index].id) != "req"
            && links.any(|link| !link.is_dependency() && link.from != index)
    }

    // [impl:query/fr-004#1]
    /// Walk from `origins` as far as `depth` allows.
    pub fn traverse(
        &self,
        origins: &[usize],
        direction: Direction,
        depth: Option<usize>,
    ) -> Traversal {
        let upstream = direction == Direction::Upstream;
        let mut depths: BTreeMap<usize, usize> = BTreeMap::new();
        for &origin in origins {
            depths.insert(origin, 0);
            if !upstream {
                // Who needs the design of an item relies on the item.
                let design = self.design(origin, true);
                depths.extend(design.into_iter().map(|index| (index, 0)));
            }
        }
        // The nearest nodes come first, so each one is expanded only once.
        let mut queue: VecDeque<usize> = depths.keys().copied().collect();
        let mut done = HashSet::new();
        // The other side of the links over the limit.
        let mut beyond = Vec::new();
        while let Some(at) = queue.pop_front() {
            if !done.insert(at) {
                continue;
            }
            let links = if upstream {
                &self.outgoing[at]
            } else {
                &self.incoming[at]
            };
            for link in links.iter().map(|&link| &self.links[link]) {
                let next = if upstream { link.to } else { Some(link.from) };
                let distance = depths[&at] + usize::from(link.is_dependency());
                if depth.is_some_and(|limit| distance > limit) {
                    beyond.push(next);
                    continue;
                }
                let Some(next) = next else {
                    continue;
                };
                if depths.get(&next).is_some_and(|known| *known <= distance) {
                    continue;
                }
                depths.insert(next, distance);
                if link.is_dependency() {
                    queue.push_back(next);
                } else {
                    queue.push_front(next);
                }
            }
        }
        let is_reached = |link: &&Link| {
            let Some(from) = depths.get(&link.from) else {
                return false;
            };
            link.to.map_or_else(
                // A reference to nothing ends a path in this direction only.
                || {
                    let distance = from + usize::from(link.is_dependency());
                    upstream && depth.is_none_or(|limit| distance <= limit)
                },
                |to| depths.contains_key(&to),
            )
        };
        let edges = sorted(self.links.iter().filter(is_reached).map(|link| &link.edge));
        let truncated = beyond
            .iter()
            .any(|next| next.is_none_or(|next| !depths.contains_key(&next)));
        let nodes = depths.into_iter().map(|(index, depth)| Reached {
            node: self.nodes[index].clone(),
            depth,
            index,
        });
        let mut nodes: Vec<_> = nodes.collect();
        nodes.sort_by_cached_key(|Reached { node, depth, .. }| {
            (*depth, node.id.clone(), node.file.clone(), node.line)
        });
        Traversal {
            direction,
            depth,
            truncated,
            nodes,
            edges,
        }
    }

    // [impl:stale-claims/fr-002-graph#1]
    /// The shortest way from one of `origins` along what it relies on to an item
    /// with this ID, with both ends.
    pub fn way(&self, origins: &[usize], key: &str) -> Option<Vec<usize>> {
        let mut before: HashMap<usize, Option<usize>> = HashMap::new();
        before.extend(origins.iter().map(|&origin| (origin, None)));
        let mut queue: VecDeque<usize> = origins.iter().copied().collect();
        while let Some(at) = queue.pop_front() {
            if key_of(&self.nodes[at].id) == key {
                let mut way = vec![at];
                while let Some(Some(last)) = way.last().map(|last| before[last]) {
                    way.push(last);
                }
                way.reverse();
                return Some(way);
            }
            let next = self.outgoing[at]
                .iter()
                .filter_map(|&link| self.links[link].to);
            for next in next {
                before.entry(next).or_insert_with(|| {
                    queue.push_back(next);
                    Some(at)
                });
            }
        }
        None
    }

    // [impl:impact/fr-003#1]
    /// This graph with what only `base` has, matched by ID without a revision.
    /// Its own nodes keep their indexes.
    pub fn with_base(&self, base: &Self) -> Self {
        let mut graph = self.clone();
        let mut by_key: HashMap<&str, usize> = HashMap::new();
        for (index, node) in self.nodes.iter().enumerate() {
            by_key.entry(key_of(&node.id)).or_insert(index);
        }
        for node in &base.nodes {
            by_key.entry(key_of(&node.id)).or_insert_with(|| {
                graph.nodes.push(Node {
                    removed: true,
                    ..node.clone()
                });
                graph.nodes.len() - 1
            });
        }
        // What a broken reference led to before.
        for link in graph.links.iter_mut().filter(|link| link.to.is_none()) {
            link.to = by_key.get(key_of(&link.edge.reference)).copied();
        }
        let ends = |link: &Link| (link.from, link.to, link.edge.relation);
        let mut known: HashSet<_> = graph.links.iter().map(ends).collect();
        for link in &base.links {
            let Some(to) = link.to else {
                continue;
            };
            let current = |index: usize| by_key[key_of(&base.nodes[index].id)];
            let mut link = Link {
                from: current(link.from),
                to: Some(current(to)),
                edge: link.edge.clone(),
            };
            link.edge.removed = true;
            if known.insert(ends(&link)) {
                graph.links.push(link);
            }
        }
        graph.connect();
        graph
    }

    /// Links that only the base has, see [`Graph::with_base`].
    pub fn removed_links(&self) -> Vec<Edge> {
        let edges = self.links.iter().map(|link| &link.edge);
        sorted(edges.filter(|edge| edge.removed))
    }
}

fn sorted<'a>(edges: impl Iterator<Item = &'a Edge>) -> Vec<Edge> {
    let mut edges: Vec<Edge> = edges.cloned().collect();
    edges.sort_by(order);
    edges
}

fn order(a: &Edge, b: &Edge) -> Ordering {
    let target = |edge: &Edge| edge.to.as_ref().map(|to| (to.id.clone(), to.line));
    (&a.from, &a.file, a.line, &a.reference)
        .cmp(&(&b.from, &b.file, b.line, &b.reference))
        .then_with(|| target(a).cmp(&target(b)))
}

struct Builder<'a> {
    index: &'a Index<'a>,
    texts: &'a HashMap<&'a str, Vec<String>>,
    /// By the address of the item, because an ID can be defined twice.
    positions: HashMap<*const Item, usize>,
    graph: Graph,
}

impl<'a> Builder<'a> {
    fn position(&mut self, item: &'a Item) -> usize {
        let nodes = &mut self.graph.nodes;
        let position = self.positions.entry(std::ptr::from_ref(item));
        *position.or_insert_with(|| {
            nodes.push(Node {
                id: item.id.clone(),
                title: item.title.clone(),
                file: self.index.relative(&item.location.file),
                line: item.location.line,
                status: status_of(item),
                deep_covered: item.deep_covered,
                removed: false,
            });
            nodes.len() - 1
        })
    }

    // [impl:dependencies/fr-004#1]
    /// Add the links that `item` states for the node `from`: its own, or those
    /// of a tag in the code for it.
    fn collect(&mut self, from: usize, item: &'a Item, seen: &mut HashSet<*const Item>) {
        if !seen.insert(std::ptr::from_ref(item)) {
            return;
        }
        let index = self.index;
        // flashtrace has decided whether a forwarding has an effect. If it has,
        // the needs of the item have none.
        if let Some(to) = &item.forwards_to {
            let is_it = |forward: &&Forward| forward.effective && same_id(&forward.from, &item.id);
            let forward = index.traced.forwards.iter().find(is_it);
            let place = forward.map_or(&item.location, |forward| &forward.location);
            let place = (place.file.as_str(), place.line);
            self.add(Relation::Forward, from, to, place, seen);
            return;
        }
        let file = item.location.file.as_str();
        let needs: BTreeSet<&String> = item.needs.iter().collect();
        for need in needs {
            let relation = if index.is_dependency(item, need) {
                Relation::Dependency
            } else {
                Relation::Design
            };
            let line = match self.texts.get(file) {
                Some(lines) if item.origin == Origin::Spec => need_line(lines, item, need),
                _ => item.location.line,
            };
            self.add(relation, from, need, (file, line), seen);
        }
    }

    // [impl:dependencies/fr-003#1]
    fn add(
        &mut self,
        relation: Relation,
        from: usize,
        reference: &str,
        (file, line): (&str, usize),
        seen: &mut HashSet<*const Item>,
    ) {
        let index = self.index;
        let all = index.items(reference);
        let matching = all.iter().filter(|item| id_matches(reference, &item.id));
        let matching: Vec<&'a Item> = matching.copied().collect();
        let (resolution, targets) = if !matching.is_empty() {
            (Resolution::Matched, matching)
        } else if !all.is_empty() {
            (Resolution::RevisionMismatch, all.to_vec())
        } else {
            (Resolution::Missing, Vec::new())
        };
        let mut available_revisions = Vec::new();
        if resolution == Resolution::RevisionMismatch {
            available_revisions.extend(targets.iter().map(|item| item.revision.clone()));
            available_revisions.sort_by(|a, b| compare_rev(a, b));
            available_revisions.dedup();
        }
        let edge = Edge {
            relation,
            from: self.graph.nodes[from].id.clone(),
            source: from,
            reference: reference.to_string(),
            resolution,
            to: None,
            available_revisions,
            file: index.relative(file),
            line,
            removed: false,
        };
        // Code and tests are no part of the graph, see `Requirement::missing`.
        let is_code = relation == Relation::Design && kind_of(reference) != "dsn";
        if targets.is_empty() && !is_code {
            self.graph.links.push(Link {
                from,
                to: None,
                edge,
            });
            return;
        }
        for target in targets {
            if target.origin == Origin::Code && relation != Relation::Dependency {
                // Tags can have needs, too.
                self.collect(from, target, seen);
                continue;
            }
            let to = self.position(target);
            let mut edge = edge.clone();
            edge.to = Some(self.graph.nodes[to].clone());
            self.graph.links.push(Link {
                from,
                to: Some(to),
                edge,
            });
        }
    }
}

impl Index<'_> {
    // [impl:dependencies/fr-001#1]
    /// Whether a need of `owner` is about something that it relies on, and not
    /// about its own design, code or tests. Another requirement always is, and
    /// so is a design item of another feature.
    pub(super) fn is_dependency(&self, owner: &Item, reference: &str) -> bool {
        if kind_of(reference) == "req" {
            return true;
        }
        let (Some(own), Some(other)) = (feature_of(&owner.id), feature_of(reference)) else {
            return false;
        };
        let targets = self.items(reference);
        own != other
            && if targets.is_empty() {
                kind_of(reference) == "dsn"
            } else {
                targets.iter().any(|item| item.origin == Origin::Spec)
            }
    }
}

impl Edge {
    /// One line, in the direction in which the reference is written.
    pub fn text(&self) -> String {
        let verb = match self.relation {
            Relation::Forward => "forwards to",
            Relation::Design | Relation::Dependency => "needs",
        };
        let state = if self.removed {
            "removed since the base".to_string()
        } else {
            match (self.resolution, &self.to) {
                (Resolution::Matched, Some(to)) if to.deep_covered => format!("matches {}", to.id),
                (Resolution::Matched, Some(to)) => {
                    format!("matches {}, whose own coverage is incomplete", to.id)
                }
                (Resolution::RevisionMismatch, _) => format!(
                    "revision mismatch, requested #{}, available #{}",
                    rev_of(&self.reference),
                    self.available_revisions.join(", #")
                ),
                _ => "does not exist".to_string(),
            }
        };
        format!(
            "{} {verb} {}  {}:{}  {state}",
            self.from, self.reference, self.file, self.line
        )
    }
}
