//! Static Kotlin value imports by declared JVM package, not file name. No
//! Gradle/Maven classpath, overload dispatch, extension lookup or runtime DI.
mod companion;
mod kmp;
use cg_core::{Edge, GraphFile, Node, Reference};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node as Ast, Parser};

#[derive(Default)]
pub(super) struct Bridge {
    companion: companion::Companion,
    kmp: kmp::Kmp,
    defs: BTreeMap<String, Vec<Def>>,
    uses: Vec<Site>,
}
struct Def {
    path: String,
    id: String,
    kind: String,
    eligible: bool,
    top_level: bool,
    zero_args: bool,
}
struct Site {
    path: String,
    site: Reference,
    key: String,
    action: Action,
}
#[derive(Clone, Copy)]
enum Action {
    Import,
    Call,
    Method,
}
fn kids(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn child<'t>(n: Ast<'t>, kind: &str) -> Option<Ast<'t>> {
    kids(n).find(|n| n.kind() == kind)
}
fn txt<'s>(n: Ast<'_>, src: &'s str) -> &'s str {
    &src[n.byte_range()]
}
fn ident(s: &str) -> bool {
    crate::resolution::ident(s)
}
fn point(n: Ast, src: &str) -> (u32, u32) {
    let p = n.start_position();
    (
        p.row as u32 + 1,
        src[n.start_byte() - p.column..n.start_byte()]
            .encode_utf16()
            .count() as u32,
    )
}
fn parse(src: &str, lang: &str) -> Option<tree_sitter::Tree> {
    let mut p = Parser::new();
    p.set_language(&cg_kernel::grammar_for(lang)?).ok()?;
    p.parse(src, None)
}
fn no_args(n: Ast<'_>) -> bool {
    child(n, "call_suffix")
        .and_then(|s| child(s, "value_arguments"))
        .is_some_and(|p| kids(p).next().is_none())
}
fn call<'s>(n: Ast<'_>, src: &'s str) -> Option<(&'s str, Option<&'s str>)> {
    if n.kind() != "call_expression" || !no_args(n) {
        return None;
    }
    let callee = kids(n).next()?;
    match callee.kind() {
        "simple_identifier" => Some((txt(callee, src), None)),
        "navigation_expression" => {
            let mut cc = kids(callee);
            let recv = cc.next()?;
            let suffix = cc.next()?;
            if recv.kind() != "call_expression"
                || !no_args(recv)
                || suffix.kind() != "navigation_suffix"
                || cc.next().is_some()
            {
                return None;
            }
            let base = kids(recv).next()?;
            let m = child(suffix, "simple_identifier")?;
            (base.kind() == "simple_identifier" && txt(suffix, src).trim_start().starts_with('.'))
                .then(|| (txt(base, src), Some(txt(m, src))))
        }
        _ => None,
    }
}
/// Source-certify whether an unqualified zero-argument call could be a
/// default construction/ordinary function. Declarations unsuitable for
/// calling still participate in ambiguity detection and import lookup.
fn certified_arity(n: Ast<'_>, src: &str, kotlin: bool) -> bool {
    let mods = child(n, "modifiers").map(|m| txt(m, src)).unwrap_or("");
    if mods.split_whitespace().any(|w| {
        matches!(
            w,
            "abstract" | "sealed" | "inner" | "suspend" | "expect" | "external"
        )
    }) {
        return false;
    }
    match n.kind() {
        "class_declaration" => {
            if kotlin && !n.children(&mut n.walk()).any(|x| x.kind() == "class") {
                return false;
            }
            if child(n, "primary_constructor").is_some() || child(n, "type_parameters").is_some() {
                return false;
            }
            child(n, "class_body").is_none_or(|b| {
                !kids(b).any(|p| {
                    matches!(
                        p.kind(),
                        "secondary_constructor" | "constructor_declaration" | "companion_object"
                    )
                })
            })
        }
        "function_declaration" | "method_declaration" => {
            // Receiver-qualified extension functions do not dispatch as a zero-argument unqualified function here.
            if kotlin
                && n.children(&mut n.walk())
                    .any(|c| matches!(c.kind(), "receiver_type" | "."))
            {
                return false;
            }
            child(
                n,
                if kotlin {
                    "function_value_parameters"
                } else {
                    "formal_parameters"
                },
            )
            .is_some_and(|p| kids(p).next().is_none())
        }
        _ => false,
    }
}
impl Bridge {
    pub fn scan(&mut self, f: &GraphFile, src: &str) {
        let kotlin = f.language == "kotlin";
        if !kotlin && f.language != "java" {
            return;
        }
        self.companion.census(f);
        self.kmp.census(f);
        // A recovery diagnostic is not itself proof. Recompute the same full-file,
        // byte-aligned certificate as the extractor; unrelated malformed JVM files
        // never enter import/type resolution through this path (including cache hits).
        let repaired = kotlin
            && f.diagnostics.iter().any(|entry| {
                serde_json::from_str::<serde_json::Value>(entry).is_ok_and(|d| {
                    d["code"] == "parse_recovery"
                        && d["reason"] == cg_kernel::KOTLIN_MEMBER_RECOVERY
                        && d["partial"] == true
                })
            });
        let Some(tree) = (if repaired {
            cg_kernel::certified_kotlin_member_tree(src)
        } else {
            parse(src, &f.language)
        }) else {
            return;
        };
        if tree.root_node().has_error() {
            return;
        }
        if kotlin {
            self.companion.scan(f, tree.root_node(), src);
            self.kmp.scan(f, tree.root_node(), src);
        }
        let namespaces: Vec<_> = f
            .nodes
            .iter()
            .filter(|n| n.kind == "namespace" && n.name == n.qualified_name)
            .collect();
        let [ns] = namespaces.as_slice() else { return };
        let prefix = format!("{}::", ns.name);
        let mut symbols = BTreeMap::<(u32, &str), Vec<&Node>>::new();
        for n in &f.nodes {
            if matches!(
                n.kind.as_str(),
                "function" | "method" | "class" | "interface" | "enum" | "type_alias"
            ) && n.qualified_name.starts_with(&prefix)
            {
                symbols
                    .entry((n.start_line, n.name.as_str()))
                    .or_default()
                    .push(n);
            }
        }
        let mut imports = BTreeMap::<String, Vec<String>>::new();
        let mut masked = BTreeSet::<String>::new();
        let mut calls = BTreeMap::<(u32, u32, String), (String, Option<String>)>::new();
        let mut cursor = tree.walk();
        loop {
            let n = cursor.node();
            match n.kind() {
                "import_header" if kotlin => {
                    if let Some(id) = child(n, "identifier") {
                        let full = txt(id, src);
                        if !txt(n, src).contains('*')
                            && crate::import_catalog::jvm_import_key(&f.language, "imports", full)
                                .is_some()
                        {
                            let alias = child(n, "import_alias")
                                .and_then(|a| kids(a).next())
                                .map(|x| txt(x, src))
                                .or_else(|| full.rsplit('.').next());
                            if let Some(a) = alias.filter(|a| ident(a)) {
                                imports.entry(a.into()).or_default().push(full.into())
                            }
                        }
                    }
                }
                "parameter"
                | "class_parameter"
                | "variable_declaration"
                | "catch_block"
                | "type_parameter"
                | "type_alias"
                    if kotlin =>
                {
                    if let Some(a) =
                        child(n, "simple_identifier").or_else(|| child(n, "type_identifier"))
                    {
                        masked.insert(txt(a, src).into());
                    }
                }
                "class_declaration"
                | "function_declaration"
                | "method_declaration"
                | "interface_declaration"
                | "enum_declaration" => {
                    let name = n.child_by_field_name("name").or_else(|| {
                        child(
                            n,
                            if n.kind() == "function_declaration" {
                                "simple_identifier"
                            } else {
                                "type_identifier"
                            },
                        )
                    });
                    if let Some(name) = name {
                        let name = txt(name, src);
                        if kotlin {
                            masked.insert(name.into());
                        }
                        let line = n.start_position().row as u32 + 1;
                        if let Some(nodes) = symbols.get(&(line, name)) {
                            for sym in nodes {
                                // Range ownership disambiguates two named identifiers on a line.
                                if sym.end_line != n.end_position().row as u32 + 1 {
                                    continue;
                                }
                                let tail = sym.qualified_name.strip_prefix(&prefix).unwrap_or("");
                                if !tail.split("::").all(ident) {
                                    continue;
                                }
                                let key = format!("{}.{}", ns.name, tail.replace("::", "."));
                                self.defs.entry(key).or_default().push(Def {
                                    path: f.path.clone(),
                                    id: sym.id.clone(),
                                    kind: sym.kind.clone(),
                                    top_level: !tail.contains("::"),
                                    eligible: sym.metadata["visibility"] == "public"
                                        && sym.metadata["isStatic"] != true,
                                    zero_args: certified_arity(n, src, kotlin),
                                });
                            }
                        }
                    }
                }
                "call_expression" if kotlin => {
                    if let Some((base, m)) = call(n, src) {
                        let (l, c) = point(n, src);
                        calls.insert(
                            (
                                l,
                                c,
                                m.map_or_else(|| base.into(), |v| format!("{base}().{v}")),
                            ),
                            (base.into(), m.map(String::from)),
                        );
                    }
                }
                _ => (),
            }
            if cursor.goto_first_child() {
                continue;
            }
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    break;
                }
            }
            if cursor.node() == tree.root_node() {
                break;
            }
        }
        if !kotlin {
            return;
        }
        for r in &f.references {
            let (key, action) = match r.reference_kind.as_str() {
                "imports"
                    if imports
                        .values()
                        .any(|v| matches!(v.as_slice(),[one] if one==&r.reference_name)) =>
                {
                    (r.reference_name.clone(), Action::Import)
                }
                "calls" => {
                    let Some((base, member)) =
                        calls.get(&(r.line, r.column, r.reference_name.clone()))
                    else {
                        continue;
                    };
                    if masked.contains(base) {
                        continue;
                    }
                    let Some([import]) = imports.get(base).map(Vec::as_slice) else {
                        continue;
                    };
                    (
                        member
                            .as_ref()
                            .map_or_else(|| import.clone(), |m| format!("{import}.{m}")),
                        if member.is_some() {
                            Action::Method
                        } else {
                            Action::Call
                        },
                    )
                }
                _ => continue,
            };
            self.uses.push(Site {
                path: f.path.clone(),
                site: r.clone(),
                key,
                action,
            });
        }
    }
    pub fn apply(self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        let mut out = self.companion.apply(covered);
        for (p, es) in self.kmp.apply(covered) {
            out.entry(p).or_default().extend(es);
        }

        for s in self.uses {
            let Some(def) = self
                .defs
                .get(&s.key)
                .and_then(|v| crate::import_catalog::unique(v.iter()))
            else {
                continue;
            };
            if covered.contains(s.path.as_str())
                || covered.contains(def.path.as_str())
                || !def.eligible
            {
                continue;
            }
            let relation = match (s.action, def.kind.as_str()) {
                (Action::Import, _) if def.top_level => "imports",
                (Action::Call, "function") if def.top_level && def.zero_args => "calls",
                (Action::Call, "class") if def.top_level && def.zero_args => "instantiates",
                (Action::Method, "method") if def.zero_args => {
                    let Some((class, _)) = s.key.rsplit_once('.') else {
                        continue;
                    };
                    let Some([class]) = self.defs.get(class).map(Vec::as_slice) else {
                        continue;
                    };
                    if !class.top_level
                        || class.kind != "class"
                        || !class.zero_args
                        || !class.eligible
                        || class.path != def.path
                    {
                        continue;
                    }
                    "calls"
                }
                _ => continue,
            };
            out.entry(s.path).or_insert_with(Vec::new).push(Edge{source:s.site.from_node_id,target:def.id.clone(),kind:relation.into(),line:Some(s.site.line),column:Some(s.site.column),provenance:"heuristic".into(),metadata:serde_json::json!({"basis":"jvm-source-import","classpathVerified":false})});
        }
        out
    }
}
