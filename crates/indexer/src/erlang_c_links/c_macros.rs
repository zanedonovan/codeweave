//! Single-level, root-confined C table macro resolution. Instead of running cpp,
//! project a verified parameter position from literal table-row invocations.
//! Only known declarations, direct quote includes and same-TU targets participate.
mod collect;
use super::*;
use std::path::{Component, Path};

type Unique<T> = BTreeMap<String, Option<T>>;
fn add<T>(m: &mut Unique<T>, key: String, v: T) {
    m.entry(key).and_modify(|p| *p = None).or_insert(Some(v));
}
fn get<'a, T>(m: &'a Unique<T>, key: &str) -> Option<&'a T> {
    m.get(key)?.as_ref()
}
fn ident(s: &str) -> bool {
    s.as_bytes()
        .first()
        .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
#[derive(Clone)]
enum FType {
    Callback,
    Nested(String, bool),
    Data,
}
#[derive(Clone)]
enum Define {
    Alias(String),
    Rows {
        arity: usize,
        braces: bool,
        projection: Vec<Option<usize>>,
    },
    Flag,
    Opaque,
}
struct Invocation {
    name: String,
    wrapped: bool,
    args: Vec<Option<String>>,
}
enum Event {
    Include(String),
    Define(String, Define),
    Layout(String, Vec<(String, FType)>),
    Table {
        ty: String,
        var: String,
        rows: Vec<Invocation>,
    },
}
enum Receiver {
    Param(String, bool),
    Array(String),
}
struct Site {
    owner: String,
    root: Receiver,
    chain: Vec<(String, bool)>,
    line: u32,
    col: u32,
}
#[derive(Default)]
struct Unit {
    events: Vec<Event>,
    sites: Vec<Site>,
    funcs: Unique<String>,
    guard: Option<String>,
    possible_escapes: BTreeSet<String>,
}
#[derive(Default)]
pub(super) struct Macros {
    units: BTreeMap<String, Unit>,
}
impl Macros {
    pub(super) fn scan(
        &mut self,
        path: &str,
        g: Option<&GraphFile>,
        s: &str,
        t: Node,
        guard: Option<String>,
    ) -> bool {
        if let Some(mut u) = collect::read(path, g, s, t) {
            u.guard = guard;
            self.units.insert(path.to_string(), u);
            true
        } else {
            // No macro/struct tokens means this producer has nothing to do.
            // Other omissions include size and unsupported syntax.
            !s.contains('#') && !s.contains("struct")
        }
    }
    pub(super) fn aux_requested(&self) -> BTreeSet<&str> {
        self.units
            .values()
            .filter(|u| !u.sites.is_empty())
            .flat_map(|u| &u.events)
            .filter_map(|e| {
                if let Event::Include(p) = e {
                    p.ends_with(".def").then_some(p.as_str())
                } else {
                    None
                }
            })
            .collect()
    }
    pub(super) fn edges(&self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        let mut output = BTreeMap::new();
        for (path, u) in self
            .units
            .iter()
            .filter(|(p, u)| !u.sites.is_empty() && !covered.contains(p.as_str()))
        {
            let Some(env) = self.scope(u, covered) else {
                continue;
            };
            let mut seen = BTreeSet::new();
            for site in &u.sites {
                let Some((ty, member)) = env.resolve(site) else {
                    continue;
                };
                let candidates = match &site.root {
                    Receiver::Param(_, _) => {
                        env.registered.get(&(ty.to_owned(), member.to_owned()))
                    }
                    Receiver::Array(var) => {
                        env.table_rows.get(&(var.to_owned(), member.to_owned()))
                    }
                };
                let Some(handlers) = candidates else {
                    continue;
                };
                if handlers.len() > 300 {
                    continue;
                }
                for name in handlers {
                    let Some(id) = get(&u.funcs, name) else {
                        continue;
                    };
                    if id == &site.owner || !seen.insert((&site.owner, id)) {
                        continue;
                    }
                    let line = site.line;
                    let via = format!("{ty}.{member}");
                    output.entry(path.to_owned()).or_insert_with(Vec::new).push(Edge{source:site.owner.clone(),target:id.clone(),kind:"calls".into(),line:Some(line),column:Some(site.col),provenance:"heuristic".into(),metadata:serde_json::json!({"synthesizedBy":"fn-pointer-dispatch","via":via,"registeredAt":format!("{path}:{line}"),"dispatchAt":format!("{path}:{line}")})});
                }
            }
        }
        output
    }
    fn scope<'a>(&'a self, u: &'a Unit, covered: &BTreeSet<&str>) -> Option<Env<'a>> {
        let mut env = Env::default();
        let scoped = std::iter::once(u).chain(u.events.iter().filter_map(|e| {
            if let Event::Include(p) = e {
                self.units.get(p)
            } else {
                None
            }
        }));
        for scope in scoped {
            env.unsafe_names
                .extend(scope.possible_escapes.iter().map(String::as_str));
        }
        for e in &u.events {
            if let Event::Include(p) = e {
                if covered.contains(p.as_str()) {
                    return None;
                }
                let header = self.units.get(p)?;
                if header
                    .guard
                    .as_ref()
                    .is_some_and(|name| !matches!(get(&env.defs, name), Some(Define::Flag)))
                {
                    continue;
                }
                for item in &header.events {
                    if matches!(item, Event::Include(_)) {
                        return None;
                    }
                    env.apply(item);
                }
            } else {
                env.apply(e);
            }
        }
        Some(env)
    }
}
#[derive(Default)]
struct Env<'a> {
    unsafe_names: BTreeSet<&'a str>,
    table_rows: BTreeMap<(String, String), BTreeSet<String>>,
    defs: Unique<&'a Define>,
    layouts: Unique<&'a [(String, FType)]>,
    tables: Unique<String>,
    registered: BTreeMap<(String, String), BTreeSet<String>>,
}
impl<'a> Env<'a> {
    fn apply(&mut self, e: &'a Event) {
        match e {
            Event::Define(k, d) => add(&mut self.defs, k.clone(), d),
            Event::Layout(k, fs) => add(&mut self.layouts, k.clone(), &fs[..]),
            Event::Table { ty, var, rows } => {
                if self.unsafe_names.contains(var.as_str()) {
                    return;
                }
                let ty = match self.defs.get(ty) {
                    None => ty,
                    Some(Some(Define::Alias(n))) => n,
                    _ => return,
                };
                let Some(fields) = get(&self.layouts, ty) else {
                    return;
                };
                add(&mut self.tables, var.clone(), ty.clone());
                for row in rows {
                    let Some(Define::Rows {
                        arity,
                        braces,
                        projection,
                    }) = get(&self.defs, &row.name)
                    else {
                        continue;
                    };
                    if *arity != row.args.len()
                        || *braces == row.wrapped
                        || projection.len() != fields.len()
                    {
                        continue;
                    }
                    for ((member, kind), i) in fields.iter().zip(projection) {
                        if !matches!(kind, FType::Callback) {
                            continue;
                        }
                        let Some(name) = i.and_then(|i| row.args.get(i)).and_then(Option::as_ref)
                        else {
                            continue;
                        };
                        self.table_rows
                            .entry((var.clone(), member.clone()))
                            .or_default()
                            .insert(name.clone());
                        self.registered
                            .entry((ty.clone(), member.clone()))
                            .or_default()
                            .insert(name.clone());
                    }
                }
            }
            Event::Include(_) => (),
        }
    }
    fn resolve<'s>(&'s self, site: &'s Site) -> Option<(&'s str, &'s str)> {
        let (mut ty, mut pointer) = match &site.root {
            Receiver::Param(t, p) => (t.as_str(), *p),
            Receiver::Array(var) => (get(&self.tables, var)?.as_str(), false),
        };
        for (i, (field, arrow)) in site.chain.iter().enumerate() {
            if pointer != *arrow {
                return None;
            }
            match &get(&self.layouts, ty)?.iter().find(|(f, _)| f == field)?.1 {
                FType::Callback if i + 1 == site.chain.len() => return Some((ty, field)),
                FType::Nested(st, p) => {
                    ty = st;
                    pointer = *p
                }
                _ => return None,
            }
        }
        None
    }
}
fn local(from: &str, p: &str) -> Option<String> {
    if p.is_empty()
        || p.contains(['\\', ':'])
        || !p.is_ascii()
        || !p.split('/').all(|c| !c.is_empty() && c != "." && c != "..")
    {
        return None;
    }
    let path = Path::new(p);
    if path
        .components()
        .any(|c| !matches!(c, Component::Normal(_)))
    {
        return None;
    }
    let dir = from.rsplit_once('/').map(|(d, _)| d);
    Some(dir.map_or_else(|| p.to_string(), |d| format!("{d}/{p}")))
}
