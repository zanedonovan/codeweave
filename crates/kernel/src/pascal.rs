// MIT, adapted from cloudspannerecosystem/spannercg (Copyright 2026 Google LLC).
//! Delphi/Pascal: match implementation bodies to interface declarations; do not
//! turn ordinary field reads into calls just because they contain a dot.
use crate::{buffers::EmitOut, docstring::preceding_docstring, syntax::*};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;
#[derive(Default)]
struct State<'t> {
    methods: HashMap<String, u32>,
    declared: HashSet<String>,
    imports: HashSet<String>,
    callbacks: Vec<(u32, String, Node<'t>)>,
}
fn field<'a>(n: Node, k: &str, ctx: &Context<'a>) -> Option<&'a str> {
    n.child_by_field_name(k).map(|id| ctx.text(id))
}
fn sig(n: Node, ctx: &Context) -> Option<String> {
    let a = field(n, "args", ctx);
    let t = child_kind(n, "typeref").map(|v| ctx.text(v));
    match (a, t) {
        (None, None) => None,
        (a, t) => Some(format!(
            "{}{}",
            a.unwrap_or(""),
            t.map(|x| format!(": {x}")).unwrap_or_default()
        )),
    }
}
fn direct_ids(n: Node, ctx: &Context) -> String {
    children(n)
        .into_iter()
        .filter(|x| x.kind() == "identifier")
        .map(|id| ctx.text(id))
        .collect::<Vec<_>>()
        .join(".")
}
fn target(n: Node, ctx: &Context, parenless: bool) -> Option<String> {
    if n.kind() == "identifier" {
        return Some(ctx.text(n).into());
    }
    if n.kind() != "exprDot" {
        return None;
    }
    let inner = if parenless {
        n.named_child(0)
            .filter(|x| matches!(x.kind(), "exprCall" | "exprDot"))
    } else {
        child_kind(n, "exprCall")
    };
    let Some(inner) = inner else {
        return Some(direct_ids(n, ctx));
    };
    let method = children(n)
        .into_iter()
        .rev()
        .find(|x| x.kind() == "identifier")
        .map(|x| ctx.text(x))?;
    let inner = if inner.kind() == "exprCall" {
        inner.named_child(0)?
    } else {
        inner
    };
    let raw = if inner.kind() == "identifier" {
        ctx.text(inner).to_owned()
    } else {
        direct_ids(inner, ctx)
    };
    Some(
        if matches!(raw.as_bytes(),[b'T'|b'I',ch,..] if ch.is_ascii_uppercase()) {
            format!("{raw}().{method}")
        } else {
            method.into()
        },
    )
}
impl<'t> State<'t> {
    fn capture(&mut self, n: Node<'t>, ctx: &Context) {
        let values = match n.kind() {
            "exprArgs" => children(n),
            "assignment" => n.child_by_field_name("rhs").into_iter().collect(),
            _ => return,
        };
        for v in values {
            let val = if v.kind() == "exprUnary" {
                v.child_by_field_name("operand").unwrap_or(v)
            } else {
                v
            };
            if val.kind() == "identifier" {
                self.callbacks.push((ctx.top(), ctx.text(val).into(), val))
            }
        }
    }
    fn call(&mut self, n: Node<'t>, ctx: &mut Context) {
        if let Some(name) = n
            .named_child(0)
            .and_then(|f| target(f, ctx, false))
            .filter(|n| !n.is_empty())
        {
            ctx.reference(ctx.top(), "calls", &name, n)
        }
        if let Some(a) = child_kind(n, "exprArgs") {
            self.block(a, ctx)
        }
    }
    fn block(&mut self, n: Node<'t>, ctx: &mut Context) {
        for c in children(n) {
            self.capture(c, ctx);
            match c.kind() {
                "exprCall" => {
                    self.call(c, ctx);
                    if let Some(a) = child_kind(c, "exprArgs") {
                        self.capture(a, ctx)
                    }
                }
                "exprDot" if n.kind() == "statement" => {
                    if let Some(t) = target(c, ctx, true).filter(|s| !s.is_empty()) {
                        ctx.reference(ctx.top(), "calls", &t, c)
                    }
                }
                "exprDot" => {
                    for x in children(c).into_iter().filter(|x| x.kind() == "exprCall") {
                        self.call(x, ctx)
                    }
                }
                _ => self.block(c, ctx),
            }
        }
    }
    fn walk(&mut self, n: Node<'t>, ctx: &mut Context, vis: u8, container: bool) {
        let ty = n.kind();
        let name = field(n, "name", ctx);
        match ty {
            "unit" | "program" | "library" => {
                let module = child_kind(n, "moduleName")
                    .map(|x| ctx.text(x))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| {
                        ctx.path
                            .rsplit(['/', '\\'])
                            .next()
                            .unwrap_or(ctx.path)
                            .rsplit_once('.')
                            .map(|(stem, _)| stem)
                            .unwrap_or(ctx.path)
                    });
                ctx.emit("module", module, n, Attributes::default());
            }
            "declType" => {
                if let Some(name) = name {
                    let inner = child_kind(n, "declClass")
                        .or_else(|| child_kind(n, "declIntf"))
                        .or_else(|| child_kind(n, "type").and_then(|t| child_kind(t, "declEnum")));
                    let k = match inner.map(|x| x.kind()) {
                        Some("declClass") => "class",
                        Some("declIntf") => "interface",
                        Some("declEnum") => "enum",
                        _ => "type_alias",
                    };
                    let row = ctx.emit(k, name, n, Attributes::default());
                    if let Some(inner) = inner {
                        if k == "class" {
                            for (i, base) in children(inner)
                                .into_iter()
                                .filter(|x| x.kind() == "typeref")
                                .enumerate()
                            {
                                ctx.reference(
                                    row,
                                    if i == 0 { "extends" } else { "implements" },
                                    ctx.text(base),
                                    base,
                                )
                            }
                        }
                        ctx.stack.push((row, name.into()));
                        for c in children(inner) {
                            self.walk(c, ctx, vis, true)
                        }
                        ctx.stack.pop();
                    }
                }
                return;
            }
            "declSection" => {
                let vis = (0..n.child_count())
                    .filter_map(|i| {
                        n.child(i).and_then(|c| match c.kind() {
                            "kPublic" | "kPublished" => Some(1),
                            "kPrivate" => Some(2),
                            "kProtected" => Some(3),
                            _ => None,
                        })
                    })
                    .next()
                    .unwrap_or(vis);
                for c in children(n) {
                    self.walk(c, ctx, vis, container)
                }
                return;
            }
            "declUses" => {
                for m in children(n).into_iter().filter(|x| x.kind() == "moduleName") {
                    let name = ctx.text(m);
                    ctx.emit(
                        "import",
                        name,
                        m,
                        Attributes {
                            signature: Some(ctx.text(n).trim()),
                            ..Default::default()
                        },
                    );
                    ctx.reference(ctx.top(), "imports", name, m);
                    self.imports.insert(name.into());
                }
                return;
            }
            "declProp" | "declField" | "declVar" | "declEnumValue" | "declConst" => {
                if let Some(name) = name {
                    let k = match ty {
                        "declProp" => "property",
                        "declField" => "field",
                        "declEnumValue" => "enum_member",
                        "declConst" => "constant",
                        _ => "variable",
                    };
                    ctx.emit(
                        k,
                        name,
                        n,
                        Attributes {
                            visibility: if matches!(k, "property" | "field") {
                                vis
                            } else {
                                0
                            },
                            signature: if k == "constant" {
                                child_kind(n, "defaultValue").map(|v| ctx.text(v))
                            } else {
                                None
                            },
                            ..Default::default()
                        },
                    );
                }
                return;
            }
            "declProc" => {
                if let Some(name) = name {
                    let s = sig(n, ctx);
                    let docs = preceding_docstring(n, ctx.source);
                    let ret = child_kind(n, "typeref")
                        .map(|c| ctx.text(child_kind(c, "identifier").unwrap_or(c)).trim())
                        .filter(|s| {
                            !s.is_empty()
                                && s.bytes().enumerate().all(|(i, b)| {
                                    b.is_ascii_alphabetic()
                                        || b == b'_'
                                        || (i > 0 && b.is_ascii_digit())
                                })
                        });
                    let row = ctx.emit(
                        if container { "method" } else { "function" },
                        name,
                        n,
                        Attributes {
                            signature: s.as_deref(),
                            docstring: docs.as_deref(),
                            visibility: vis,
                            static_: Some(child_kind(n, "kClass").is_some()),
                            return_type: ret,
                            exported: (!container).then_some(false),
                            ..Default::default()
                        },
                    );
                    self.declared.insert(name.into());
                    self.methods.entry(name.to_lowercase()).or_insert(row);
                    for i in 0..ctx.stack.len() {
                        let key = ctx.stack[i..]
                            .iter()
                            .map(|(_, n)| n.as_str())
                            .chain(std::iter::once(name))
                            .collect::<Vec<_>>()
                            .join(".")
                            .to_lowercase();
                        self.methods.insert(key, row);
                    }
                }
                return;
            }
            "defProc" => {
                if let Some((decl, full)) =
                    child_kind(n, "declProc").and_then(|d| field(d, "name", ctx).map(|x| (d, x)))
                {
                    let full = full.trim();
                    let short = full.rsplit('.').next().unwrap_or(full);
                    let key = full.to_lowercase();
                    let row = self
                        .methods
                        .get(&key)
                        .or_else(|| self.methods.get(&short.to_lowercase()))
                        .copied()
                        .unwrap_or_else(|| {
                            if full.contains('.') {
                                return ctx.top();
                            }
                            let s = sig(decl, ctx);
                            let r = ctx.emit(
                                "function",
                                full,
                                decl,
                                Attributes {
                                    signature: s.as_deref(),
                                    visibility: vis,
                                    ..Default::default()
                                },
                            );
                            self.methods.insert(key, r);
                            self.declared.insert(full.into());
                            r
                        });
                    if let Some(b) = child_kind(n, "block") {
                        ctx.stack.push((row, short.into()));
                        self.block(b, ctx);
                        ctx.stack.pop();
                    }
                }
                return;
            }
            "block" => {
                self.block(n, ctx);
                return;
            }
            "exprCall" => {
                self.call(n, ctx);
                return;
            }
            _ => {}
        }
        for c in children(n) {
            self.walk(c, ctx, vis, container)
        }
    }
}
pub(crate) fn extract(path: &str, source: &str) -> Result<EmitOut, String> {
    let tree = parse_tree(source, "pascal")?;
    let mut ctx = Context::new(path, source);
    let mut state = State::default();
    state.walk(tree.root_node(), &mut ctx, 0, false);
    let mut seen = HashSet::new();
    for (row, name, n) in state.callbacks {
        if (state.declared.contains(&name) || state.imports.contains(&name))
            && seen.insert((row, name.clone()))
        {
            ctx.reference(row, "function_ref", &name, n)
        }
    }
    Ok(ctx.finish())
}
