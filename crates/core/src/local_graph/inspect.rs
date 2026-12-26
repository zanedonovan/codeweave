use super::{LocalEdge, LocalGraph, LocalNode};
use anyhow::{bail, ensure, Context, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};

const MAX_REPLY_BYTES: usize = 512 * 1024;
const MAX_WITNESSES: usize = 128;
const MAX_CYCLE_STEPS: usize = 4096;

#[derive(Serialize)]
struct Adjacency<'a> {
    node: &'a LocalNode,
    edge: &'a LocalEdge,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Focus<'a> {
    focal: &'a LocalNode,
    ancestors: Vec<&'a LocalNode>,
    children: Vec<&'a LocalNode>,
    incoming_refs: Vec<Adjacency<'a>>,
    outgoing_refs: Vec<Adjacency<'a>>,
    types: Vec<&'a LocalNode>,
    imports: Vec<&'a LocalNode>,
    partial: bool,
}

impl LocalGraph {
    /// Inspect local graph evidence, never runtime calls or reachability.
    pub fn inspect(&self, op: &str, args: &Value) -> Result<Value> {
        ensure!(args.is_object(), "arguments must be an object");
        if matches!(op, "dependencies" | "dependents") {
            let path = field(args, "path")?;
            ensure!(self.files.contains(path), "File not found");
            let index = if op == "dependencies" {
                &self.dependencies
            } else {
                &self.dependents
            };
            let mut answer = labeled(
                "files",
                index.get(path).into_iter().flatten().collect::<Vec<_>>(),
                self.partial,
            )?;
            let possible = if op == "dependencies" { &self.possible_dependencies } else { &self.possible_dependents };
            if let Some(paths) = possible.get(path) {
                answer["possibleFiles"] = checked_graph_value(&paths.iter().collect::<Vec<_>>())?;
                answer["possibleMeaning"] = json!("PHP script-directory fallback candidates only; runtime include target unverified");
                return checked_graph_value(&answer);
            }
            return Ok(answer);
        }
        if op == "cycles" {
            let (cycles, truncated) = self.cycles();
            let mut answer = labeled("cycles", cycles, self.partial)?;
            answer["truncated"] = json!(truncated);
            return Ok(answer);
        }
        if op == "unreferenced" {
            let default = ["function", "method", "class"];
            let kinds = match args.get("kinds") {
                None => default.to_vec(),
                Some(x) => x
                    .as_array()
                    .context("kinds must be an array")?
                    .iter()
                    .map(|k| k.as_str().context("kind must be a string"))
                    .collect::<Result<Vec<_>>>()?,
            };
            ensure!(kinds.len() <= 64, "too many node kinds");
            let candidates: Vec<_> = self
                .nodes
                .values()
                .filter(|n| {
                    n.exported == Some(false)
                        && kinds.contains(&n.kind.as_str())
                        && self.incoming(&n.id).all(|e| e.kind == "contains")
                })
                .collect();
            let mut r = labeled("nodes", candidates, self.partial)?;
            r["meaning"]=json!("Explicitly non-exported with no indexed non-containment incoming edge in this repository. Not proof of dead code.");
            return Ok(r);
        }
        let node = self.node(field(args, "id")?).context("Node not found")?;
        let id = node.id.as_str();
        match op {
            "ancestors" => labeled("nodes", self.ancestor_chain(id)?, self.partial),
            "children" => labeled("nodes", self.child_nodes(id), self.partial),
            "metrics" => Ok(json!({
                "incomingEdgeCount":self.incoming(id).count(),"outgoingEdgeCount":self.outgoing(id).count(),
                "callCount":self.outgoing(id).filter(|e|e.kind=="calls").count(),"callerCount":self.incoming(id).filter(|e|e.kind=="calls").count(),
                "childCount":self.outgoing(id).filter(|e|e.kind=="contains").count(),"depth":self.ancestor_chain(id)?.len(),"partial":self.partial,
            })),
            "context" => {
                let ancestors = self.ancestor_chain(id)?;
                let children = self.child_nodes(id);
                let mut types = BTreeMap::new();
                let mut imports = BTreeMap::new();
                if let Some(file) = ancestors.iter().find(|n| n.kind == "file") {
                    for e in self.outgoing(&file.id).filter(|e| e.kind == "imports") {
                        imports.insert(&e.target, &self.nodes[&e.target]);
                    }
                }
                let incoming_refs = self
                    .incoming(id)
                    .filter(|e| e.kind != "contains")
                    .map(|edge| Adjacency {
                        node: &self.nodes[&edge.source],
                        edge,
                    })
                    .collect();
                let outgoing_refs = self
                    .outgoing(id)
                    .filter(|e| e.kind != "contains")
                    .map(|edge| {
                        if matches!(edge.kind.as_str(), "returns" | "type_of") {
                            types.insert(&edge.target, &self.nodes[&edge.target]);
                        }
                        Adjacency {
                            node: &self.nodes[&edge.target],
                            edge,
                        }
                    })
                    .collect();
                checked_graph_value(&Focus {
                    focal: node,
                    ancestors,
                    children,
                    incoming_refs,
                    outgoing_refs,
                    types: types.into_values().collect(),
                    imports: imports.into_values().collect(),
                    partial: self.partial,
                })
            }
            _ => bail!("unsupported local graph operation: {op}"),
        }
    }
    fn child_nodes(&self, id: &str) -> Vec<&LocalNode> {
        self.outgoing(id)
            .filter(|e| e.kind == "contains")
            .map(|e| &e.target)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|id| &self.nodes[id])
            .collect()
    }
    fn ancestor_chain(&self, id: &str) -> Result<Vec<&LocalNode>> {
        let mut current = id;
        let mut result = Vec::new();
        let mut seen = BTreeSet::from([id]);
        loop {
            let mut parents = self
                .incoming(current)
                .filter(|e| e.kind == "contains")
                .map(|e| e.source.as_str());
            let Some(parent) = parents.next() else { break };
            ensure!(parents.all(|p| p == parent), "ambiguous containment parent");
            ensure!(seen.insert(parent), "cyclic containment");
            let n = &self.nodes[parent];
            result.push(n);
            current = &n.id;
        }
        Ok(result)
    }
    /// Report bounded DFS back-edge witnesses, not every elementary cycle in a dense graph.
    fn cycles(&self) -> (Vec<Vec<&str>>, bool) {
        let mut visited = BTreeSet::<&str>::new();
        let mut active = BTreeMap::<&str, usize>::new();
        let mut result = Vec::new();
        let mut steps = 0usize;
        for root in &self.files {
            if !visited.insert(root) {
                continue;
            }
            let mut path = vec![root.as_str()];
            active.insert(root, 0);
            let mut stack = vec![self.dependencies.get(root).into_iter().flatten()];
            while let Some(it) = stack.last_mut() {
                if let Some(next) = it.next() {
                    if let Some(i) = active.get(next.as_str()) {
                        let cycle = &path[*i..];
                        steps += cycle.len();
                        if result.len() == MAX_WITNESSES || steps > MAX_CYCLE_STEPS {
                            return (result, true);
                        }
                        result.push(cycle.to_vec());
                    } else if visited.insert(next) {
                        active.insert(next, path.len());
                        path.push(next.as_str());
                        stack.push(self.dependencies.get(next).into_iter().flatten());
                    }
                } else {
                    stack.pop();
                    if let Some(done) = path.pop() {
                        active.remove(done);
                    }
                }
            }
        }
        (result, false)
    }
}
fn field<'a>(a: &'a Value, k: &str) -> Result<&'a str> {
    a.get(k)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .with_context(|| format!("{k} must be a nonempty string"))
}
fn labeled<T: Serialize>(key: &str, v: T, partial: bool) -> Result<Value> {
    let mut r = json!({"partial":partial});
    r[key] = checked_graph_value(&v)?;
    Ok(r)
}
struct ByteBudget(usize);
impl Write for ByteBudget {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0 = self
            .0
            .checked_sub(buf.len())
            .ok_or_else(|| io::Error::other("local graph response exceeds byte budget"))?;
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
pub(crate) fn checked_graph_value<T: Serialize>(v: &T) -> Result<Value> {
    serde_json::to_writer(&mut ByteBudget(MAX_REPLY_BYTES - 512), v)?;
    Ok(serde_json::to_value(v)?)
}
