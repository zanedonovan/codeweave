//! A URLconf describes source dependencies, not runtime deployment. No project
//! imports are executed. Select a literal module-level URL list and a proven
//! Django path factory; join handler names only through explicit Python bindings.
use cg_core::{Edge, GraphFile, Node};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node as Ast, Parser};
#[derive(Clone)]
enum Binding {
    Path,
    LegacyUrl,
    LegacyInclude,
    Urls,
    Include,
    Local(String, String),
    Name(String, String),
    Module(String),
}
struct Site {
    route: Node,
    handler: Option<(Binding, &'static str)>,
}
#[derive(Default)]
pub(crate) struct Bridge {
    exports: BTreeMap<String, BTreeMap<String, (String, String)>>,
    sites: BTreeMap<String, Vec<Site>>,
}
fn children(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn text<'s>(n: Ast<'_>, src: &'s str) -> &'s str {
    &src[n.byte_range()]
}
fn field<'s>(n: Ast<'_>, name: &str, src: &'s str) -> Option<&'s str> {
    Some(text(n.child_by_field_name(name)?, src))
}
fn mentions_urlpatterns(n: Ast<'_>, src: &str) -> bool {
    if !text(n, src).contains("urlpatterns") {
        return false;
    }
    let mut walk = n.walk();
    loop {
        let at = walk.node();
        if at.kind() == "identifier" && text(at, src) == "urlpatterns" {
            return true;
        }
        if walk.goto_first_child() {
            continue;
        }
        while !walk.goto_next_sibling() {
            if !walk.goto_parent() {
                return false;
            }
        }
    }
}
fn spelled(n: Ast<'_>, src: &str, names: &BTreeMap<String, Binding>) -> Option<Binding> {
    match n.kind() {
        "identifier" => names.get(text(n, src)).cloned(),
        "attribute" => {
            let obj = field(n, "object", src)?;
            let member = field(n, "attribute", src)?;
            match names.get(obj)? {
                Binding::Urls => match member {
                    "path" | "re_path" => Some(Binding::Path),
                    "include" => Some(Binding::Include),
                    _ => None,
                },
                Binding::Module(m) => Some(Binding::Name(m.clone(), member.into())),
                _ => None,
            }
        }
        _ => None,
    }
}
pub(super) fn py_string<'s>(n: Ast<'_>, src: &'s str) -> Option<&'s str> {
    if n.kind() != "string" {
        return None;
    }
    let s = text(n, src);
    let rest = s.strip_prefix(['r', 'R']).unwrap_or(s);
    let q = rest.chars().next()?;
    if !matches!(q, '\'' | '"') {
        return None;
    }
    let val = rest.strip_prefix(q)?.strip_suffix(q)?;
    (val.len() <= 1024
        && !val.contains([q, '\0', '\n', '\r'])
        && (s != rest || !val.contains('\\')))
    .then_some(val)
}
fn path_site(
    f: &GraphFile,
    src: &str,
    node: Ast<'_>,
    names: &BTreeMap<String, Binding>,
) -> Option<Site> {
    if node.kind() != "call" {
        return None;
    }
    let factory = spelled(node.child_by_field_name("function")?, src, names)?;
    if !matches!(factory, Binding::Path | Binding::LegacyUrl) {
        return None;
    }
    let args = children(node.child_by_field_name("arguments")?).collect::<Vec<_>>();
    if args.len() < 2 || args[2..].iter().any(|n| n.kind() != "keyword_argument") {
        return None;
    }
    let path = py_string(args[0], src)?;
    let arg = args[1];
    let target = if arg.kind() == "call" {
        let fun = arg.child_by_field_name("function")?;
        if fun.kind() == "attribute" && field(fun, "attribute", src) == Some("as_view") {
            spelled(fun.child_by_field_name("object")?, src, names).map(|b| (b, "class"))
        } else if matches!(
            (&factory, spelled(fun, src, names)),
            (Binding::Path, Some(Binding::Include))
                | (Binding::LegacyUrl, Some(Binding::LegacyInclude))
        ) {
            let arguments = children(arg.child_by_field_name("arguments")?).collect::<Vec<_>>();
            if let [single] = arguments.as_slice() {
                py_string(*single, src)
                    .filter(|s| s.split('.').all(crate::resolution::ident))
                    .map(|s| (Binding::Module(s.into()), "file"))
            } else {
                None
            }
        } else {
            None
        }
    } else {
        spelled(arg, src, names).map(|b| (b, "function"))
    };
    // Legacy url() is admitted only as a literal include, not a view binding.
    if matches!(factory, Binding::LegacyUrl)
        && !matches!(target, Some((Binding::Module(_), "file")))
    {
        return None;
    }
    let mut route = crate::web_routes::route(f, src, node, "django", "", path);
    route.name = path.into();
    route.qualified_name = format!("{}::route:{path}", f.path);
    Some(Site {
        route,
        handler: target,
    })
}
impl Bridge {
    pub(crate) fn scan(&mut self, f: &GraphFile, src: &str) {
        if f.language != "python"
            || !(src.contains("class ") || src.contains("def ") || src.contains("urlpatterns"))
        {
            return;
        }
        let mut p = Parser::new();
        let Some(tree) = cg_kernel::grammar_for("python")
            .and_then(|g| p.set_language(&g).ok())
            .and_then(|_| p.parse(src, None))
            .filter(|t| !t.root_node().has_error())
        else {
            return;
        };
        let mut defs = BTreeMap::new();
        for n in f
            .nodes
            .iter()
            .filter(|n| matches!(n.kind.as_str(), "class" | "function"))
        {
            defs.entry((n.kind.as_str(), n.name.as_str(), n.end_line))
                .and_modify(|slot| *slot = None)
                .or_insert(Some(n.id.as_str()));
        }
        let mut names = BTreeMap::<String, Binding>::new();
        let mut routes = vec![];
        let mut supported = true;
        for stmt in children(tree.root_node()) {
            match stmt.kind() {
                "import_statement" | "import_from_statement" => {
                    let m = stmt.child_by_field_name("module_name");
                    let module = m.map(|n| text(n, src));
                    for item in children(stmt).filter(|n| Some(*n) != m) {
                        if item.kind() == "wildcard_import" {
                            names.clear();
                            continue;
                        }
                        let name = field(item, "name", src).unwrap_or_else(|| text(item, src));
                        let local = field(item, "alias", src).unwrap_or(name);
                        if !crate::resolution::ident(local) {
                            continue;
                        }
                        let b = match (module, name) {
                            (Some("django.urls"), "path" | "re_path") => Binding::Path,
                            (Some("django.conf.urls"), "url") => Binding::LegacyUrl,
                            (Some("django.conf.urls"), "include") => Binding::LegacyInclude,
                            (Some("django.urls"), "include") => Binding::Include,
                            (None, "django.urls") => Binding::Urls,
                            (Some(m), n) => Binding::Name(m.into(), n.into()),
                            (None, n) => Binding::Module(n.into()),
                        };
                        names.insert(local.into(), b);
                    }
                }
                "function_definition" | "class_definition" | "decorated_definition" => {
                    let n = stmt.child_by_field_name("definition").unwrap_or(stmt);
                    if let Some(name) = field(n, "name", src) {
                        let k = if n.kind() == "class_definition" {
                            "class"
                        } else {
                            "function"
                        };
                        let end = n.end_position().row as u32 + 1;
                        names.remove(name);
                        if let Some(Some(id)) = defs.get(&(k, name, end)) {
                            names.insert(name.into(), Binding::Local((*id).into(), k.into()));
                        }
                    }
                }
                "expression_statement" => {
                    let Some(e) = children(stmt).next() else {
                        continue;
                    };
                    if matches!(e.kind(), "assignment" | "augmented_assignment") {
                        let Some(l) = e.child_by_field_name("left") else {
                            continue;
                        };
                        if l.kind() != "identifier" {
                            names.clear();
                            if mentions_urlpatterns(l, src) {
                                supported = false;
                            }
                            continue;
                        }
                        let name = text(l, src);
                        names.remove(name);
                        if name != "urlpatterns" {
                            // Once the list escapes via a visible alias, later writes to its
                            // contents cannot safely be attributed to this literal snapshot.
                            if e.child_by_field_name("right")
                                .is_some_and(|rhs| mentions_urlpatterns(rhs, src))
                            {
                                supported = false;
                            }
                            if e.child_by_field_name("right")
                                .is_some_and(|rhs| rhs.kind() == "assignment")
                            {
                                names.clear();
                                supported = false;
                            }
                            continue;
                        }
                        if e.kind() == "assignment" {
                            routes.clear();
                            supported = true;
                        } else if field(e, "operator", src) != Some("+=") {
                            supported = false;
                            continue;
                        }
                        let Some(list) = e
                            .child_by_field_name("right")
                            .filter(|r| matches!(r.kind(), "list" | "tuple"))
                        else {
                            supported = false;
                            continue;
                        };
                        for n in children(list) {
                            if let Some(site) = path_site(f, src, n, &names) {
                                routes.push(site);
                            }
                        }
                    } else if mentions_urlpatterns(e, src) {
                        supported = false;
                    }
                }
                "if_statement" | "while_statement" | "for_statement" | "with_statement"
                | "try_statement" | "match_statement" | "delete_statement" => {
                    names.clear();
                    if mentions_urlpatterns(stmt, src) {
                        supported = false;
                    }
                }
                _ => (),
            }
        }
        self.exports.insert(
            f.path.clone(),
            names
                .into_iter()
                .filter_map(|(name, b)| match b {
                    Binding::Local(id, k) => Some((name, (id, k))),
                    _ => None,
                })
                .collect(),
        );
        if supported && !routes.is_empty() {
            self.sites.insert(f.path.clone(), routes);
        }
    }
    pub(crate) fn apply(
        self,
        files: &mut [GraphFile],
        covered: &BTreeSet<&str>,
    ) -> BTreeMap<String, Vec<Edge>> {
        if self.sites.is_empty() {
            return BTreeMap::new();
        }
        let file_ids = files
            .iter()
            .filter(|f| f.language == "python")
            .filter_map(|f| {
                Some((
                    f.path.clone(),
                    f.nodes.iter().find(|n| n.kind == "file")?.id.clone(),
                ))
            })
            .collect::<BTreeMap<_, _>>();
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        let mut sites = self.sites;
        for f in files {
            let Some(entries) = sites
                .remove(&f.path)
                .filter(|_| !covered.contains(f.path.as_str()))
            else {
                continue;
            };
            for site in entries {
                let target = site.handler.and_then(|(bind, kind)| {
                    let (m, name) = match bind {
                        Binding::Local(id, k) if k == kind => return Some((id, "references")),
                        Binding::Name(m, n) => (m, Some(n)),
                        Binding::Module(m) if kind == "file" => (m, None),
                        _ => return None,
                    };
                    let paths = crate::resolution::module_paths(f, &m)
                        .into_iter()
                        .filter(|p| p.ends_with(".py") && file_ids.contains_key(p))
                        .collect::<BTreeSet<_>>();
                    if paths.len() != 1 {
                        return None;
                    }
                    let p = paths.first()?;
                    if covered.contains(p.as_str()) {
                        return None;
                    }
                    if let Some(n) = name {
                        let (id, k) = self.exports.get(p)?.get(&n)?;
                        (k == kind).then(|| (id.clone(), "references"))
                    } else {
                        Some((file_ids.get(p)?.clone(), "imports"))
                    }
                });
                if let Some((id, kind)) = target {
                    let mut edge = crate::web_routes::direct(&site.route, &id);
                    edge.kind = kind.into();
                    out.entry(f.path.clone()).or_default().push(edge);
                }
                f.nodes.push(site.route);
            }
        }
        out
    }
}
