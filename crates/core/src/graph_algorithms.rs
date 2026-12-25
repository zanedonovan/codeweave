//! Bounded, local, revision-pinned static graph navigation. These are not runtime call traces.
use crate::local_graph::checked_graph_value;
use crate::{LocalEdge, LocalGraph, LocalNode};
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const HARD_LIMIT: usize = 4096;
const EDGE_LIMIT: usize = 2048;
const WORK_LIMIT: usize = 512 * 1024;
fn default_limit() -> usize {
    1000
}
fn default_depth() -> usize {
    64
}
fn yes() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LocalDirection {
    #[default]
    Outgoing,
    Incoming,
    Both,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct LocalTraverseOptions {
    pub max_depth: usize,
    pub limit: usize,
    pub include_start: bool,
    pub direction: LocalDirection,
    pub node_kinds: Vec<String>,
    pub edge_kinds: Vec<String>,
}
impl Default for LocalTraverseOptions {
    fn default() -> Self {
        Self {
            max_depth: default_depth(),
            limit: default_limit(),
            include_start: yes(),
            direction: Default::default(),
            node_kinds: vec![],
            edge_kinds: vec![],
        }
    }
}
impl LocalTraverseOptions {
    fn validate(&self) -> Result<()> {
        ensure!(
            self.limit <= HARD_LIMIT && self.max_depth <= HARD_LIMIT,
            "graph bound exceeds {HARD_LIMIT}"
        );
        for kinds in [&self.node_kinds, &self.edge_kinds] {
            ensure!(
                kinds.len() <= 64 && kinds.iter().all(|k| !k.is_empty() && k.len() <= 128),
                "invalid graph kind filter"
            );
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LocalWalkOrder {
    BreadthFirst,
    DepthFirst,
}

struct Selection<'g> {
    nodes: BTreeMap<&'g str, &'g LocalNode>,
    edges: Vec<&'g LocalEdge>,
    // Two distinct evidence rows can project identically; identity is stable in this snapshot.
    seen_edges: BTreeSet<usize>,
    truncated: bool,
    remaining_steps: usize,
}
#[derive(Serialize)]
struct ProjectedWalk<'a> {
    nodes: Vec<&'a LocalNode>,
    edges: &'a [&'a LocalEdge],
    roots: &'a [&'a str],
    truncated: bool,
}
#[derive(Serialize)]
struct Site<'a> {
    node: &'a LocalNode,
    edge: Option<&'a LocalEdge>,
}
#[derive(Serialize)]
struct Rows<'a> {
    rows: Vec<Site<'a>>,
    truncated: bool,
}
#[derive(Serialize)]
struct LocalReply<'a> {
    repo: &'a str,
    revision: &'a str,
    partial: bool,
    result: Value,
}
impl Selection<'_> {
    fn empty() -> Self {
        Self {
            nodes: BTreeMap::new(),
            edges: vec![],
            seen_edges: BTreeSet::new(),
            truncated: false,
            remaining_steps: WORK_LIMIT,
        }
    }
    fn value(&self, roots: &[&str]) -> Result<Value> {
        checked_graph_value(&ProjectedWalk {
            nodes: self.nodes.values().copied().collect(),
            edges: &self.edges,
            roots,
            truncated: self.truncated,
        })
    }
}
enum Event<'g> {
    Expand(&'g str, usize),
    Step(&'g LocalEdge, &'g str, usize),
}

impl LocalGraph {
    /// Traverse actual incident edges, preserving parallel sites even when the target was already seen.
    pub fn traverse_bounded(
        &self,
        id: &str,
        order: LocalWalkOrder,
        opts: &LocalTraverseOptions,
    ) -> Result<Value> {
        self.envelope(self.walk_result(id, order, opts)?)
    }
    fn envelope(&self, result: Value) -> Result<Value> {
        checked_graph_value(&LocalReply {
            repo: &self.repo,
            revision: &self.revision,
            partial: self.partial(),
            result,
        })
    }
    fn walk_result(
        &self,
        id: &str,
        order: LocalWalkOrder,
        opts: &LocalTraverseOptions,
    ) -> Result<Value> {
        opts.validate()?;
        let mut result = Selection::empty();
        let Some(root) = self.node(id) else {
            return result.value(&[]);
        };
        self.walk_into(root, order, opts, &mut result);
        result.value(&[&root.id])
    }

    fn walk_into<'g>(
        &'g self,
        root: &'g LocalNode,
        order: LocalWalkOrder,
        opts: &LocalTraverseOptions,
        result: &mut Selection<'g>,
    ) {
        if opts.limit == 0 {
            result.truncated = true;
            return;
        }
        let mut best_depth = BTreeMap::from([(root.id.as_str(), 0usize)]);
        if opts.include_start {
            result.nodes.insert(&root.id, root);
        }
        let mut work = VecDeque::from([Event::Expand(root.id.as_str(), 0)]);
        while let Some(event) = work.pop_front() {
            match event {
                Event::Expand(id, depth)
                    if depth < opts.max_depth && best_depth.get(id) == Some(&depth) =>
                {
                    if result.remaining_steps == 0 {
                        result.truncated = true;
                        break;
                    }
                    let mut steps = Vec::new();
                    let lookahead = result.remaining_steps + 1;
                    if opts.direction != LocalDirection::Incoming {
                        steps.extend(
                            self.outgoing(id)
                                .take(lookahead)
                                .map(|e| (e, e.target.as_str())),
                        );
                    }
                    if opts.direction != LocalDirection::Outgoing {
                        let left = lookahead.saturating_sub(steps.len());
                        steps.extend(self.incoming(id).take(left).map(|e| (e, e.source.as_str())));
                    }
                    if steps.len() > result.remaining_steps {
                        steps.truncate(result.remaining_steps);
                        result.truncated = true;
                    }
                    result.remaining_steps -= steps.len();
                    steps.retain(|(e, _)| {
                        opts.edge_kinds.is_empty() || opts.edge_kinds.contains(&e.kind)
                    });
                    steps.sort_by_key(|(e, next)| {
                        (
                            match e.kind.as_str() {
                                "contains" => 0,
                                "calls" => 1,
                                _ => 2,
                            },
                            *next,
                            &e.kind,
                            e.line,
                            e.column,
                        )
                    });
                    let events = steps
                        .into_iter()
                        .map(|(edge, next)| Event::Step(edge, next, depth + 1));
                    if order == LocalWalkOrder::BreadthFirst {
                        work.extend(events);
                    } else {
                        for e in events.rev() {
                            work.push_front(e)
                        }
                    }
                }
                Event::Expand(_, _) => {}
                Event::Step(e, id, depth) => {
                    let Some(n) = self.node(id) else { continue };
                    if !opts.node_kinds.is_empty() && !opts.node_kinds.contains(&n.kind) {
                        continue;
                    }
                    let hidden_root = !opts.include_start && id == root.id;
                    let show_edge =
                        opts.include_start || (e.source != root.id && e.target != root.id);
                    let fresh_edge = show_edge && !result.seen_edges.contains(&e.ordinal);
                    if (!hidden_root
                        && !result.nodes.contains_key(id)
                        && result.nodes.len() >= opts.limit)
                        || (fresh_edge && result.edges.len() >= EDGE_LIMIT)
                    {
                        result.truncated = true;
                        continue;
                    }
                    if !hidden_root {
                        result.nodes.insert(id, n);
                    }
                    if fresh_edge {
                        result.seen_edges.insert(e.ordinal);
                        result.edges.push(e);
                    }
                    if best_depth.get(id).is_none_or(|old| depth < *old) {
                        best_depth.insert(id, depth);
                        let event = Event::Expand(id, depth);
                        if order == LocalWalkOrder::BreadthFirst {
                            work.push_back(event)
                        } else {
                            work.push_front(event)
                        }
                    }
                }
            }
        }
    }

    /// The safe SDK answer's coordinates/identities identify exactly one admitted local revision.
    /// No source, opaque metadata or cross-repository guesses are exposed.
    pub fn navigate(&self, op: &str, args: &Value) -> Result<Value> {
        let id = || args["id"].as_str().context("missing graph node id");
        let value = match op {
            "bfs" | "dfs" => {
                let opts: LocalTraverseOptions = serde_json::from_value(
                    args.get("options").cloned().unwrap_or_else(|| json!({})),
                )?;
                self.walk_result(
                    id()?,
                    if op == "bfs" {
                        LocalWalkOrder::BreadthFirst
                    } else {
                        LocalWalkOrder::DepthFirst
                    },
                    &opts,
                )?
            }
            "path" => {
                let from = id()?;
                let to = args["to"].as_str().context("missing destination id")?;
                let kinds: Vec<String> = serde_json::from_value(
                    args.get("edgeKinds").cloned().unwrap_or_else(|| json!([])),
                )?;
                ensure!(
                    kinds.len() <= 64 && kinds.iter().all(|k| !k.is_empty() && k.len() <= 128),
                    "invalid graph kind filter"
                );
                self.directed_path(from, to, &kinds)?
            }
            "hierarchy" | "callGraph" => {
                let mut out = Selection::empty();
                if let Some(root) = self.node(id()?) {
                    let depth = if op == "hierarchy" {
                        HARD_LIMIT
                    } else {
                        args.get("depth")
                            .map(|v| v.as_u64().context("invalid call depth"))
                            .transpose()?
                            .unwrap_or(2)
                            .try_into()?
                    };
                    let kinds = if op == "hierarchy" {
                        vec!["extends", "implements"]
                    } else {
                        vec![
                            "calls",
                            "instantiates",
                            "references",
                            "imports",
                            "function_ref",
                        ]
                    };
                    let mut opts = LocalTraverseOptions {
                        edge_kinds: kinds.into_iter().map(String::from).collect(),
                        max_depth: depth,
                        ..Default::default()
                    };
                    opts.validate()?;
                    for direction in [LocalDirection::Outgoing, LocalDirection::Incoming] {
                        opts.direction = direction;
                        self.walk_into(root, LocalWalkOrder::BreadthFirst, &opts, &mut out);
                    }
                    out.value(&[&root.id])?
                } else {
                    out.value(&[])?
                }
            }
            "usages" => {
                let mut rows = vec![];
                let mut truncated = false;
                for e in self.incoming(id()?) {
                    if rows.len() == EDGE_LIMIT {
                        truncated = true;
                        break;
                    }
                    if let Some(n) = self.node(&e.source) {
                        rows.push(Site {
                            node: n,
                            edge: Some(e),
                        });
                    }
                }
                checked_graph_value(&Rows { rows, truncated })?
            }
            "context" | "ancestors" | "children" | "dependencies" | "dependents" | "cycles"
            | "unreferenced" | "metrics" => self.inspect(op, args)?,
            _ => bail!("unknown local traversal operation: {op}"),
        };
        self.envelope(value)
    }

    fn directed_path(&self, from: &str, to: &str, kinds: &[String]) -> Result<Value> {
        let (Some(a), Some(b)) = (self.node(from), self.node(to)) else {
            return Ok(Value::Null);
        };
        let mut q = VecDeque::from([a.id.as_str()]);
        let mut seen = BTreeSet::from([a.id.as_str()]);
        let mut prev: BTreeMap<&str, &LocalEdge> = BTreeMap::new();
        while let Some(id) = q.pop_front() {
            if id == b.id {
                let mut out = Vec::new();
                let mut at = id;
                while at != a.id {
                    ensure!(
                        out.len() < HARD_LIMIT - 1,
                        "shortest path exceeds output bound"
                    );
                    let e = prev[at];
                    out.push(Site {
                        node: self.node(at).context("missing path endpoint")?,
                        edge: Some(e),
                    });
                    at = &e.source;
                }
                out.push(Site {
                    node: a,
                    edge: None,
                });
                out.reverse();
                return checked_graph_value(&out);
            }
            for e in self.outgoing(id) {
                if (kinds.is_empty() || kinds.contains(&e.kind)) && seen.insert(&e.target) {
                    prev.insert(&e.target, e);
                    q.push_back(&e.target);
                }
            }
        }
        Ok(Value::Null)
    }
}
