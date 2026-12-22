// MIT, adapted from cloudspannerecosystem/spannercg (Copyright 2026 Google LLC).
//! Erlang/OTP: declarations, macro bodies, multi-clause functions and static dispatch.
use crate::{buffers::EmitOut, docstring, syntax::*, textutil};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

fn field<'t>(n: Node<'t>, key: &str) -> Option<Node<'t>> {
    n.child_by_field_name(key)
}
fn atom<'a>(ctx: &Context<'a>, n: Node) -> &'a str {
    let s = ctx.text(n);
    s.strip_prefix('\'')
        .and_then(|v| v.strip_suffix('\''))
        .unwrap_or(s)
}
fn collapsed(s: &str, cap: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    textutil::slice_utf16(&s, cap).0
}
const BUILTIN_MACROS: &[&str] = &[
    "MODULE",
    "MODULE_STRING",
    "FILE",
    "LINE",
    "MACHINE",
    "FUNCTION_NAME",
    "FUNCTION_ARITY",
    "OTP_RELEASE",
    "FEATURE_AVAILABLE",
    "FEATURE_ENABLED",
];
const MFA: &[&str] = &[
    "spawn",
    "spawn_link",
    "spawn_monitor",
    "spawn_opt",
    "apply",
    "erlang:spawn",
    "erlang:spawn_link",
    "erlang:spawn_monitor",
    "erlang:spawn_opt",
    "erlang:apply",
    "proc_lib:spawn",
    "proc_lib:spawn_link",
    "proc_lib:spawn_opt",
    "proc_lib:start",
    "proc_lib:start_link",
    "timer:apply_after",
    "timer:apply_interval",
    "rpc:call",
    "rpc:cast",
    "rpc:async_call",
    "erpc:call",
    "erpc:cast",
];

struct State<'a> {
    exported: HashSet<&'a str>,
    all: bool,
    self_name: &'a str,
    servers: HashMap<&'a str, &'a str>,
    last_fn: Option<(&'a str, u32)>,
}
impl<'a> State<'a> {
    fn collect(forms: &[Node], ctx: &Context<'a>) -> Self {
        let base = ctx.path.rsplit('/').next().unwrap_or(ctx.path);
        let own = base.strip_suffix(".erl").unwrap_or(base);
        let mut me = Self {
            exported: HashSet::new(),
            all: false,
            self_name: own,
            servers: HashMap::new(),
            last_fn: None,
        };
        for n in forms.iter().copied() {
            match n.kind() {
                "compile_options_attribute" if ctx.text(n).contains("export_all") => me.all = true,
                "export_attribute" => {
                    for fa in children(n).into_iter().filter(|x| x.kind() == "fa") {
                        if let Some(f) = field(fa, "fun") {
                            me.exported.insert(atom(ctx, f));
                        }
                    }
                }
                "pp_define" => {
                    if let (Some(k), Some(v)) = (
                        field(n, "lhs").and_then(|l| field(l, "name")),
                        field(n, "replacement"),
                    ) {
                        if v.kind() == "atom" {
                            me.servers.insert(ctx.text(k), atom(ctx, v));
                        } else if v.kind() == "macro_call_expr"
                            && field(v, "name").is_some_and(|x| ctx.text(x) == "MODULE")
                        {
                            me.servers.insert(ctx.text(k), own);
                        }
                    }
                }
                _ => (),
            }
        }
        me
    }
    fn target(&self, n: Node, ctx: &Context<'a>) -> Option<&'a str> {
        match n.kind() {
            "atom" => Some(atom(ctx, n)),
            "macro_call_expr" => {
                let key = ctx.text(field(n, "name")?);
                if key == "MODULE" {
                    Some(self.self_name)
                } else {
                    self.servers.get(key).copied()
                }
            }
            _ => None,
        }
    }
    fn call(&self, n: Node, row: u32, ctx: &mut Context<'a>) {
        let Some(mut called) = field(n, "expr") else {
            return;
        };
        let m = if let Some(p) = n.parent().filter(|p| p.kind() == "remote") {
            field(p, "module")
        } else if called.kind() == "remote" {
            let module = field(called, "module");
            let Some(f) = field(called, "fun") else {
                return;
            };
            called = f;
            module
        } else {
            None
        };
        if called.kind() != "atom" {
            return;
        }
        let function = atom(ctx, called);
        let module = m.and_then(|m| field(m, "module"));
        let head = match module {
            Some(m) if m.kind() == "atom" => Some(atom(ctx, m)),
            Some(m)
                if m.kind() == "macro_call_expr"
                    && field(m, "name").is_some_and(|key| ctx.text(key) == "MODULE") =>
            {
                None
            }
            Some(_) => return,
            None => None,
        };
        let name = head.map_or_else(|| function.to_owned(), |m| format!("{m}::{function}"));
        ctx.reference(row, "calls", &name, n);
        let args = field(n, "args").map(children).unwrap_or_default();
        if head == Some("gen_server") && matches!(function, "call" | "cast" | "send_request") {
            if let Some(target) = args
                .first()
                .and_then(|a| self.target(*a, ctx))
                .filter(|n| !n.is_empty())
            {
                ctx.reference(
                    row,
                    "calls",
                    &format!(
                        "{target}::{}",
                        if function == "cast" {
                            "handle_cast"
                        } else {
                            "handle_call"
                        }
                    ),
                    n,
                );
            }
        }
        let family = head.map_or_else(|| function.to_owned(), |m| format!("{m}:{function}"));
        if MFA.contains(&family.as_str()) {
            for pair in args.windows(2) {
                let [m, f] = [pair[0], pair[1]];
                if f.kind() != "atom" {
                    continue;
                }
                let name = if m.kind() == "atom" {
                    format!("{}::{}", atom(ctx, m), atom(ctx, f))
                } else if m.kind() == "macro_call_expr"
                    && field(m, "name").is_some_and(|k| ctx.text(k) == "MODULE")
                {
                    atom(ctx, f).into()
                } else {
                    continue;
                };
                ctx.reference(row, "calls", &name, f);
                break;
            }
        }
    }
    fn body(&self, n: Node, row: u32, ctx: &mut Context<'a>) {
        match n.kind() {
            "call" => self.call(n, row, ctx),
            "internal_fun" | "external_fun" => {
                if let Some(f) = field(n, "fun").filter(|f| f.kind() == "atom") {
                    let name = if n.kind() == "external_fun" {
                        field(n, "module")
                            .and_then(|m| field(m, "name"))
                            .filter(|m| m.kind() == "atom")
                            .map(|m| format!("{}::{}", atom(ctx, m), atom(ctx, f)))
                    } else {
                        Some(atom(ctx, f).to_owned())
                    };
                    if let Some(name) = name {
                        ctx.reference(row, "references", &name, n)
                    }
                }
            }
            "macro_call_expr" => {
                if let Some(k) = field(n, "name") {
                    let name = ctx.text(k);
                    if !BUILTIN_MACROS.contains(&name) {
                        ctx.reference(
                            row,
                            if field(n, "args").is_some() {
                                "calls"
                            } else {
                                "references"
                            },
                            name,
                            n,
                        )
                    }
                }
            }
            "record_expr" | "record_update_expr" | "record_index_expr" | "record_field_expr" => {
                if let Some(r) = field(n, "name")
                    .filter(|r| r.kind() == "record_name")
                    .and_then(|r| field(r, "name"))
                    .filter(|s| s.kind() == "atom")
                {
                    ctx.reference(row, "references", atom(ctx, r), n)
                }
            }
            _ => (),
        }
        for c in children(n) {
            self.body(c, row, ctx)
        }
    }
    fn function(&mut self, n: Node, ctx: &mut Context<'a>) {
        let clauses: Vec<_> = children(n)
            .into_iter()
            .filter(|c| c.kind() == "function_clause")
            .collect();
        let Some(first) = clauses.first().copied() else {
            return;
        };
        let Some(name) = field(first, "name")
            .map(|c| atom(ctx, c))
            .filter(|s| !s.is_empty())
        else {
            return;
        };
        let row = if let Some((_, row)) = self.last_fn.filter(|(prev, _)| *prev == name) {
            ctx.extend_end_line(row, n.end_position().row as u32 + 1);
            row
        } else {
            let mut prev = n.prev_named_sibling();
            while let Some(v) = prev.filter(|v| v.kind() == "comment") {
                prev = v.prev_named_sibling()
            }
            let spec = prev.filter(|s| {
                s.kind() == "spec" && field(*s, "fun").is_some_and(|f| atom(ctx, f) == name)
            });
            let sig = spec.map_or_else(
                || {
                    let end = field(first, "body").map_or(first.end_byte(), |b| b.start_byte());
                    collapsed(&ctx.source[first.start_byte()..end], usize::MAX)
                },
                |s| collapsed(ctx.text(s), 300),
            );
            let docs = docstring::preceding_docstring(spec.unwrap_or(n), ctx.source);
            let row = ctx.emit(
                "function",
                name,
                n,
                Attributes {
                    docstring: docs.as_deref(),
                    signature: (!sig.is_empty()).then_some(&sig),
                    exported: Some(self.all || self.exported.contains(name)),
                    ..Default::default()
                },
            );
            self.last_fn = Some((name, row));
            row
        };
        for c in clauses {
            self.body(c, row, ctx)
        }
    }
    fn form(&mut self, n: Node, ctx: &mut Context<'a>) {
        match n.kind() {
            "fun_decl" => self.function(n, ctx),
            "record_decl" => {
                if let Some(name) = field(n, "name") {
                    let name = atom(ctx, name);
                    let sign = collapsed(ctx.text(n), 300);
                    let docs = docstring::preceding_docstring(n, ctx.source);
                    let row = ctx.emit(
                        "struct",
                        name,
                        n,
                        Attributes {
                            signature: Some(&sign),
                            docstring: docs.as_deref(),
                            ..Default::default()
                        },
                    );
                    ctx.stack.push((row, name.into()));
                    for c in children(n)
                        .into_iter()
                        .filter(|c| c.kind() == "record_field")
                    {
                        if let Some(key) = field(c, "name") {
                            ctx.emit("field", atom(ctx, key), c, Attributes::default());
                        }
                    }
                    ctx.stack.pop();
                }
            }
            "type_alias" | "opaque" => {
                if let Some(key) = field(n, "name").and_then(|v| field(v, "name")) {
                    ctx.emit(
                        "type_alias",
                        atom(ctx, key),
                        n,
                        Attributes {
                            signature: Some(&collapsed(ctx.text(n), 200)),
                            ..Default::default()
                        },
                    );
                }
            }
            "pp_define" => {
                if let Some(key) = field(n, "lhs").and_then(|v| field(v, "name")) {
                    let row = ctx.emit(
                        "constant",
                        ctx.text(key),
                        n,
                        Attributes {
                            signature: Some(&collapsed(ctx.text(n), 200)),
                            ..Default::default()
                        },
                    );
                    if let Some(v) = field(n, "replacement") {
                        self.body(v, row, ctx)
                    }
                }
            }
            "behaviour_attribute" => {
                if let Some(b) = field(n, "name") {
                    ctx.reference(ctx.top(), "implements", atom(ctx, b), n)
                }
            }
            "pp_include" | "pp_include_lib" | "import_attribute" => {
                let (name, sig) = if n.kind() == "import_attribute" {
                    (
                        field(n, "module").map(|m| atom(ctx, m)),
                        collapsed(ctx.text(n), 200),
                    )
                } else {
                    (
                        field(n, "file").map(|f| ctx.text(f).trim_matches('"')),
                        ctx.text(n).trim().to_owned(),
                    )
                };
                if let Some(name) = name.filter(|s| !s.is_empty()) {
                    ctx.emit(
                        "import",
                        name,
                        n,
                        Attributes {
                            signature: Some(&sig),
                            ..Default::default()
                        },
                    );
                    ctx.reference(ctx.top(), "imports", name, n);
                }
            }
            "spec" | "callback" | "module_attribute" => (),
            "tuple"
                if n.parent().is_some_and(|p| p.kind() == "source_file")
                    && {
                        let p = ctx.path.to_ascii_lowercase();
                        p.ends_with(".app") || p.ends_with(".app.src")
                    }
                    && n.named_child(0)
                        .is_some_and(|v| v.kind() == "atom" && atom(ctx, v) == "application") =>
            {
                if let Some(props) = n.named_child(2).filter(|v| v.kind() == "list") {
                    for prop in children(props).into_iter().filter(|p| p.kind() == "tuple") {
                        let (Some(k), Some(v)) = (
                            prop.named_child(0).filter(|k| k.kind() == "atom"),
                            prop.named_child(1),
                        ) else {
                            continue;
                        };
                        match (atom(ctx, k), v.kind()) {
                            ("mod", "tuple") => {
                                if let Some(m) = v.named_child(0).filter(|m| m.kind() == "atom") {
                                    ctx.reference(ctx.top(), "references", atom(ctx, m), m)
                                }
                            }
                            ("applications" | "included_applications", "list") => {
                                for a in children(v).into_iter().filter(|a| a.kind() == "atom") {
                                    ctx.reference(ctx.top(), "imports", atom(ctx, a), a)
                                }
                            }
                            _ => (),
                        }
                    }
                }
            }
            _ => self.body(n, ctx.top(), ctx),
        }
    }
}
pub(crate) fn extract(path: &str, source: &str) -> Result<EmitOut, String> {
    let tree = parse_tree(source, "erlang")?;
    let forms = children(tree.root_node());
    let mut ctx = Context::new(path, source);
    let mut state = State::collect(&forms, &ctx);
    if let Some((n, k)) = forms
        .iter()
        .find(|f| f.kind() == "module_attribute")
        .and_then(|n| field(*n, "name").map(|k| (*n, k)))
    {
        let name = atom(&ctx, k);
        let row = ctx.emit("namespace", name, n, Attributes::default());
        ctx.stack.push((row, name.into()));
    }
    for n in forms {
        state.form(n, &mut ctx)
    }
    Ok(ctx.finish())
}
