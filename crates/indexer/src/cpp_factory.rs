//! Declared C++ factory result navigation. Quote-included headers are identities,
//! not hints: accepting a same-spelled class in another target is unsound.
mod consumer;
mod declarations;
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap as Map, BTreeSet as Set};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Value,
    Reference,
    Pointer,
    Unique,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Ty {
    name: String,
    shape: Shape,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arg {
    StringRef,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Sig {
    result: Ty,
    args: Vec<Arg>,
}
#[derive(Clone)]
struct Decl {
    sig: Sig,
    public: bool,
    static_: bool,
}
#[derive(Default)]
struct Header {
    classes: Map<String, Map<String, Vec<Decl>>>,
    free: Map<String, Vec<Decl>>,
    standards: Set<String>,
}
struct Def {
    qname: String,
    sig: Sig,
    id: String,
}
#[derive(Default)]
struct Source {
    include: String,
    defs: Vec<Def>,
    incomplete: bool,
}
#[derive(Default)]
pub(super) struct Bridge {
    headers: Map<String, Header>,
    opaque_headers: Set<String>,
    sources: Map<String, (Source, Vec<consumer::Call>)>,
}
fn one<T>(v: &[T]) -> Option<&T> {
    if let [x] = v {
        Some(x)
    } else {
        None
    }
}
impl Bridge {
    pub(super) fn scan(&mut self, f: &GraphFile, s: &str) {
        if f.language != "cpp" {
            return;
        }
        let mut parser = tree_sitter::Parser::new();
        let Some(t) = cg_kernel::grammar_for("cpp")
            .and_then(|g| parser.set_language(&g).ok())
            .and_then(|_| parser.parse(s, None))
        else {
            return;
        };
        let root = t.root_node();
        if matches!(f.path.rsplit('.').next(), Some("h" | "hpp" | "hh" | "hxx")) {
            if root.has_error() {
                return;
            }
            if let Some(h) = declarations::header(root, s) {
                self.headers.insert(f.path.clone(), h);
            }
        } else if let Some(unit) = (!root.has_error())
            .then(|| declarations::source(f, root, s))
            .flatten()
        {
            if unit.incomplete {
                self.opaque_headers
                    .extend(declarations::quote_scopes(f, root, s));
            }
            self.sources
                .insert(f.path.clone(), (unit, consumer::calls(f, root, s)));
        } else {
            // A second body in a multi-include or otherwise opaque unit may implement
            // exactly the same method. Its known local headers remain veto witnesses.
            self.opaque_headers
                .extend(declarations::quote_scopes(f, root, s));
        }
    }
    pub(super) fn apply(self, covered: &Set<&str>) -> Map<String, Vec<Edge>> {
        let incomplete: Set<_> = self
            .sources
            .values()
            .filter(|(u, _)| u.incomplete)
            .map(|(u, _)| u.include.as_str())
            .collect();
        let mut defs: Map<_, Vec<_>> = Map::new();
        for (p, (u, _)) in &self.sources {
            for d in &u.defs {
                defs.entry((u.include.as_str(), d.qname.as_str()))
                    .or_default()
                    .push((p, d));
            }
        }
        let mut out = Map::new();
        for (p, (u, calls)) in &self.sources {
            if self.opaque_headers.contains(&u.include)
                || incomplete.contains(u.include.as_str())
                || covered.contains(p.as_str())
                || covered.contains(u.include.as_str())
            {
                continue;
            }
            let Some(h) = self.headers.get(&u.include) else {
                continue;
            };
            let body = |q: &str, sig: &Sig| {
                let (path, d) = one(defs.get(&(u.include.as_str(), q))?)?;
                (!covered.contains(path.as_str()) && &d.sig == sig).then_some(d.id.as_str())
            };
            for c in calls {
                if let Some((decl, owner, via_std)) = c.target(h, &body) {
                    let q = format!("{owner}::{}", c.method);
                    if let Some(id) = body(&q, &decl.sig) {
                        out.entry(p.clone()).or_insert_with(Vec::new).push(Edge{source:c.from.clone(),target:id.into(),kind:"calls".into(),line:Some(c.line),column:Some(c.col),provenance:"heuristic".into(),metadata:serde_json::json!({"basis":"cpp-declared-factory-consumer","receiverType":owner,"header":u.include,"standardLibrarySpelling":via_std,"runtimeVerified":false})});
                    }
                }
            }
        }
        out
    }
}
