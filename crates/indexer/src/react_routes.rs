//! Proven React Router JSX declarations. Creating a JSX element references its
//! component; it is not a direct function call or proof of a registered router.
use crate::{
    es_modules::{Module, Modules},
    project_paths::Paths,
};
use cg_core::{Edge, GraphFile, Node, Reference};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node as Ast, Parser};

#[derive(Default)]
pub(super) struct Bridge {
    routes: BTreeMap<String, Vec<Site>>,
}
struct Site {
    route: Node,
    component: Reference,
    basis: &'static str,
    owner: Option<String>,
}
fn children(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn text<'a>(n: Ast<'_>, src: &'a str) -> &'a str {
    &src[n.byte_range()]
}
fn point(n: Ast<'_>, src: &str) -> (u32, u32) {
    let p = n.start_position();
    (
        p.row as u32 + 1,
        src[n.start_byte() - p.column..n.start_byte()]
            .encode_utf16()
            .count() as u32,
    )
}
pub(super) fn reference(n: Ast<'_>, src: &str) -> Reference {
    let (line, column) = point(n, src);
    Reference {
        reference_name: text(n, src).into(),
        reference_kind: "references".into(),
        line,
        column,
        ..Default::default()
    }
}
fn tag(n: Ast<'_>) -> Option<Ast<'_>> {
    let name = n.child_by_field_name("name")?;
    matches!(name.kind(), "identifier" | "member_expression").then_some(name)
}
fn attrs<'a>(n: Ast<'a>, src: &str) -> Option<(String, Ast<'a>)> {
    let mut path = None;
    let mut component = None;
    for a in children(n).skip(1) {
        if a.kind() != "jsx_attribute" {
            return None;
        } // spread props can replace any earlier value
        let mut parts = children(a);
        let key = text(parts.next()?, src);
        match key {
            "path" => {
                let v = parts.next()?;
                if v.kind() != "string" || path.is_some() {
                    return None;
                }
                let s = text(v, src);
                let body = s
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .or_else(|| s.strip_prefix('\'')?.strip_suffix('\''))?;
                if body.is_empty()
                    || body.len() > 1024
                    || body.contains(['&', '\0', '\n', '\r', '\\'])
                {
                    return None;
                }
                path = Some(body.to_owned());
            }
            "element" | "component" | "Component" => {
                let v = parts.next()?;
                if v.kind() != "jsx_expression" || component.is_some() {
                    return None;
                }
                let mut value = children(v);
                let inner = value.next()?;
                if value.next().is_some() {
                    return None;
                }
                let target = match (key, inner.kind()) {
                    ("element", "jsx_self_closing_element") => tag(inner)?,
                    ("element", "jsx_element") => tag(inner.child_by_field_name("open_tag")?)?,
                    ("component" | "Component", "identifier" | "member_expression") => inner,
                    _ => return None,
                };
                if !text(target, src)
                    .as_bytes()
                    .first()
                    .is_some_and(|c| c.is_ascii_uppercase())
                {
                    return None;
                }
                component = Some(target);
            }
            _ => (),
        }
    }
    Some((path?, component?))
}
pub(super) struct Declaration<'a> {
    pub mark: Ast<'a>,
    pub router: Ast<'a>,
    pub component: Ast<'a>,
    pub path: String,
    pub basis: &'static str,
}
fn object_route<'a>(item: Ast<'a>, src: &str) -> Option<(String, Ast<'a>)> {
    let mut path = None;
    let mut component = None;
    for pair in children(item) {
        if pair.kind() != "pair" {
            return None;
        }
        let k = pair
            .child_by_field_name("key")
            .filter(|n| n.kind() == "property_identifier")?;
        let v = pair.child_by_field_name("value")?;
        match (text(k, src), v.kind()) {
            ("path", "string") if path.is_none() => {
                let raw = text(v, src);
                let name = raw.get(1..raw.len().checked_sub(1)?)?;
                if name.is_empty()
                    || name.len() > 1024
                    || name.contains('\\')
                    || name.chars().any(char::is_control)
                {
                    return None;
                }
                path = Some(name.into())
            }
            ("element", "jsx_self_closing_element") if component.is_none() => {
                component = Some(tag(v)?)
            }
            ("element", "jsx_element") if component.is_none() => {
                component = Some(tag(v.child_by_field_name("open_tag")?)?)
            }
            ("Component", "identifier" | "member_expression") if component.is_none() => {
                component = Some(v)
            }
            _ => return None,
        }
    }
    let component = component?;
    if !text(component, src)
        .as_bytes()
        .first()?
        .is_ascii_uppercase()
    {
        return None;
    }
    Some((path?, component))
}
/// Return literal declarations from *one* AST node. The caller chooses between
/// a lexical candidate convention and a proven ES module value binding.
pub(super) fn declarations<'a>(
    n: Ast<'a>,
    src: &str,
    accept: impl Fn(Ast<'a>, &str) -> bool,
) -> Vec<Declaration<'a>> {
    match n.kind() {
        "jsx_opening_element" | "jsx_self_closing_element" => {
            let Some(router) = tag(n).filter(|r| accept(*r, "Route")) else {
                return vec![];
            };
            attrs(n, src)
                .map(|(path, component)| Declaration {
                    mark: n,
                    router,
                    component,
                    path,
                    basis: "react-router-jsx",
                })
                .into_iter()
                .collect()
        }
        "call_expression" => {
            let Some(router) = n.child_by_field_name("function").filter(|x| {
                matches!(x.kind(), "identifier" | "member_expression")
                    && accept(*x, "createBrowserRouter")
            }) else {
                return vec![];
            };
            let Some(args) = n.child_by_field_name("arguments") else {
                return vec![];
            };
            let mut a = children(args);
            let Some(array) = a.next().filter(|v| v.kind() == "array") else {
                return vec![];
            };
            if a.next().is_some()
                || array.named_child_count() > 1024
                || children(array).any(|n| n.kind() != "object")
            {
                return vec![];
            }
            children(array)
                .filter_map(|mark| {
                    let (path, component) = object_route(mark, src)?;
                    Some(Declaration {
                        mark,
                        router,
                        component,
                        path,
                        basis: "react-router-data-object",
                    })
                })
                .collect()
        }
        _ => vec![],
    }
}
fn owner(n: Ast<'_>, src: &str, f: &GraphFile) -> Option<String> {
    let mut p = n.parent();
    while let Some(a) = p {
        if matches!(
            a.kind(),
            "function_declaration" | "arrow_function" | "function_expression" | "method_definition"
        ) {
            let (start, end) = (
                a.start_position().row as u32 + 1,
                a.end_position().row as u32 + 1,
            );
            // Do not attribute an anonymous nested callback to the outer function.
            let name = a.child_by_field_name("name").or_else(|| {
                let parent = a.parent()?;
                (parent.kind() == "variable_declarator"
                    && parent.child_by_field_name("value") == Some(a))
                .then(|| parent.child_by_field_name("name"))
                .flatten()
            })?;
            let mut candidates = f.nodes.iter().filter(|v| {
                matches!(v.kind.as_str(), "function" | "method" | "component")
                    && v.name == text(name, src)
                    && v.start_line == start
                    && v.end_line == end
            });
            let id = candidates.next()?.id.clone();
            return candidates.next().is_none().then_some(id);
        }
        p = a.parent()
    }
    None
}
impl Bridge {
    pub fn scan(&mut self, f: &GraphFile, src: &str, module: &Module) {
        if !matches!(
            f.language.as_str(),
            "tsx" | "jsx" | "typescript" | "javascript"
        ) || !src.contains("react-router")
        {
            return;
        }
        let mut parser = Parser::new();
        let Some(tree) = cg_kernel::grammar_for(&f.language)
            .and_then(|g| parser.set_language(&g).ok())
            .and_then(|_| parser.parse(src, None))
        else {
            return;
        };
        if tree.root_node().has_error() {
            return;
        }
        let mut pending = Vec::new();
        let mut refs = Vec::new();
        let mut shadow_decls = BTreeMap::<(usize, &str), ()>::new();
        let mut cursor = tree.walk();
        loop {
            let n = cursor.node();
            if matches!(
                n.kind(),
                "function_declaration" | "generator_function_declaration" | "class_declaration"
            ) {
                if let Some(name) = n.child_by_field_name("name") {
                    // A nested declaration binds in the enclosing block, not
                    // inside the function that bears its name.
                    let mut a = n.parent();
                    while let Some(scope) = a {
                        if scope.kind() == "statement_block" {
                            shadow_decls.insert((scope.id(), text(name, src)), ());
                            break;
                        }
                        if scope.kind() == "program" {
                            break;
                        }
                        a = scope.parent();
                    }
                }
            }
            for d in declarations(n, src, |t, expected| {
                module.binding(text(t, src), true).is_some_and(|b| {
                    matches!(b.module.as_str(), "react-router" | "react-router-dom")
                        && b.name == expected
                })
            }) {
                let (line, col) = point(d.mark, src);
                let path = d.path;
                let end = d.mark.end_position();
                let ec = src[d.mark.end_byte() - end.column..d.mark.end_byte()]
                    .encode_utf16()
                    .count() as u32;
                let route = Node {
                    id: cg_kernel::node_id(
                        &f.path,
                        "route",
                        &format!("react-router:{col}:{path}"),
                        line,
                    ),
                    kind: "route".into(),
                    name: path.clone(),
                    qualified_name: format!("{}::route:{path}", f.path),
                    file_path: f.path.clone(),
                    language: f.language.clone(),
                    start_line: line,
                    end_line: end.row as u32 + 1,
                    start_column: col,
                    end_column: ec,
                    metadata: serde_json::json!({"framework":"react-router","registrationVerified":false}),
                    ..Default::default()
                };
                refs.push(reference(d.router, src));
                refs.push(reference(d.component, src));
                pending.push((route, owner(n, src, f), d.basis))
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
        if pending.is_empty() {
            return;
        }
        let mut blocked = crate::lexical::blocked(&f.language, src, &refs);
        for (i, off) in crate::lexical::reference_positions(src, refs.iter().enumerate()) {
            let head = refs[i].reference_name.split('.').next().unwrap_or("");
            let mut a = tree.root_node().descendant_for_byte_range(off, off + 1);
            while let Some(scope) = a {
                if shadow_decls.contains_key(&(scope.id(), head)) {
                    blocked.insert(i);
                    break;
                }
                a = scope.parent();
            }
        }
        for (i, (route, owner, basis)) in pending.into_iter().enumerate() {
            if blocked.contains(&(2 * i)) {
                continue;
            }
            let mut component = refs[2 * i + 1].clone();
            if blocked.contains(&(2 * i + 1)) {
                component.reference_name.clear()
            }
            self.routes.entry(f.path.clone()).or_default().push(Site {
                route,
                component,
                basis,
                owner,
            });
        }
    }
    pub fn apply(
        self,
        files: &mut [GraphFile],
        covered: &BTreeSet<&str>,
        modules: &Modules,
        paths: &Paths,
        mut renders: BTreeMap<String, Vec<Edge>>,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut decl = BTreeMap::<(String, String), Vec<String>>::new();
        for f in files.iter().filter(|f| !covered.contains(f.path.as_str())) {
            for n in &f.nodes {
                if matches!(n.kind.as_str(), "component" | "function" | "class")
                    && n.qualified_name == n.name
                {
                    decl.entry((f.path.clone(), n.name.clone()))
                        .or_default()
                        .push(n.id.clone());
                }
            }
        }

        for f in files
            .iter_mut()
            .filter(|f| !covered.contains(f.path.as_str()))
        {
            let Some(sites) = self.routes.get(&f.path) else {
                continue;
            };
            let published = renders.entry(f.path.clone()).or_default();
            // The route and its lexical owner are distinct. If a render site already
            // supplies the precise source→component reference, keep its tag/basis.
            let exact = published
                .iter()
                .map(|e| (e.source.clone(), e.target.clone(), e.line, e.column))
                .collect::<BTreeSet<_>>();
            for site in sites {
                let r = &site.component;
                let key = if modules
                    .0
                    .get(&f.path)
                    .is_some_and(|m| m.binding(&r.reference_name, true).is_some())
                {
                    modules.target(paths, &f.path, r, true)
                } else {
                    Some((f.path.clone(), r.reference_name.clone()))
                };
                if let Some([target]) = key.and_then(|k| decl.get(&k)).map(|d| d.as_slice()) {
                    for id in std::iter::once(&site.route.id).chain(site.owner.iter()) {
                        if exact.contains(&(
                            id.clone(),
                            target.clone(),
                            Some(r.line),
                            Some(r.column),
                        )) {
                            continue;
                        }
                        published.push(Edge{source:id.clone(),target:target.clone(),kind:"references".into(),line:Some(r.line),column:Some(r.column),provenance:"heuristic".into(),metadata:serde_json::json!({"basis":site.basis,"role":"element-reference"})});
                    }
                }
                f.nodes.push(site.route.clone());
            }
        }
        renders
    }
}
