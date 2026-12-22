//! Static route declarations are not evidence of deployment. Match a
//! framework import and literal declaration in its actual syntax tree;
//! never execute project configuration or infer a target by global name.
use cg_core::{Edge, GraphFile, Node};
use std::collections::BTreeMap;
use tree_sitter::{Node as Ast, Parser};

fn kids(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn text<'s>(n: Ast<'_>, src: &'s str) -> &'s str {
    &src[n.byte_range()]
}
fn field<'s>(n: Ast<'_>, f: &str, src: &'s str) -> Option<&'s str> {
    Some(text(n.child_by_field_name(f)?, src))
}
fn literal<'s>(n: Ast<'_>, src: &'s str) -> Option<&'s str> {
    if n.kind() != "string" {
        return None;
    }
    let s = text(n, src);
    let value = s
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .or_else(|| s.strip_prefix('\'')?.strip_suffix('\''))?;
    (value.len() <= 1024 && !value.contains(['\\', '\n', '\r', '\0', '"', '\''])).then_some(value)
}
fn verb(s: &str) -> bool {
    matches!(
        s,
        "get" | "post" | "put" | "patch" | "delete" | "options" | "head"
    )
}
pub(crate) fn route(
    f: &GraphFile,
    src: &str,
    mark: Ast<'_>,
    framework: &str,
    method: &str,
    path: &str,
) -> Node {
    let (a, b) = (mark.start_position(), mark.end_position());
    let col = |pos: usize| {
        let off = src[..pos].rfind('\n').map_or(0, |x| x + 1);
        src[off..pos].encode_utf16().count() as u32
    };
    let label = format!(
        "{} {}",
        method.to_ascii_uppercase(),
        if path.is_empty() { "/" } else { path }
    );
    Node {
        id: cg_kernel::node_id(
            &f.path,
            "route",
            &format!("{framework}:{}:{label}", a.column),
            a.row as u32 + 1,
        ),
        kind: "route".into(),
        name: label,
        qualified_name: format!("{}::{}:{path}", f.path, method.to_ascii_uppercase()),
        file_path: f.path.clone(),
        language: f.language.clone(),
        start_line: a.row as u32 + 1,
        end_line: b.row as u32 + 1,
        start_column: col(mark.start_byte()),
        end_column: col(mark.end_byte()),
        metadata: serde_json::json!({"framework":framework,"scope":"declaration","registrationVerified":false}),
        ..Default::default()
    }
}
pub(crate) fn direct(route: &Node, id: &str) -> Edge {
    Edge {
        source: route.id.clone(),
        target: id.into(),
        kind: "references".into(),
        line: Some(route.start_line),
        column: Some(route.start_column),
        provenance: "heuristic".into(),
        metadata: serde_json::json!({"basis":"framework-handler","framework":route.metadata["framework"]}),
        ..Default::default()
    }
}
#[derive(Copy, Clone, PartialEq, Eq)]
enum PyRole {
    Module,
    Factory,
    Instance,
    FlaskModule,
    FlaskFactory,
    FlaskRouter,
    CeleryModule,
    CeleryFactory,
    CeleryApp,
    ConstructedApp,
    Imported(usize),
    TaskDecorator,
    TaskBody,
}
fn set<'s>(names: &mut BTreeMap<&'s str, PyRole>, word: &'s str, role: Option<PyRole>) {
    if let Some(role) = role {
        names.insert(word, role);
    } else {
        names.remove(word);
    }
}
fn py_ctor(c: Ast<'_>, src: &str, names: &BTreeMap<&str, PyRole>) -> Option<PyRole> {
    let fun = c.child_by_field_name("function")?;
    match fun.kind() {
        "identifier" => match names.get(text(fun, src)) {
            Some(PyRole::Factory) => Some(PyRole::Instance),
            Some(PyRole::FlaskFactory) => Some(PyRole::FlaskRouter),
            Some(PyRole::CeleryFactory) => Some(PyRole::ConstructedApp),
            _ => None,
        },
        "attribute" => match (
            names.get(field(fun, "object", src)?),
            field(fun, "attribute", src)?,
        ) {
            (Some(PyRole::Module), "APIRouter" | "FastAPI") => Some(PyRole::Instance),
            (Some(PyRole::FlaskModule), "Flask" | "Blueprint") => Some(PyRole::FlaskRouter),
            (Some(PyRole::CeleryModule), "Celery") => Some(PyRole::ConstructedApp),
            _ => None,
        },
        _ => None,
    }
}
fn celery_decorator(deco: Ast<'_>, src: &str, bindings: &BTreeMap<&str, PyRole>) -> bool {
    let Some(mut f) = kids(deco).next() else {
        return false;
    };
    if f.kind() == "call" {
        let Some(c) = f.child_by_field_name("function") else {
            return false;
        };
        f = c;
    }
    match f.kind() {
        "identifier" => bindings.get(text(f, src)) == Some(&PyRole::TaskDecorator),
        "attribute" => matches!(
            (
                field(f, "object", src).and_then(|o| bindings.get(o)),
                field(f, "attribute", src)
            ),
            (Some(PyRole::CeleryModule), Some("shared_task" | "task"))
                | (
                    Some(PyRole::CeleryApp | PyRole::ConstructedApp),
                    Some("task")
                )
        ),
        _ => false,
    }
}
/// Keep the first declared method in the upstream-compatible route label and
/// all explicitly declared methods in metadata. Do not invent implicit HEAD or OPTIONS.
fn decorator_route<'s>(
    receiver: PyRole,
    method: &str,
    args: Ast<'_>,
    src: &'s str,
) -> Option<(&'static str, Vec<String>, &'s str)> {
    let (framework, key) = match receiver {
        PyRole::Instance if verb(method) => ("fastapi", "path"),
        PyRole::FlaskRouter if method == "route" || verb(method) => ("flask", "rule"),
        _ => return None,
    };
    let mut path = None;
    let mut methods = None;
    for (i, arg) in kids(args).enumerate() {
        match arg.kind() {
            "keyword_argument" => match field(arg, "name", src)? {
                k if k == key && path.is_none() => {
                    path = Some(literal(arg.child_by_field_name("value")?, src)?)
                }
                k if k == key => return None,
                "methods" => {
                    if method != "route" || methods.is_some() {
                        return None;
                    }
                    let list = arg.child_by_field_name("value")?;
                    if !matches!(list.kind(), "list" | "tuple") {
                        return None;
                    }
                    let mut values = Vec::new();
                    for v in kids(list) {
                        let v = literal(v, src)?;
                        if v.is_empty()
                            || v.len() > 32
                            || !v.bytes().all(|c| c.is_ascii_alphabetic())
                        {
                            return None;
                        }
                        let v = v.to_ascii_uppercase();
                        if !values.contains(&v) {
                            values.push(v)
                        }
                    }
                    if values.is_empty() {
                        return None;
                    }
                    methods = Some(values);
                }
                _ => (),
            },
            "list_splat" | "dictionary_splat" => return None,
            _ if i == 0 => path = Some(literal(arg, src)?),
            _ => return None,
        }
    }
    let path = path?;
    if !path.is_empty() && !path.starts_with('/') {
        return None;
    }
    let methods = methods.unwrap_or_else(|| {
        vec![if method == "route" {
            "GET".into()
        } else {
            method.to_ascii_uppercase()
        }]
    });
    Some((framework, methods, path))
}
/// Parse syntax selected by a caller, without granting a receiver a published binding.
pub(super) fn fragment_decorator<'s>(
    framework: &str,
    method: &str,
    args: Ast<'_>,
    src: &'s str,
) -> Option<(Vec<String>, &'s str)> {
    let role = match framework {
        "flask" => PyRole::FlaskRouter,
        "fastapi" => PyRole::Instance,
        _ => return None,
    };
    let (_, methods, path) = decorator_route(role, method, args, src)?;
    Some((methods, path))
}
fn imported_decorator(deco: Ast<'_>, src: &str, names: &BTreeMap<&str, PyRole>) -> Option<usize> {
    let mut fun = kids(deco).next()?;
    if fun.kind() == "call" {
        fun = fun.child_by_field_name("function")?
    }
    if fun.kind() != "attribute" || field(fun, "attribute", src)? != "task" {
        return None;
    }
    match names.get(field(fun, "object", src)?)? {
        PyRole::Imported(id) => Some(*id),
        _ => None,
    }
}
fn py(
    f: &mut GraphFile,
    src: &str,
    root: Ast<'_>,
    apps: &mut crate::celery_apps::Apps,
) -> Vec<Edge> {
    let mut imports = Vec::new();
    let mut names = BTreeMap::new();
    let mut tasks = BTreeMap::new();
    let mut out = vec![];
    for stmt in kids(root) {
        match stmt.kind() {
            "import_from_statement" | "import_statement" => {
                let m = stmt.child_by_field_name("module_name");
                for item in kids(stmt).filter(|n| Some(*n) != m) {
                    if item.kind() == "wildcard_import" {
                        names.clear();
                        continue;
                    }
                    let (origin, local) = if item.kind() == "aliased_import" {
                        (
                            field(item, "name", src).unwrap_or(""),
                            field(item, "alias", src).unwrap_or(""),
                        )
                    } else {
                        (
                            text(item, src),
                            text(item, src).split('.').next().unwrap_or(""),
                        )
                    };
                    let role = if m.is_some_and(|n| text(n, src) == "fastapi")
                        && matches!(origin, "FastAPI" | "APIRouter")
                    {
                        Some(PyRole::Factory)
                    } else if m.is_none() && origin == "fastapi" {
                        Some(PyRole::Module)
                    } else if m.is_some_and(|n| text(n, src) == "flask")
                        && matches!(origin, "Blueprint" | "Flask")
                    {
                        Some(PyRole::FlaskFactory)
                    } else if m.is_none() && origin == "flask" {
                        Some(PyRole::FlaskModule)
                    } else if m.is_none() && origin == "celery" {
                        Some(PyRole::CeleryModule)
                    } else if m.is_some_and(|n| text(n, src) == "celery") {
                        match origin {
                            "shared_task" | "task" => Some(PyRole::TaskDecorator),
                            "Celery" => Some(PyRole::CeleryFactory),
                            "current_app" => Some(PyRole::CeleryApp),
                            _ => None,
                        }
                    } else if let Some(module) = m.map(|n| text(n, src)).filter(|m| {
                        !m.is_empty()
                            && m.trim_start_matches('.')
                                .split('.')
                                .all(crate::resolution::ident)
                    }) {
                        if crate::resolution::ident(origin) {
                            imports.push((module, origin));
                            Some(PyRole::Imported(imports.len() - 1))
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    set(&mut names, local, role);
                }
            }
            "expression_statement" => {
                let Some(e) = kids(stmt).next() else { continue };
                if matches!(e.kind(), "assignment" | "augmented_assignment") {
                    let Some(left) = e.child_by_field_name("left") else {
                        continue;
                    };
                    if left.kind() != "identifier" {
                        if matches!(
                            left.kind(),
                            "pattern_list" | "list_pattern" | "tuple_pattern"
                        ) {
                            names.clear()
                        }
                        continue;
                    }
                    let role = e
                        .child_by_field_name("right")
                        .filter(|r| r.kind() == "call")
                        .and_then(|r| py_ctor(r, src, &names));
                    set(&mut names, text(left, src), role);
                }
            }
            "decorated_definition" => {
                let Some(def) = stmt.child_by_field_name("definition") else {
                    continue;
                };
                let Some(name) = field(def, "name", src) else {
                    continue;
                };
                let mut role = None;
                if def.kind() == "function_definition" {
                    let end = def.end_position().row as u32 + 1;
                    let ids = f
                        .nodes
                        .iter()
                        .filter(|n| n.kind == "function" && n.name == name && n.end_line == end)
                        .map(|n| n.id.clone())
                        .collect::<Vec<_>>();
                    if let [id] = ids.as_slice() {
                        if kids(stmt)
                            .find(|n| n.kind() == "decorator")
                            .is_some_and(|d| celery_decorator(d, src, &names))
                        {
                            role = Some(PyRole::TaskBody);
                            tasks.insert(name, (id.clone(), None));
                        } else if let Some(i) = kids(stmt)
                            .find(|n| n.kind() == "decorator")
                            .and_then(|d| imported_decorator(d, src, &names))
                        {
                            role = Some(PyRole::TaskBody);
                            tasks.insert(name, (id.clone(), Some(i)));
                        }
                        for deco in kids(stmt).filter(|n| n.kind() == "decorator") {
                            let Some(call) = kids(deco).find(|n| n.kind() == "call") else {
                                continue;
                            };
                            let Some(fun) = call
                                .child_by_field_name("function")
                                .filter(|n| n.kind() == "attribute")
                            else {
                                continue;
                            };
                            let Some(receiver) =
                                field(fun, "object", src).and_then(|r| names.get(r).copied())
                            else {
                                continue;
                            };
                            let Some(method) = field(fun, "attribute", src) else {
                                continue;
                            };
                            let Some(args) = call.child_by_field_name("arguments") else {
                                continue;
                            };
                            let Some((framework, methods, path)) =
                                decorator_route(receiver, method, args, src)
                            else {
                                continue;
                            };
                            let mut route = route(f, src, deco, framework, &methods[0], path);
                            route.metadata["methods"] = serde_json::json!(methods);
                            out.push(direct(&route, id));
                            f.nodes.push(route);
                        }
                    }
                }
                set(&mut names, name, role);
            }
            "function_definition" | "class_definition" => {
                if let Some(n) = field(stmt, "name", src) {
                    names.remove(n);
                }
            }
            // Compound module-level code can replace import/router bindings. Do not
            // walk its branches or accidentally treat nested routes as unconditional.
            "if_statement" | "for_statement" | "while_statement" | "try_statement"
            | "with_statement" | "match_statement" | "delete_statement" => names.clear(),
            _ => (),
        }
    }
    for (&name, role) in &names {
        if *role == PyRole::ConstructedApp {
            apps.constructed
                .entry(f.path.clone())
                .or_default()
                .insert(name.to_string());
        }
    }
    for (name, (id, origin)) in tasks {
        if names.get(name) == Some(&PyRole::TaskBody) {
            if let Some(i) = origin {
                let (module, binding) = imports[i];
                apps.candidates.entry(f.path.clone()).or_default().push((
                    id,
                    module.into(),
                    binding.into(),
                ));
                continue;
            }
            if let Some(n) = f.nodes.iter_mut().find(|n| n.id == id) {
                n.metadata["celeryTask"] = true.into();
            }
        }
    }
    out
}
/// The native Python visitor records only the last attribute for
/// module.task.delay(). Recover the exact dotted spelling from that call's CST
/// (never from another occurrence on the line), then use ordinary import scope.
fn qualify_python_dispatch(f: &mut GraphFile, src: &str, root: Ast<'_>) {
    let sites = crate::lexical::reference_positions(
        src,
        f.references.iter().enumerate().filter(|(_, r)| {
            r.reference_kind == "calls"
                && matches!(r.reference_name.as_str(), "delay" | "apply_async")
        }),
    );
    for (i, off) in sites {
        let mut cursor = root.descendant_for_byte_range(off, off + 1);
        while let Some(n) = cursor {
            if n.start_byte() != off {
                break;
            }
            if n.kind() == "call" {
                let Some(mut item) = n.child_by_field_name("function") else {
                    break;
                };
                let mut tail = vec![];
                while item.kind() == "attribute" && tail.len() < 4 {
                    let Some(a) = item
                        .child_by_field_name("attribute")
                        .filter(|n| n.kind() == "identifier")
                    else {
                        break;
                    };
                    tail.push(text(a, src));
                    let Some(obj) = item.child_by_field_name("object") else {
                        break;
                    };
                    item = obj;
                }
                if item.kind() == "identifier"
                    && tail.first() == Some(&f.references[i].reference_name.as_str())
                {
                    tail.push(text(item, src));
                    tail.reverse();
                    f.references[i].reference_name = tail.join(".");
                }
                break;
            }
            cursor = n.parent();
        }
    }
}
pub fn extract(f: &mut GraphFile, s: &str, apps: &mut crate::celery_apps::Apps) -> Vec<Edge> {
    if f.language != "python" {
        return vec![];
    }
    let decorated =
        s.contains('@') && (s.contains("fastapi") || s.contains("celery") || s.contains("flask"));
    let dispatch = s.contains("delay") || s.contains("apply_async");
    let celery_app = s.contains("celery") || (s.contains('@') && s.contains(".task"));
    if !decorated && !dispatch && !celery_app {
        return vec![];
    }
    let mut p = Parser::new();
    let Some(tree) = cg_kernel::grammar_for(&f.language)
        .and_then(|g| p.set_language(&g).ok())
        .and_then(|_| p.parse(s, None))
        .filter(|t| !t.root_node().has_error())
    else {
        return vec![];
    };
    if dispatch {
        qualify_python_dispatch(f, s, tree.root_node())
    }
    if decorated || celery_app {
        py(f, s, tree.root_node(), apps)
    } else {
        vec![]
    }
}
