use super::*;
use serde_json::json;
type Callback = (String, usize);
#[derive(Default)]
pub(super) struct Behaviours {
    modules: Vec<Module>,
}
struct Module {
    path: String,
    name: String,
    declares: BTreeSet<Callback>,
    implements: BTreeSet<String>,
    functions: BTreeMap<Callback, String>,
    sites: Vec<(String, Callback, u32, u32)>,
}
fn atom(s: &str, n: Node) -> String {
    text(s, n).trim_matches('\'').into()
}
fn arguments(n: Node) -> Option<usize> {
    let a = field(n, "args")?;
    let mut c = a.walk();
    let count = a.children_by_field_name("args", &mut c).count();
    Some(count)
}
impl Behaviours {
    pub(super) fn scan(&mut self, g: &GraphFile, s: &str, root: Node) {
        let mut names = g.nodes.iter().filter(|x| x.kind == "namespace");
        let Some(ns) = names.next() else { return };
        if names.next().is_some() {
            return;
        }
        let mut module = Module {
            path: g.path.clone(),
            name: ns.name.clone(),
            declares: BTreeSet::new(),
            implements: BTreeSet::new(),
            functions: BTreeMap::new(),
            sites: vec![],
        };
        let mut exports = BTreeSet::new();
        let mut all = false;
        for n in children(root) {
            match n.kind() {
                "callback" => {
                    if let Some((name, k)) = field(n, "fun")
                        .filter(|f| f.kind() == "atom")
                        .and_then(|f| field(n, "sigs").and_then(arguments).map(|k| (f, k)))
                    {
                        module.declares.insert((atom(s, name), k));
                    }
                }
                "behaviour_attribute" => {
                    if let Some(b) = field(n, "name").filter(|b| b.kind() == "atom") {
                        module.implements.insert(atom(s, b));
                    }
                }
                "export_attribute" => {
                    for fa in children(n).into_iter().filter(|c| c.kind() == "fa") {
                        if let (Some(f), Some(a)) = (field(fa, "fun"), field(fa, "arity")) {
                            let digits = text(s, a).trim_start_matches('/').trim();
                            if let Ok(k) = digits.parse() {
                                exports.insert((atom(s, f), k));
                            }
                        }
                    }
                }
                "compile_options_attribute" => traverse(n, |c| {
                    if c.kind() == "atom" && text(s, c) == "export_all" {
                        all = true
                    }
                }),
                _ => {}
            }
        }
        let mut duplicates = BTreeSet::new();
        for form in children(root)
            .into_iter()
            .filter(|c| c.kind() == "fun_decl")
        {
            let Some(clause) = field(form, "clause") else {
                continue;
            };
            let Some((name, k)) = field(clause, "name").zip(arguments(clause)) else {
                continue;
            };
            let key = (atom(s, name), k);
            let line = form.start_position().row as u32 + 1;
            let mut defs = g.nodes.iter().filter(|f| {
                f.kind == "function"
                    && f.name == key.0
                    && f.start_line <= line
                    && line <= f.end_line
            });
            let Some(owner) = defs.next() else { continue };
            if defs.next().is_some() {
                continue;
            }
            if all || exports.contains(&key) {
                if let Some(prev) = module.functions.insert(key.clone(), owner.id.clone()) {
                    if prev != owner.id {
                        duplicates.insert(key.clone());
                    }
                }
            }
            traverse(form, |n| {
                if n.kind() != "remote" {
                    return;
                }
                let Some(m) = field(n, "module").and_then(|m| field(m, "module")) else {
                    return;
                };
                if m.kind() != "var" {
                    return;
                }
                let Some(call) = field(n, "fun").filter(|f| f.kind() == "call") else {
                    return;
                };
                let Some(f) = field(call, "expr").filter(|f| f.kind() == "atom") else {
                    return;
                };
                let Some(a) = arguments(call) else { return };
                let (line, col) = position(n, s);
                module
                    .sites
                    .push((owner.id.clone(), (atom(s, f), a), line, col));
            });
        }
        for k in duplicates {
            module.functions.remove(&k);
        }
        self.modules.push(module);
    }
    pub(super) fn apply(self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        let mut declared: BTreeMap<&Callback, Vec<&Module>> = BTreeMap::new();
        let mut modules = BTreeMap::<&str, usize>::new();
        for m in &self.modules {
            *modules.entry(&m.name).or_default() += 1;
            for k in &m.declares {
                declared.entry(k).or_default().push(m);
            }
        }
        let mut links = BTreeMap::<String, Vec<Edge>>::new();
        let mut seen = BTreeSet::new();
        for src in &self.modules {
            if covered.contains(src.path.as_str()) {
                continue;
            }
            for (owner, key, line, col) in &src.sites {
                let Some([behaviour]) = declared.get(key).map(|x| x.as_slice()) else {
                    continue;
                };
                if modules[behaviour.name.as_str()] != 1 {
                    continue;
                }
                let targets = self
                    .modules
                    .iter()
                    .filter(|m| {
                        modules[m.name.as_str()] == 1 && m.implements.contains(&behaviour.name)
                    })
                    .filter_map(|m| m.functions.get(key).map(|id| (m, id)))
                    .collect::<Vec<_>>();
                if targets.len() > 24 {
                    continue;
                }
                for (m, id) in targets {
                    if id == owner || covered.contains(m.path.as_str()) || !seen.insert((owner, id))
                    {
                        continue;
                    }
                    links.entry(src.path.clone()).or_default().push(Edge{source:owner.clone(),target:id.clone(),kind:"calls".into(),line:Some(*line),column:Some(*col),provenance:"heuristic".into(),metadata:json!({"synthesizedBy":"erlang-behaviour","via":format!("{}:{}/{}",behaviour.name,key.0,key.1),"registeredAt":format!("{}:{}",src.path,line),"dispatchAt":format!("{}:{}",src.path,line)})});
                }
            }
        }
        links
    }
}
