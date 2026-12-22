use super::*;
use crate::spring_events::Unit;
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};
const WEB: &str = "org.springframework.web.bind.annotation";
struct Annotation<'a> {
    mark: Ast<'a>,
    name: Ast<'a>,
    path: Option<String>,
}
fn annotations<'a>(n: Ast<'a>, s: &str, lang: &str) -> Vec<Annotation<'a>> {
    let Some(mods) = child(n, "modifiers") else {
        return vec![];
    };
    kids(mods)
        .filter(|a| matches!(a.kind(), "annotation" | "marker_annotation"))
        .filter_map(|a| {
            if lang == "kotlin" {
                let val = only(a)?;
                let (name, args) = if val.kind() == "user_type" {
                    (val, None)
                } else {
                    (child(val, "user_type")?, child(val, "value_arguments"))
                };
                return Some(Annotation {
                    mark: a,
                    name,
                    path: match args {
                        None => Some(String::new()),
                        Some(args) => only(args)
                            .and_then(only)
                            .and_then(|v| lit(v, s))
                            .map(String::from),
                    },
                });
            }
            let name = a.child_by_field_name("name")?;
            let path = match a.child_by_field_name("arguments") {
                None => Some(String::new()),
                Some(args) if kids(args).next().is_none() => Some(String::new()),
                Some(args) => only(args)
                    .and_then(|v| {
                        if v.kind() == "element_value_pair" {
                            let k = v.child_by_field_name("key")?;
                            matches!(text(k, s), "path" | "value")
                                .then(|| v.child_by_field_name("value"))
                                .flatten()
                        } else {
                            Some(v)
                        }
                    })
                    .and_then(|v| lit(v, s))
                    .map(String::from),
            };
            Some(Annotation {
                mark: a,
                name,
                path,
            })
        })
        .collect()
}
fn verb(name: &str) -> Option<&'static str> {
    match name {
        "GetMapping" => Some("GET"),
        "PostMapping" => Some("POST"),
        "PutMapping" => Some("PUT"),
        "PatchMapping" => Some("PATCH"),
        "DeleteMapping" => Some("DELETE"),
        _ => None,
    }
}
fn joined(prefix: &str, tail: &str) -> Option<String> {
    let safe = |s: &str| {
        s.is_empty()
            || s.starts_with('/')
                && !s.contains("//")
                && !s.bytes().any(|b| b.is_ascii_whitespace())
                && !s.split('/').any(|p| matches!(p, "." | ".."))
    };
    if !safe(prefix) || !safe(tail) {
        return None;
    }
    Some(format!(
        "/{}",
        [prefix.trim_matches('/'), tail.trim_matches('/')]
            .into_iter()
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>()
            .join("/")
    ))
}
pub(super) fn candidates<'a>(n: Ast<'a>, s: &str, lang: &str) -> Vec<Hit<'a>> {
    if !matches!(
        (lang, n.kind()),
        ("kotlin", "function_declaration") | ("java", "method_declaration")
    ) {
        return vec![];
    }
    let Some(member) = n
        .child_by_field_name("name")
        .or_else(|| child(n, "simple_identifier"))
    else {
        return vec![];
    };
    let mut class = n.parent();
    while let Some(v) = class {
        if v.kind() == "class_declaration" {
            break;
        }
        class = v.parent()
    }
    let ancestors = class.map(|c| annotations(c, s, lang)).unwrap_or_default();
    let mut prefixes = ancestors
        .iter()
        .filter(|a| text(a.name, s) == "RequestMapping");
    let pre = match prefixes.next() {
        None => "",
        Some(a) => match a.path.as_deref() {
            Some(p) => p,
            None => return vec![],
        },
    };
    if prefixes.next().is_some() {
        return vec![];
    }
    annotations(n, s, lang)
        .into_iter()
        .filter_map(|a| {
            Some(Hit::new(
                a.mark,
                member,
                format!(
                    "{} {}",
                    verb(text(a.name, s))?,
                    joined(pre, a.path.as_deref()?)?
                ),
                text(member, s),
            ))
        })
        .collect()
}
#[derive(Default)]
pub(crate) struct Routes {
    pending: Vec<(String, String, Node, String)>,
    counterfeit: bool,
    declared: BTreeMap<String, usize>,
}
impl Routes {
    pub(crate) fn scan(&mut self, f: &GraphFile, s: &str) {
        if f.language != "java" || !s.contains("package") {
            return;
        }
        let mut p = Parser::new();
        let Some(t) = cg_kernel::grammar_for("java")
            .and_then(|g| p.set_language(&g).ok())
            .and_then(|_| p.parse(s, None))
        else {
            return;
        };
        let root = t.root_node();
        let package = kids(root)
            .find(|n| n.kind() == "package_declaration")
            .and_then(|d| kids(d).find(|n| matches!(n.kind(), "identifier" | "scoped_identifier")))
            .map(|n| {
                walk(n)
                    .filter(|x| x.kind() == "identifier")
                    .map(|x| text(x, s))
                    .collect::<Vec<_>>()
                    .join(".")
            });
        let Some(package) = package else { return };
        if package == WEB {
            self.counterfeit = true;
            return;
        }
        let types: Vec<_> = kids(root)
            .filter(|n| {
                matches!(
                    n.kind(),
                    "class_declaration"
                        | "interface_declaration"
                        | "record_declaration"
                        | "enum_declaration"
                        | "annotation_type_declaration"
                )
            })
            .collect();
        for d in &types {
            if let Some(name) = d.child_by_field_name("name") {
                *self
                    .declared
                    .entry(format!("{package}.{}", text(name, s)))
                    .or_default() += 1
            }
        }
        if root.has_error() || !s.contains(WEB) {
            return;
        }
        let Some(u) = Unit::new(root, s) else { return };
        let [cl] = types.as_slice() else { return };
        if cl.kind() != "class_declaration"
            || ["type_parameters", "superclass", "interfaces"]
                .iter()
                .any(|k| cl.child_by_field_name(k).is_some())
        {
            return;
        }
        let short = |a: &Annotation| {
            u.resolve(a.name)
                .and_then(|q| q.strip_prefix(&format!("{WEB}.")).map(String::from))
        };
        let token = |n: Ast<'_>, k: &str| {
            child(n, "modifiers").is_some_and(|m| {
                (0..m.child_count())
                    .filter_map(|i| m.child(i))
                    .any(|x| x.kind() == k)
            })
        };
        if !token(*cl, "public") || token(*cl, "abstract") {
            return;
        }
        let mut rest = false;
        let mut prefix = None;
        for a in annotations(*cl, s, "java") {
            match short(&a).as_deref() {
                Some("RestController") if !rest && a.path.as_deref() == Some("") => rest = true,
                Some("RequestMapping") if prefix.is_none() => {
                    let Some(p) = a.path else { return };
                    prefix = Some(p)
                }
                _ => return,
            }
        }
        if !rest {
            return;
        }
        let (Some(name), Some(body)) = (
            cl.child_by_field_name("name"),
            cl.child_by_field_name("body"),
        ) else {
            return;
        };
        if kids(body).any(|n| {
            matches!(
                n.kind(),
                "class_declaration"
                    | "record_declaration"
                    | "interface_declaration"
                    | "enum_declaration"
                    | "annotation_type_declaration"
            )
        }) {
            return;
        }
        let clname = text(name, s);
        let methods = kids(body)
            .filter(|n| n.kind() == "method_declaration")
            .collect::<Vec<_>>();
        let mut counts = BTreeMap::new();
        for m in &methods {
            if let Some(h) = m.child_by_field_name("name") {
                *counts.entry(text(h, s)).or_insert(0) += 1
            }
        }
        for m in methods {
            if m.child_by_field_name("body").is_none()
                || m.child_by_field_name("type_parameters").is_some()
                || !token(m, "public")
                || token(m, "static")
            {
                continue;
            }
            let Some(h) = m.child_by_field_name("name") else {
                continue;
            };
            let hname = text(h, s);
            if counts.get(hname) != Some(&1) {
                continue;
            }
            let list = annotations(m, s, "java");
            let [a] = list.as_slice() else { continue };
            let Some(v) = short(a).as_deref().and_then(verb) else {
                continue;
            };
            let Some(path) = a
                .path
                .as_deref()
                .and_then(|p| joined(prefix.as_deref().unwrap_or(""), p))
            else {
                continue;
            };
            let q = format!("{}::{clname}::{hname}", u.package);
            let mut target = f.nodes.iter().filter(|x| {
                x.kind == "method"
                    && x.qualified_name == q
                    && x.start_line == m.start_position().row as u32 + 1
                    && x.end_line == m.end_position().row as u32 + 1
            });
            let Some(id) = target.next().map(|n| n.id.clone()) else {
                continue;
            };
            if target.next().is_some() {
                continue;
            }
            let mut r = node(
                "spring",
                &f.path,
                "java",
                s,
                0,
                &Hit::new(a.mark, h, format!("{v} {path}"), hname),
            );
            r.metadata = serde_json::json!({"framework":"spring-mvc","basis":"imported-controller-method-annotation","registrationVerified":false});
            self.pending
                .push((format!("{}.{clname}", u.package), f.path.clone(), r, id));
        }
    }
    pub(crate) fn apply(
        self,
        files: &mut [GraphFile],
        covered: &BTreeSet<&str>,
        types: &BTreeMap<String, usize>,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        if self.counterfeit {
            return out;
        }
        let ix: BTreeMap<_, _> = files
            .iter()
            .enumerate()
            .map(|(i, f)| (f.path.clone(), i))
            .collect();
        for (owner, path, r, id) in self.pending {
            if covered.contains(path.as_str())
                || types.get(&owner) != Some(&1)
                || self.declared.get(&owner) != Some(&1)
            {
                continue;
            }
            let Some(i) = ix.get(&path) else { continue };
            out.entry(path)
                .or_default()
                .push(crate::web_routes::direct(&r, &id));
            files[*i].nodes.push(r)
        }
        out
    }
}
