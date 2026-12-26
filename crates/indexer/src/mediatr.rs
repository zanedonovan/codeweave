//! MediatR cross-file dispatch constrained by project, namespace, receiver interface,
//! message contract, handler interface and its concrete Handle parameter.
mod scopes;
mod extension_calls;
pub(crate) use extension_calls::unclaimed as select_extension_calls;
pub(crate) mod razor;
mod sites;
mod type_slots;
mod types;
use cap_std::fs::Dir;
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node as N, Parser};
use types::{Catalog, Decl, Names, Ty};
fn kids(n: N<'_>) -> impl Iterator<Item = N<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn f<'a>(n: N<'a>, key: &str) -> Option<N<'a>> {
    n.child_by_field_name(key)
}
fn t<'s>(n: N<'_>, s: &'s str) -> &'s str {
    &s[n.byte_range()]
}
fn position(n: N<'_>, s: &str) -> (u32, u32) {
    let p = n.start_position();
    (
        p.row as u32 + 1,
        s[n.start_byte() - p.column..n.start_byte()]
            .encode_utf16()
            .count() as u32,
    )
}
fn unique_method(gr: &GraphFile, m: N<'_>, s: &str) -> Option<String> {
    let name = t(f(m, "name")?, s);
    let (l, c) = position(m, s);
    let mut matches = gr.nodes.iter().filter(|n| {
        n.kind == "method"
            && n.name == name
            && n.start_line == l
            && n.start_column == c
            && n.end_line == m.end_position().row as u32 + 1
    });
    let h = matches.next()?;
    matches.next().is_none().then(|| h.id.clone())
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
enum Op {
    Send,
    Publish,
}
impl Op {
    fn receiver(self, ty: &str) -> bool {
        ty == "MediatR.IMediator"
            || matches!(
                (self, ty),
                (Self::Send, "MediatR.ISender") | (Self::Publish, "MediatR.IPublisher")
            )
    }
    fn handler(self) -> &'static str {
        match self {
            Self::Send => "MediatR.IRequestHandler",
            Self::Publish => "MediatR.INotificationHandler",
        }
    }
    fn marker(self) -> &'static str {
        match self {
            Self::Send => "MediatR.IRequest",
            Self::Publish => "MediatR.INotification",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Send => "Send",
            Self::Publish => "Publish",
        }
    }
}
#[derive(Clone)]
struct Site {
    path: String,
    id: String,
    ctx: Names,
    op: Op,
    recv: Ty,
    msg: Ty,
    line: u32,
    col: u32,
}
struct Handle {
    owner: Decl,
    id: String,
    first: Ty,
    token: Ty,
    returns: Ty,
}
#[derive(Default)]
struct Unit {
    slots: type_slots::TypeSlots,
    extensions: Option<extension_calls::Unit>,
    unmodeled_global_using: bool,
    decls: Vec<Decl>,
    sites: Vec<Site>,
    handlers: Vec<Handle>,
}
#[derive(Default)]
pub(crate) struct Bridge {
    units: BTreeMap<String, Unit>,
    scopes: BTreeMap<String, String>,
    extension_facts: usize,
    extension_exhausted: bool,
}
fn declared(n: N<'_>) -> bool {
    matches!(
        n.kind(),
        "class_declaration"
            | "record_declaration"
            | "interface_declaration"
            | "struct_declaration"
            | "enum_declaration"
            | "delegate_declaration"
    )
}
fn content(
    unit: &mut Unit,
    gr: &GraphFile,
    src: &str,
    container: N<'_>,
    ctx: &Names,
    depth: usize,
) {
    if depth > 16 {
        return;
    }
    let Some(mut ctx) = ctx.refine(container, src) else {
        return;
    };
    let scoped = kids(container)
        .filter(|n| n.kind() == "file_scoped_namespace_declaration")
        .collect::<Vec<_>>();
    if let [fs] = &scoped[..] {
        let Some(ns) = f(*fs, "name").and_then(|n| types::simple_path(n, src)) else {
            return;
        };
        ctx.ns = ns;
    } else if !scoped.is_empty() {
        return;
    }
    for n in kids(container) {
        if n.kind() == "namespace_declaration" {
            if let (Some(ns), Some(body)) = (
                f(n, "name").and_then(|p| types::simple_path(p, src)),
                f(n, "body"),
            ) {
                let mut next = ctx.clone();
                next.ns = if ctx.ns.is_empty() {
                    ns
                } else {
                    format!("{}.{ns}", ctx.ns)
                };
                content(unit, gr, src, body, &next, depth + 1)
            }
            continue;
        }
        if !declared(n) {
            continue;
        }
        let Some(name) = f(n, "name") else { continue };
        let name = t(name, src);
        let arity = kids(n)
            .find(|v| v.kind() == "type_parameter_list")
            .map_or(0, |p| kids(p).count());
        let bases = kids(n)
            .find(|v| v.kind() == "base_list")
            .map(|b| {
                kids(b)
                    .map(|v| Ty::from(v, src))
                    .collect::<Option<Vec<_>>>()
            })
            .flatten()
            .unwrap_or_default();
        let fq = if ctx.ns.is_empty() {
            name.into()
        } else {
            format!("{}.{name}", ctx.ns)
        };
        let d = Decl {
            path: gr.path.clone(),
            fq,
            arity,
            bases,
            ctx: ctx.clone(),
            class: matches!(n.kind(), "class_declaration" | "record_declaration"),
        };
        unit.decls.push(d.clone());
        let Some(body) = f(n, "body").filter(|_| d.class) else {
            continue;
        };
        // Generic owners and local nested type shadowing need compiler resolution.
        if arity > 0 || kids(body).any(declared) {
            continue;
        }
        let abstract_owner =
            kids(n).any(|p| p.kind() == "modifier" && matches!(t(p, src), "abstract" | "static"));
        for m in kids(body).filter(|m| m.kind() == "method_declaration") {
            if f(m, "type_parameters").is_some() {
                continue;
            }
            let handle = f(m, "name").is_some_and(|x| t(x, src) == "Handle");
            let dispatch = f(m, "body").is_some_and(|x| {
                let v = t(x, src);
                v.contains("Send") || v.contains("Publish")
            });
            if !handle && !dispatch {
                continue;
            }
            let Some(id) = unique_method(gr, m, src) else {
                continue;
            };
            if dispatch {
                sites::collect(unit, gr, src, &ctx, n, m, &id);
            }
            if f(m, "name").is_none_or(|v| t(v, src) != "Handle") || f(m, "body").is_none() {
                continue;
            }
            let mods = kids(m)
                .filter(|v| v.kind() == "modifier")
                .map(|v| t(v, src))
                .collect::<Vec<_>>();
            if abstract_owner
                || !mods.contains(&"public")
                || mods.contains(&"static")
                || mods.contains(&"abstract")
            {
                continue;
            }
            let Some(params) = f(m, "parameters") else {
                continue;
            };
            let args = kids(params)
                .map(|p| f(p, "type").and_then(|x| Ty::from(x, src)))
                .collect::<Option<Vec<_>>>();
            if let (Some([first, token]), Some(returns)) = (
                args.as_deref(),
                f(m, "returns").and_then(|v| Ty::from(v, src)),
            ) {
                unit.handlers.push(Handle {
                    owner: d.clone(),
                    id,
                    first: first.clone(),
                    token: token.clone(),
                    returns,
                })
            }
        }
    }
}
impl Bridge {
    pub(crate) fn scan(&mut self, gr: &GraphFile, src: &str) {
        if gr.language != "csharp" {
            return;
        }
        let mut p = Parser::new();
        let Some(tree) = cg_kernel::grammar_for("csharp")
            .and_then(|g| p.set_language(&g).ok())
            .and_then(|_| p.parse(src, None))
            .filter(|t| !t.root_node().has_error())
        else {
            return;
        };
        let root = tree.root_node();
        let global = kids(root)
            .filter(|n| n.kind() == "using_directive")
            .any(|n| {
                (0..n.child_count())
                    .filter_map(|i| n.child(i))
                    .any(|t| t.kind() == "global")
            });
        let mut unit = Unit {
            slots: type_slots::TypeSlots::from(gr, src, root),
            extensions: self.capture_extensions(gr, src, root),
            unmodeled_global_using: global,
            ..Default::default()
        };
        content(&mut unit, gr, src, tree.root_node(), &Names::default(), 0);
        self.units.insert(gr.path.clone(), unit);
    }
    fn capture_extensions(&mut self, gr: &GraphFile, src: &str, root: N<'_>) -> Option<extension_calls::Unit> {
        if self.extension_exhausted {
            return None;
        }
        let unit = extension_calls::Unit::from(gr, src, root)?;
        self.extension_facts = self.extension_facts.saturating_add(unit.facts());
        if self.extension_facts > extension_calls::MAX_TOTAL_FACTS {
            self.extension_exhausted = true;
            for old in self.units.values_mut() {
                old.extensions = None;
            }
            return None;
        }
        Some(unit)
    }
    pub(crate) fn managed_slots(&self, path: &str) -> impl Iterator<Item = usize> + '_ {
        self.units
            .get(path)
            .into_iter()
            .flat_map(|u| u.slots.managed.iter().copied())
    }
    pub(crate) fn project_scopes(&mut self, dir: &Dir) -> anyhow::Result<BTreeMap<String, String>> {
        self.scopes = scopes::discover(dir, self.units.keys())?;
        let ambiguous = self
            .units
            .iter()
            .filter(|(_, u)| u.unmodeled_global_using)
            .filter_map(|(p, _)| self.scopes.get(p).cloned())
            .collect::<BTreeSet<_>>();
        self.scopes.retain(|_, s| !ambiguous.contains(s));
        Ok(self.scopes.clone())
    }
    pub(crate) fn qualified_type_slots(
        &self,
        admitted: &BTreeSet<String>,
        omissions: &crate::corpus::CsharpOmissions,
        authority: &crate::corpus::CsharpAuthority,
        covered: &BTreeSet<&str>,
    ) -> BTreeMap<String, Vec<Edge>> {
        type_slots::qualified_edges(&self.units, &self.scopes, admitted, omissions, authority, covered)
    }
    pub(crate) fn extension_calls(
        &self,
        admitted: &BTreeSet<String>,
        omissions: &crate::corpus::CsharpOmissions,
        authority: &crate::corpus::CsharpAuthority,
        covered: &BTreeSet<&str>,
    ) -> BTreeMap<String, Vec<Edge>> {
        extension_calls::edges(&self.units, &self.scopes, admitted, omissions, authority, covered)
    }
    /// Recheck the existing marker-name evidence for every participating
    /// source whose scope actually produced a new certificate.
    pub(crate) fn qualified_scope_fence(
        &self,
        links: &BTreeMap<String, Vec<Edge>>,
    ) -> BTreeMap<String, String> {
        let active: BTreeSet<_> = links.keys().filter_map(|p| self.scopes.get(p)).collect();
        self.scopes
            .iter()
            .filter(|(_, s)| active.contains(s))
            .map(|(p, s)| (p.clone(), s.clone()))
            .collect()
    }
    pub(crate) fn recheck_qualified_scopes(
        dir: &Dir,
        fence: &BTreeMap<String, String>,
    ) -> anyhow::Result<()> {
        if !fence.is_empty() {
            anyhow::ensure!(
                &scopes::discover(dir, fence.keys())? == fence,
                "C# qualified type scope changed before publication; retry"
            );
        }
        Ok(())
    }
    pub(crate) fn apply(self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        let mut cat = Catalog::default();
        for (path, u) in &self.units {
            let Some(scope) = self.scopes.get(path) else {
                continue;
            };
            for d in &u.decls {
                cat.decls
                    .entry((scope.clone(), d.fq.clone(), d.arity))
                    .or_default()
                    .push(d.clone());
            }
        }
        let mut handlers = BTreeMap::<(&str, Op, Ty), Vec<&Handle>>::new();
        for (path, u) in &self.units {
            let Some(scope) = self.scopes.get(path) else {
                continue;
            };
            for h in &u.handlers {
                let d = &h.owner;
                let c = &d.ctx;
                if cat
                    .decls
                    .get(&(scope.clone(), d.fq.clone(), d.arity))
                    .is_none_or(|v| v.len() != 1)
                {
                    continue;
                }
                let Some(token) = cat.framework(scope, c, &h.token) else {
                    continue;
                };
                if token != "System.Threading.CancellationToken" {
                    continue;
                }
                let ret = c.expanded(&h.returns);
                if cat.framework(scope, c, ret).as_deref() != Some("System.Threading.Tasks.Task") {
                    continue;
                }
                for b in &d.bases {
                    let b = c.expanded(b);
                    let Some(fr) = cat.framework(scope, c, b) else {
                        continue;
                    };
                    let Some(op) = [Op::Send, Op::Publish]
                        .into_iter()
                        .find(|op| op.handler() == fr)
                    else {
                        continue;
                    };
                    let Some(first) = b.args.first().and_then(|r| cat.resolve(scope, c, r)) else {
                        continue;
                    };
                    if cat.resolve(scope, c, &h.first).as_ref() != Some(&first) {
                        continue;
                    }
                    let Some(msg) = cat.lookup(scope, &first) else {
                        continue;
                    };
                    let markers = msg
                        .bases
                        .iter()
                        .map(|m| msg.ctx.expanded(m))
                        .filter(|m| {
                            cat.framework(scope, &msg.ctx, m).as_deref() == Some(op.marker())
                        })
                        .collect::<Vec<_>>();
                    let [marker] = &markers[..] else { continue };
                    if op == Op::Send
                        && (marker.args.len() + 1 != b.args.len()
                            || !responses_agree(&cat, scope, b, c, marker, &msg.ctx))
                    {
                        continue;
                    }
                    if !responses_agree(&cat, scope, b, c, ret, c) {
                        continue;
                    }
                    handlers.entry((scope, op, first)).or_default().push(h);
                }
            }
        }
        let mut out = type_slots::edges(&self.units, &self.scopes, covered);
        for (path, u) in &self.units {
            if covered.contains(path.as_str()) {
                continue;
            }
            let Some(scope) = self.scopes.get(path) else {
                continue;
            };
            let mut seen = BTreeSet::new();
            let mut sites = u.sites.iter().collect::<Vec<_>>();
            sites.sort_by_key(|s| (s.line, s.col));
            for s in sites {
                let Some(recv) = cat.framework(scope, &s.ctx, &s.recv) else {
                    continue;
                };
                if !s.op.receiver(&recv) {
                    continue;
                }
                let Some(msg) = cat.resolve(scope, &s.ctx, &s.msg) else {
                    continue;
                };
                let Some(decl) = cat.lookup(scope, &msg) else {
                    continue;
                };
                if covered.contains(decl.path.as_str()) {
                    continue;
                }
                let Some(hs) = handlers.get(&(scope, s.op, msg.clone())) else {
                    continue;
                };
                if s.op == Op::Send && hs.len() != 1 {
                    continue;
                }
                for h in hs {
                    if seen.len() >= 80
                        || covered.contains(h.owner.path.as_str())
                        || h.id == s.id
                        || !seen.insert((&s.id, &h.id))
                    {
                        continue;
                    }
                    let at = format!("{}:{}", s.path, s.line);
                    out.entry(path.clone()).or_default().push(Edge{source:s.id.clone(),target:h.id.clone(),kind:"calls".into(),line:Some(s.line),column:Some(s.col),provenance:"heuristic".into(),metadata:serde_json::json!({"synthesizedBy":"mediatr-dispatch","via":msg.name.rsplit('.').next(),"registeredAt":at,"dispatchAt":at,"receiverInterface":recv,"operation":s.op.name(),"messageType":format_type(&msg),"projectScope":scope}),..Default::default()});
                }
            }
        }
        out
    }
}
fn format_type(t: &Ty) -> String {
    if t.args.is_empty() {
        t.name.clone()
    } else {
        format!(
            "{}<{}>",
            t.name,
            t.args.iter().map(format_type).collect::<Vec<_>>().join(",")
        )
    }
}
fn responses_agree(c: &Catalog, scope: &str, b: &Ty, ctx: &Names, m: &Ty, mc: &Names) -> bool {
    let (Some(a), Some(z)) = (b.args.get(1), m.args.first()) else {
        return b.args.len() == 1 && m.args.is_empty();
    };
    match (c.resolve(scope, ctx, a), c.resolve(scope, mc, z)) {
        (Some(a), Some(z)) => a == z,
        // Missing framework-external DTO declaration in the original sample:
        // same simple spelling in the same lexical namespace, not a proof of runtime DI.
        (None, None) => {
            a == z
                && ctx.ns == mc.ns
                && a.args.is_empty()
                && types::word(&a.name)
                && !ctx.aliases.contains_key(&a.name)
                && !mc.aliases.contains_key(&z.name)
        }
        _ => false,
    }
}
