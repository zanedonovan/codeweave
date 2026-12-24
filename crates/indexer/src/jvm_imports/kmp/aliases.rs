//! Declaration references for an actual typealias to an ordinary, local
//! platform source class. This is intentionally not Kotlin classpath resolution.
use super::{
    child, ident, kids, point, role, signature, txt, Ast, Key, Kmp, Role, Scope, Shape, Signature,
};
use cg_core::{Edge, GraphFile, Node};
use std::collections::{BTreeMap, BTreeSet};

struct Anchor {
    path: String,
    id: String,
}
struct Alias {
    decl: Anchor,
    target: String,
    competing: Vec<String>,
    target_line: u32,
    target_col: u32,
}
struct Provider {
    decl: Anchor,
    methods: BTreeMap<String, Signature>,
}
#[derive(Default)]
pub(super) struct Bridge {
    aliases: BTreeMap<Key, Alias>,
    providers: BTreeMap<Key, Provider>,
    java_competitors: BTreeSet<Key>,
}
fn qualified(pkg: &str, name: &str) -> String {
    format!("{pkg}.{name}")
}
fn name<'s>(n: Ast, src: &'s str) -> Option<&'s str> {
    (n.kind() == "type_identifier" && ident(txt(n, src))).then(|| txt(n, src))
}
fn anchor(f: &GraphFile, n: Ast, pkg: &str, name: &str, kind: &str, src: &str) -> Option<Anchor> {
    let (line, col) = point(n, src);
    let qname = format!("{pkg}::{name}");
    let mut candidates = f.nodes.iter().filter(|row| {
        row.kind == kind
            && row.qualified_name == qname
            && row.start_line == line
            && row.start_column == col
            && row.end_line == n.end_position().row as u32 + 1
    });
    let r: &Node = candidates.next()?;
    if candidates.next().is_some() || f.nodes.iter().filter(|n| n.id == r.id).count() != 1 {
        return None;
    }
    Some(Anchor {
        path: f.path.clone(),
        id: r.id.clone(),
    })
}
fn ordinary<'s>(n: Ast, src: &'s str) -> Option<(&'s str, BTreeMap<String, Signature>)> {
    if n.kind() != "class_declaration" || !n.children(&mut n.walk()).any(|x| x.kind() == "class") {
        return None;
    }
    let mut items = kids(n);
    let first = items.next()?;
    let id = if first.kind() == "modifiers" {
        if txt(first, src) != "public" || kids(first).count() != 1 {
            return None;
        }
        items.next()?
    } else {
        first
    };
    let id = name(id, src)?;
    let mut methods = BTreeMap::new();
    if let Some(b) = items.next() {
        // No explicit constructor, primary parameters, inheritance, generic
        // provider, companion or unsupported body declaration is certified.
        if b.kind() != "class_body" {
            return None;
        }
        for m in kids(b) {
            if m.kind() != "function_declaration" {
                return None;
            }
            let key = txt(child(m, "simple_identifier")?, src);
            let sig = signature(m, src, None, true)?;
            if methods.insert(key.into(), sig).is_some() {
                return None;
            }
        }
    }
    items.next().is_none().then_some((id, methods))
}
fn alias(
    f: &GraphFile,
    n: Ast,
    pkg: &str,
    src: &str,
    imports: &BTreeMap<String, Vec<String>>,
) -> Option<(String, Alias)> {
    if n.kind() != "type_alias" || role(n, src) != Some(Role::Actual) {
        return None;
    }
    let v = kids(n).collect::<Vec<_>>();
    let [mods, id, target] = v.as_slice() else {
        return None;
    };
    if mods.kind() != "modifiers" || target.kind() != "user_type" {
        return None;
    }
    let id = name(*id, src)?;
    let parts = kids(*target)
        .map(|p| name(p, src))
        .collect::<Option<Vec<_>>>()?;
    let spelling = parts.join(".");
    if parts.is_empty() || txt(*target, src) != spelling {
        return None;
    }
    let mut competing = Vec::new();
    let target_name = if let [short] = parts.as_slice() {
        let local = qualified(pkg, short);
        if let Some(candidates) = imports.get(*short) {
            let [explicit] = candidates.as_slice() else {
                return None;
            };
            if explicit != &local {
                competing.push(local);
            }
            explicit.clone()
        } else {
            local
        }
    } else {
        // A type/import with a matching leading token or intermediate
        // qualified name could be a nested type; this profile declines it.
        if imports.contains_key(parts[0]) {
            return None;
        }
        competing.push(qualified(pkg, parts[0]));
        competing.extend((2..parts.len()).map(|i| parts[..i].join(".")));
        spelling
    };
    if target_name == qualified(pkg, id) {
        return None;
    }
    let decl = anchor(f, n, pkg, id, "type_alias", src)?;
    let (target_line, target_col) = point(*target, src);
    Some((
        id.into(),
        Alias {
            decl,
            target: target_name,
            competing,
            target_line,
            target_col,
        },
    ))
}
impl Bridge {
    // Java source in a scoped platform is veto-only. A visible same-name
    // class-like declaration is a possible competitor, not a Kotlin actualizer.
    pub(super) fn census_java(&mut self, f: &GraphFile, sc: &Scope) {
        for n in f.nodes.iter().filter(|n| {
            matches!(
                n.kind.as_str(),
                "class" | "interface" | "enum" | "struct" | "type_alias"
            )
        }) {
            let Some((pkg, tail)) = n.qualified_name.split_once("::") else {
                continue;
            };
            if !pkg.split('.').all(ident) || !tail.split("::").all(ident) {
                continue;
            }
            let key = format!("{pkg}.{}", tail.replace("::", "."));
            self.java_competitors.insert((sc.clone(), key));
        }
    }
    pub(super) fn scan(&mut self, f: &GraphFile, root: Ast, src: &str, sc: &Scope, pkg: &str) {
        if sc.1 == "commonMain" {
            return;
        }
        let Some(imports) = super::import_bindings(root, src) else {
            return;
        };
        for n in kids(root) {
            if let Some((id, a)) = alias(f, n, pkg, src, &imports) {
                self.aliases.insert((sc.clone(), qualified(pkg, &id)), a);
            }
            if let Some((id, methods)) = ordinary(n, src) {
                if let Some(decl) = anchor(f, n, pkg, id, "class", src) {
                    self.providers
                        .insert((sc.clone(), qualified(pkg, id)), Provider { decl, methods });
                }
            }
        }
    }
    pub(super) fn apply(&self, kmp: &Kmp, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        for (key, a) in &self.aliases {
            if !kmp.unique_id(key, &a.decl.id) || self.java_competitors.contains(key) {
                continue;
            }
            let common_scope = (key.0 .0.clone(), "commonMain".into());
            let expect_key = (common_scope.clone(), key.1.clone());
            let Some(expect) = kmp.unique(&expect_key) else {
                continue;
            };
            let Shape::Class(expected) = &expect.shape else {
                continue;
            };
            if expect.role != Role::Expect {
                continue;
            }
            // The common source and all visible platform candidates are part
            // of the binding scope, even when they are not eligible providers.
            if kmp.opaque.contains(&common_scope)
                || self.java_competitors.contains(&expect_key)
                || kmp
                    .census
                    .contains_key(&(common_scope.clone(), a.target.clone()))
                || self
                    .java_competitors
                    .contains(&(common_scope.clone(), a.target.clone()))
                || a.competing.iter().any(|name| {
                    [key.0.clone(), common_scope.clone()].iter().any(|sc| {
                        let candidate = (sc.clone(), name.clone());
                        kmp.census.contains_key(&candidate)
                            || self.java_competitors.contains(&candidate)
                    })
                })
            {
                continue;
            }
            let provider_key = (key.0.clone(), a.target.clone());
            let Some(provider) = self.providers.get(&provider_key) else {
                continue;
            };
            if !kmp.unique_id(&provider_key, &provider.decl.id)
                || self.java_competitors.contains(&provider_key)
                || !expected
                    .iter()
                    .all(|(m, sig)| provider.methods.get(m) == Some(sig))
                || [
                    expect.path.as_str(),
                    a.decl.path.as_str(),
                    provider.decl.path.as_str(),
                ]
                .iter()
                .any(|p| covered.contains(p))
            {
                continue;
            }
            out.entry(expect.path.clone()).or_default().push(Edge{
                source:expect.id.clone(),target:a.decl.id.clone(),kind:"references".into(),line:Some(expect.line),column:Some(expect.col),
                provenance:"heuristic".into(),metadata:serde_json::json!({"basis":"kotlin-local-actual-typealias","synthesizedBy":"kotlin-expect-actual","relation":"expect-to-alias","sourceSet":key.0.1,"runtimeVerified":false,"classpathVerified":false})
            });
            out.entry(a.decl.path.clone()).or_default().push(Edge{
                source:a.decl.id.clone(),target:provider.decl.id.clone(),kind:"references".into(),line:Some(a.target_line),column:Some(a.target_col),
                provenance:"heuristic".into(),metadata:serde_json::json!({"basis":"kotlin-local-actual-typealias","synthesizedBy":"kotlin-actual-typealias-target","relation":"alias-to-provider","sourceSet":key.0.1,"runtimeVerified":false,"classpathVerified":false})
            });
        }
        out
    }
}
