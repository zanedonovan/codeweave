//! A source-authenticated Java static field value read. No invocation,
//! reflection, inherited lookup or external classpath is imputed.
use super::{edge, kids, point, text, Ast, Edge, GraphFile, Node};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
#[derive(Default)]
pub(super) struct Reads {
    declarations: Vec<Declaration>,
    units: BTreeMap<String, Unit>,
    managed: BTreeMap<String, BTreeSet<usize>>,
}
struct Field {
    id: String,
    public: bool,
}
struct Declaration {
    pkg: String,
    path: String,
    id: String,
    public: bool,
    fields: BTreeMap<String, Vec<Option<Field>>>,
}
struct Site {
    source: String,
    receiver: String,
    field: String,
    line: u32,
    col: u32,
    member_col: u32,
}
struct Unit {
    pkg: String,
    imports: BTreeMap<String, Vec<String>>,
    sites: Vec<Site>,
}
fn named<'s>(n: Ast, src: &'s str) -> Option<&'s str> {
    Some(text(n.child_by_field_name("name")?, src))
}
fn ident(s: &str) -> bool {
    crate::resolution::ident(s)
}
fn mod_has(n: Ast, word: &str) -> bool {
    kids(n)
        .find(|n| n.kind() == "modifiers")
        .is_some_and(|m| (0..m.child_count()).any(|i| m.child(i).is_some_and(|c| c.kind() == word)))
}
fn package(root: Ast, src: &str) -> Option<String> {
    let Some(p) = kids(root).find(|n| n.kind() == "package_declaration") else {
        return Some(String::new());
    };
    let x = kids(p).find(|n| matches!(n.kind(), "identifier" | "scoped_identifier"))?;
    let s = text(x, src);
    s.split('.').all(ident).then(|| s.into())
}
fn prefix(pkg: &str, name: &str) -> String {
    if pkg.is_empty() {
        name.into()
    } else {
        format!("{pkg}::{name}")
    }
}
fn fq(pkg: &str, name: &str) -> String {
    if pkg.is_empty() {
        name.into()
    } else {
        format!("{pkg}.{name}")
    }
}
fn imports(root: Ast, src: &str) -> Option<BTreeMap<String, Vec<String>>> {
    let mut out = BTreeMap::<String, Vec<String>>::new();
    for i in kids(root).filter(|n| n.kind() == "import_declaration") {
        if text(i, src).contains('*')
            || (0..i.child_count()).any(|k| i.child(k).is_some_and(|c| c.kind() == "static"))
        {
            return None;
        }
        let q = text(kids(i).find(|n| n.kind() == "scoped_identifier")?, src);
        if !q.split('.').all(ident) {
            return None;
        }
        out.entry(q.rsplit('.').next()?.into())
            .or_default()
            .push(q.into());
    }
    Some(out)
}
fn ordinary_class(n: Ast) -> bool {
    n.kind() == "class_declaration"
        && !["private", "protected", "static"]
            .iter()
            .any(|m| mod_has(n, m))
        && !kids(n).any(|p| {
            matches!(
                p.kind(),
                "superclass" | "super_interfaces" | "type_parameters"
            )
        })
}
fn coordinate<'a>(f: &'a GraphFile, k: &str, q: &str, n: Ast, src: &str) -> Option<&'a Node> {
    let (line, col) = point(n, src);
    let mut rows = f.nodes.iter().filter(|x| {
        x.kind == k
            && x.qualified_name == q
            && x.start_line == line
            && x.start_column == col
            && x.end_line == n.end_position().row as u32 + 1
    });
    let r = rows.next()?;
    (rows.next().is_none() && f.nodes.iter().filter(|n| n.id == r.id).count() == 1).then_some(r)
}
fn declared(f: &GraphFile, pkg: &str, c: Ast, src: &str) -> Option<Declaration> {
    if !ordinary_class(c) {
        return None;
    }
    let name = named(c, src)?;
    let q = prefix(pkg, name);
    let n = coordinate(f, "class", &q, c, src)?;
    let mut out = Declaration {
        pkg: pkg.into(),
        path: f.path.clone(),
        id: n.id.clone(),
        public: mod_has(c, "public"),
        fields: BTreeMap::new(),
    };
    for d in kids(c.child_by_field_name("body")?).filter(|n| n.kind() == "field_declaration") {
        for v in kids(d).filter(|n| n.kind() == "variable_declarator") {
            let Some(name) = named(v, src) else {
                continue;
            };
            let value = (|| {
                if !mod_has(d, "static") || mod_has(d, "private") || mod_has(d, "protected") {
                    return None;
                }
                let fq = format!("{q}::{name}");
                let node = coordinate(f, "field", &fq, v, src)
                    .or_else(|| coordinate(f, "constant", &fq, v, src))?;
                Some(Field {
                    id: node.id.clone(),
                    public: mod_has(d, "public"),
                })
            })();
            out.fields.entry(name.into()).or_default().push(value);
        }
    }
    Some(out)
}
fn access(n: Ast) -> Option<(Ast, Ast)> {
    if n.kind() != "field_access" {
        return None;
    }
    let obj = n.child_by_field_name("object")?;
    let field = n.child_by_field_name("field")?;
    (obj.kind() == "identifier" && field.kind() == "identifier").then_some((obj, field))
}
fn direct_read(m: Ast) -> Option<(Ast, Ast)> {
    let body = m.child_by_field_name("body")?;
    let mut body = kids(body);
    let ret = body.next()?;
    if ret.kind() != "return_statement" || body.next().is_some() {
        return None;
    }
    access(kids(ret).next()?)
}
impl Reads {
    pub(super) fn scan(&mut self, f: &GraphFile, root: Ast, src: &str) {
        let Some(pkg) = package(root, src) else {
            return;
        };
        let mut refs = BTreeSet::<(u32, u32, &str)>::new();
        let mut values = BTreeSet::new();
        let mut pending = vec![root];
        let mut blocked = false;
        while let Some(n) = pending.pop() {
            pending.extend(kids(n));
            // This bridge manages only the direct-return family. Other
            // pre-existing field expression handling is not silently discarded.
            if n.kind() == "method_declaration" {
                if let Some((o, _)) = direct_read(n) {
                    let (l, c) = point(o, src);
                    refs.insert((l, c, text(o, src)));
                }
            }
            if matches!(
                n.kind(),
                "formal_parameter"
                    | "spread_parameter"
                    | "variable_declarator"
                    | "catch_formal_parameter"
                    | "enhanced_for_statement"
                    | "resource"
                    | "type_parameter"
                    | "type_pattern"
                    | "class_declaration"
                    | "interface_declaration"
                    | "enum_declaration"
                    | "record_declaration"
                    | "annotation_type_declaration"
            ) {
                if let Some(name) = named(n, src) {
                    let top_level_type = matches!(
                        n.kind(),
                        "class_declaration"
                            | "interface_declaration"
                            | "enum_declaration"
                            | "record_declaration"
                            | "annotation_type_declaration"
                    ) && n.parent() == Some(root);
                    if !top_level_type {
                        values.insert(name);
                    }
                } else if n.kind() == "type_parameter" {
                    if let Some(name) = kids(n).next() {
                        values.insert(text(name, src));
                    } else {
                        blocked = true;
                    }
                } else {
                    blocked = true;
                }
            }
            if matches!(n.kind(), "record_pattern" | "lambda_expression") {
                blocked = true;
            }
        }
        let managed = f
            .references
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                r.reference_kind == "references"
                    && refs.contains(&(r.line, r.column, &r.reference_name))
            })
            .map(|(i, _)| i)
            .collect::<BTreeSet<_>>();
        self.managed.insert(f.path.clone(), managed);
        // Java Unicode escape translation precedes lexing; a raw CST alone
        // does not certify that source tokens in such a unit reach javac.
        if src.contains("\\u") {
            return;
        }
        for c in kids(root).filter(|n| n.kind() == "class_declaration") {
            if let Some(d) = declared(f, &pkg, c, src) {
                self.declarations.push(d);
            }
        }
        let Some(imports) = imports(root, src) else {
            return;
        };
        if blocked {
            return;
        }
        let mut sites = Vec::new();
        for c in kids(root).filter(|n| ordinary_class(*n)) {
            let Some(name) = named(c, src) else {
                continue;
            };
            let Some(body) = c.child_by_field_name("body") else {
                continue;
            };
            for m in kids(body).filter(|n| n.kind() == "method_declaration") {
                if m.child_by_field_name("type_parameters").is_some() {
                    continue;
                }
                let Some((o, field)) = direct_read(m) else {
                    continue;
                };
                let recv = text(o, src);
                let field_name = text(field, src);
                if !ident(recv) || !ident(field_name) || values.contains(recv) {
                    continue;
                }
                let Some(method) = named(m, src) else {
                    continue;
                };
                let q = format!("{}::{method}", prefix(&pkg, name));
                let Some(caller) = coordinate(f, "method", &q, m, src) else {
                    continue;
                };
                let (line, col) = point(o, src);
                let (ml, member_col) = point(field, src);
                if ml != line {
                    continue;
                }
                sites.push(Site {
                    source: caller.id.clone(),
                    receiver: recv.into(),
                    field: field_name.into(),
                    line,
                    col,
                    member_col,
                });
            }
        }
        self.units.insert(
            f.path.clone(),
            Unit {
                pkg,
                imports,
                sites,
            },
        );
    }
    pub(super) fn managed(&self, path: &str) -> impl Iterator<Item = usize> + '_ {
        self.managed.get(path).into_iter().flatten().copied()
    }
    pub(super) fn apply(
        &self,
        files: &[GraphFile],
        projects: &BTreeMap<String, String>,
        unmarked: &BTreeSet<String>,
        covered: &BTreeSet<&str>,
    ) -> BTreeMap<String, Vec<Edge>> {
        let same = |a: &str, b: &str| match (projects.get(a), projects.get(b)) {
            (Some(x), Some(y)) => x == y,
            (None, None) => {
                unmarked.contains(a)
                    && unmarked.contains(b)
                    && Path::new(a).parent() == Path::new(b).parent()
            }
            _ => false,
        };
        // Include noneligible and compiler-owned rows in the uniqueness census.
        let mut all = BTreeMap::<String, Vec<&Node>>::new();
        for f in files.iter().filter(|f| f.language == "java") {
            let ns = f
                .nodes
                .iter()
                .find(|n| n.kind == "namespace" && n.qualified_name == n.name)
                .map(|n| n.name.as_str())
                .unwrap_or("");
            for n in f.nodes.iter().filter(|n| {
                matches!(
                    n.kind.as_str(),
                    "class" | "interface" | "enum" | "struct" | "type_alias"
                ) && n.qualified_name == prefix(ns, &n.name)
            }) {
                all.entry(fq(ns, &n.name)).or_default().push(n);
            }
        }
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        for (src, u) in &self.units {
            if covered.contains(src.as_str()) {
                continue;
            }
            for s in &u.sites {
                let local = fq(&u.pkg, &s.receiver);
                let key = if let Some(v) = u.imports.get(&s.receiver) {
                    let [q] = v.as_slice() else {
                        continue;
                    };
                    if q != &local
                        && all
                            .get(&local)
                            .is_some_and(|xs| xs.iter().any(|n| same(src, &n.file_path)))
                    {
                        continue;
                    }
                    q.clone()
                } else {
                    local
                };
                let mut candidates = all
                    .get(&key)
                    .into_iter()
                    .flatten()
                    .filter(|n| same(src, &n.file_path));
                let Some(n) = candidates.next() else {
                    continue;
                };
                if candidates.next().is_some() || covered.contains(n.file_path.as_str()) {
                    continue;
                }
                let Some(d) = self
                    .declarations
                    .iter()
                    .find(|d| d.id == n.id && d.path == n.file_path)
                else {
                    continue;
                };
                if d.pkg != u.pkg && !d.public {
                    continue;
                }
                let Some([Some(field)]) = d.fields.get(&s.field).map(Vec::as_slice) else {
                    continue;
                };
                if d.pkg != u.pkg && !field.public {
                    continue;
                }
                let es = out.entry(src.clone()).or_default();
                es.push(edge(
                    &s.source,
                    &d.id,
                    "references",
                    s.line,
                    s.col,
                    "java-static-value-declaration",
                ));
                es.push(edge(
                    &s.source,
                    &field.id,
                    "references",
                    s.line,
                    s.member_col,
                    "java-static-value-declaration",
                ));
            }
        }
        out
    }
}
