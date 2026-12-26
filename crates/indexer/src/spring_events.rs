//! Conservative Spring ApplicationEventPublisher → listener binding. The event identity is its
//! explicit Java package/type, never a project-wide short name. These are possible calls:
//! component scanning, transactional phases and actual bean wiring are runtime decisions.
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

mod legacy;
mod payload;

const PUBLISHER: &str = "org.springframework.context.ApplicationEventPublisher";
const ANNOTATION: &str = "org.springframework.context.event.EventListener";
const TRANSACTIONAL: &str = "org.springframework.transaction.event.TransactionalEventListener";
const INTERFACE: &str = "org.springframework.context.ApplicationListener";
const MAX_FANOUT: usize = 64;

#[derive(Default)]
pub(crate) struct Bridge {
    mvc: crate::route_candidates::rest::spring::Routes,
    definitions: BTreeMap<String, usize>,
    listeners: BTreeMap<String, Vec<(Member, bool, Option<payload::Binding>)>>,
    inheritance: legacy::Hierarchy,
    shadowed_sdk: bool,
    payload_types: payload::Types,
    publications: Vec<(String, Member, u32, u32, Option<payload::Binding>)>,
}
#[derive(Clone)]
struct Member {
    owner: String,
    path: String,
    id: String,
}

fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn only(n: Node<'_>) -> Option<Node<'_>> {
    let mut it = children(n);
    let first = it.next()?;
    it.next().is_none().then_some(first)
}
fn field<'a>(n: Node<'a>, k: &str) -> Option<Node<'a>> {
    n.child_by_field_name(k)
}
fn name<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    Some(&s[field(n, "name")?.byte_range()])
}
fn is_type(n: Node) -> bool {
    matches!(
        n.kind(),
        "class_declaration"
            | "record_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "annotation_type_declaration"
    )
}
fn path_name(s: &str) -> bool {
    !s.is_empty() && s.split('.').all(crate::resolution::ident)
}

pub(super) struct Unit<'s> {
    pub(super) src: &'s str,
    pub(super) package: &'s str,
    pub(super) imports: BTreeMap<&'s str, &'s str>,
}
impl<'s> Unit<'s> {
    pub(super) fn new(root: Node, s: &'s str) -> Option<Self> {
        let package = children(root).find(|n| n.kind() == "package_declaration")?;
        let package =
            children(package).find(|n| matches!(n.kind(), "identifier" | "scoped_identifier"))?;
        let package = &s[package.byte_range()];
        if !path_name(package) {
            return None;
        }
        let mut imports = BTreeMap::new();
        for n in children(root).filter(|n| n.kind() == "import_declaration") {
            // A static import can introduce a nested type; without a classpath, it cannot
            // safely be treated as an ordinary static function or constant.
            if (0..n.child_count())
                .filter_map(|i| n.child(i))
                .any(|c| c.kind() == "static")
            {
                return None;
            }
            // A wildcard prevents distinguishing unknown names from package members without a classpath.
            if children(n).any(|k| k.kind() == "asterisk") {
                return None;
            }
            let i = only(n)?;
            let p = &s[i.byte_range()];
            let (_, short) = p.rsplit_once('.')?;
            if !path_name(p) || imports.insert(short, p).is_some_and(|v| v != p) {
                return None;
            }
        }
        Some(Self {
            src: s,
            package,
            imports,
        })
    }
    pub(super) fn resolve(&self, n: Node) -> Option<String> {
        if !matches!(
            n.kind(),
            "type_identifier" | "scoped_type_identifier" | "identifier" | "scoped_identifier"
        ) {
            return None;
        }
        let s = &self.src[n.byte_range()];
        if !path_name(s) {
            return None;
        }
        Some(if s.contains('.') {
            s.into()
        } else if let Some(full) = self.imports.get(s) {
            (*full).into()
        } else {
            format!("{}.{}", self.package, s)
        })
    }
}
impl Bridge {
    pub(crate) fn invalidate_payload_types(&mut self) {
        self.payload_types.invalidate();
    }
    pub(crate) fn scan(&mut self, f: &GraphFile, src: &str) {
        if f.language != "java" {
            return;
        }
        self.mvc.scan(f, src);
        // Count declared symbols even in files which cannot be used for binding. In particular,
        // a duplicate event in a separate module must invalidate a previous unique identity.
        for n in &f.nodes {
            if matches!(n.kind.as_str(), "class" | "interface" | "enum" | "struct") {
                if let Some((pkg, t)) = n.qualified_name.split_once("::") {
                    if path_name(pkg) && crate::resolution::ident(t) {
                        *self.definitions.entry(format!("{pkg}.{t}")).or_default() += 1;
                    }
                }
            }
        }
        let mut parser = Parser::new();
        let Some(tree) = cg_kernel::grammar_for("java")
            .and_then(|g| parser.set_language(&g).ok())
            .and_then(|_| parser.parse(src, None))
        else {
            self.payload_types.invalidate();
            return;
        };
        self.shadowed_sdk |= legacy::vendor_shadow(tree.root_node(), src);
        self.payload_types.observe_records(tree.root_node(), f, src);
        if tree.root_node().has_error() {
            self.payload_types.invalidate();
            return;
        }
        self.payload_types.observe(tree.root_node(), f, src);
        let Some(u) = Unit::new(tree.root_node(), src) else {
            return;
        };
        // A shared qname and line envelope is insufficient to identify either
        // overload in a compact/generated file. Do not retain an arbitrary row.
        let mut methods = BTreeMap::new();
        for row in f.nodes.iter().filter(|n| n.kind == "method") {
            methods
                .entry((row.qualified_name.as_str(), row.start_line, row.end_line))
                .and_modify(|v| *v = None)
                .or_insert(Some(row.id.as_str()));
        }
        for c in children(tree.root_node()).filter(|n| n.kind() == "class_declaration") {
            self.inheritance.observe(c, &u, &f.path);
            let (Some(cls), Some(body)) = (name(c, src), field(c, "body")) else {
                continue;
            };
            if field(c, "type_parameters").is_some()
                || field(c, "superclass").is_some()
                || children(body).any(is_type)
            {
                continue;
            }
            let legacy = legacy_event(c, &u).filter(|_| legacy::concrete(c));
            let mut fields = BTreeSet::new();
            let mut typed_fields = BTreeMap::new();
            for member in children(body).filter(|n| n.kind() == "field_declaration") {
                let publisher =
                    field(member, "type").and_then(|t| u.resolve(t)).as_deref() == Some(PUBLISHER);
                for var in children(member).filter(|n| n.kind() == "variable_declarator") {
                    let Some(v) = name(var, src) else { continue };
                    if publisher {
                        fields.insert(v);
                    }
                    typed_fields
                        .entry(v)
                        .and_modify(|b| *b = None)
                        .or_insert_with(|| payload::field_receiver(member, var, &u));
                }
            }
            let owner = format!("{}.{cls}", u.package);
            for m in children(body).filter(|n| {
                n.kind() == "method_declaration" && field(*n, "type_parameters").is_none()
            }) {
                let Some(method_name) = name(m, src) else {
                    continue;
                };
                let q = format!("{}::{cls}::{method_name}", u.package);
                let Some(Some(id)) = methods.get(&(
                    q.as_str(),
                    m.start_position().row as u32 + 1,
                    m.end_position().row as u32 + 1,
                )) else {
                    continue;
                };
                let member = Member {
                    owner: owner.clone(),
                    path: f.path.clone(),
                    id: (*id).into(),
                };
                let observation =
                    annotation_event(m, &u)
                        .map(|event| (event, false))
                        .or_else(|| {
                            legacy
                                .as_deref()
                                .filter(|ty| legacy::implementation(m, &u, ty))
                                .map(|ty| (ty.to_owned(), true))
                        });
                if let Some((event, requires_hierarchy)) = observation {
                    let typed_target = if requires_hierarchy {
                        payload::legacy_listener(c, m, &u, &event)
                    } else {
                        payload::annotated_listener(c, m, &u, &event)
                    };
                    self.listeners.entry(event).or_default().push((
                        member.clone(),
                        requires_hierarchy,
                        typed_target,
                    ));
                }
                if let Some(body) = field(m, "body") {
                    self.scan_publications(
                        f,
                        m,
                        body,
                        &u,
                        &member,
                        &fields,
                        &typed_fields,
                        field(c, "interfaces").is_none(),
                    );
                }
            }
        }
    }

    fn scan_publications(
        &mut self,
        file: &GraphFile,
        m: Node,
        body: Node,
        u: &Unit,
        member: &Member,
        fields: &BTreeSet<&str>,
        typed_fields: &BTreeMap<&str, Option<payload::Binding>>,
        typed_class: bool,
    ) {
        let s = u.src;
        let mut bindings = BTreeMap::new();
        let mut shadows = BTreeMap::<&str, usize>::new();
        let mut payloads = BTreeMap::new();
        let mut duplicate_parameters = false;
        for p in field(m, "parameters").into_iter().flat_map(children) {
            let Some(name) = name(p, s) else { return };
            if let Some(binding) = payload::parameter(p, u) {
                payloads.insert(name, binding);
            }
            duplicate_parameters |= bindings
                .insert(
                    name,
                    field(p, "type").and_then(|t| u.resolve(t)).as_deref() == Some(PUBLISHER),
                )
                .is_some();
        }
        let mut calls = Vec::new();
        let mut stack = vec![body];
        while let Some(n) = stack.pop() {
            if is_type(n) {
                return;
            } // The local type can shadow a package-level event.
            if matches!(n.kind(), "class_body" | "lambda_expression") {
                continue;
            } // not executed at the call's lexical site.
              // Over-approximate lexical shadows rather than assigning a call to a field by spelling.
            if matches!(
                n.kind(),
                "variable_declarator"
                    | "catch_formal_parameter"
                    | "enhanced_for_statement"
                    | "resource"
                    | "type_pattern"
                    | "instanceof_expression"
                    | "record_pattern_component"
            ) {
                if let Some(v) = name(n, s) {
                    *shadows.entry(v).or_default() += 1;
                } else if n.kind().contains("pattern") {
                    return;
                }
            }
            if n.kind() == "method_invocation" && name(n, s) == Some("publishEvent") {
                calls.push(n)
            }
            stack.extend(children(n));
        }
        let locals: Vec<_> = children(body)
            .filter_map(|n| {
                payload::local(n, u).map(|(name, binding)| (name, binding, n.end_byte()))
            })
            .collect();
        for call in calls {
            let Some(recv) = field(call, "object") else {
                continue;
            };
            let valid = match recv.kind() {
                "identifier" => {
                    let v = &s[recv.byte_range()];
                    !shadows.contains_key(v)
                        && bindings
                            .get(v)
                            .copied()
                            .unwrap_or_else(|| fields.contains(v))
                }
                "field_access" if field(recv, "object").is_some_and(|n| n.kind() == "this") => {
                    field(recv, "field").is_some_and(|n| fields.contains(&s[n.byte_range()]))
                }
                _ => false,
            };
            if !valid {
                continue;
            }
            let Some(arg) = field(call, "arguments").and_then(only) else {
                continue;
            };
            let p = call.start_position();
            let prefix = &s[call.start_byte() - p.column..call.start_byte()];
            let line = p.row as u32 + 1;
            let col = prefix.encode_utf16().count() as u32;
            let (event, typed) = if arg.kind() == "object_creation_expression" {
                if arg.child(0).is_none_or(|n| n.kind() != "new")
                    || children(arg).any(|n| n.kind() == "class_body")
                {
                    continue;
                }
                let Some(event) = field(arg, "type").and_then(|t| u.resolve(t)) else {
                    continue;
                };
                (event, None)
            } else if typed_class
                && !duplicate_parameters
                && arg.kind() == "identifier"
                && call
                    .parent()
                    .is_some_and(|p| p.kind() == "expression_statement" && p.parent() == Some(body))
            {
                let v = &s[arg.byte_range()];
                let from_parameter = payloads.get(v).filter(|_| !shadows.contains_key(v));
                let from_local = locals
                    .iter()
                    .find(|(name, _, end)| *name == v && *end <= call.start_byte())
                    .filter(|_| !bindings.contains_key(v) && shadows.get(v) == Some(&1))
                    .map(|(_, b, _)| b);
                let Some(binding) = from_parameter.or(from_local) else {
                    continue;
                };
                let raw_receiver = if recv.kind() == "identifier" {
                    Some(&s[recv.byte_range()])
                } else {
                    field(recv, "field").map(|n| &s[n.byte_range()])
                };
                let Some(raw_receiver) = raw_receiver else {
                    continue;
                };
                let receiver = if recv.kind() == "identifier" && bindings.contains_key(raw_receiver)
                {
                    payloads.get(raw_receiver)
                } else if !legacy::has(m, "static") {
                    typed_fields.get(raw_receiver).and_then(Option::as_ref)
                } else {
                    None
                };
                let Some(receiver) = receiver.filter(|r| r.event() == PUBLISHER) else {
                    continue;
                };
                let raw_name = format!("{raw_receiver}.publishEvent");
                if file
                    .references
                    .iter()
                    .filter(|r| {
                        r.from_node_id == member.id
                            && r.reference_kind == "calls"
                            && r.reference_name == raw_name
                            && r.line == line
                            && r.column == col
                            && r.scip_symbol.is_none()
                    })
                    .count()
                    != 1
                {
                    continue;
                }
                (
                    binding.event().to_owned(),
                    Some(binding.with_receiver(receiver)),
                )
            } else {
                continue;
            };
            self.publications
                .push((event, member.clone(), line, col, typed));
        }
    }

    pub(crate) fn apply(
        self,
        files: &mut [GraphFile],
        covered: &BTreeSet<&str>,
        omissions: &crate::corpus::JavaOmissions,
        scopes: (&BTreeMap<String, String>, &BTreeSet<String>),
    ) -> BTreeMap<String, Vec<Edge>> {
        let unique = |t: &str| self.definitions.get(t) == Some(&1);
        let mut out = self.mvc.apply(files, covered, &self.definitions);
        let mut seen = BTreeSet::new();
        let mut sites = self.publications;
        sites.sort_by(|a, b| (&a.1.path, a.2, a.3).cmp(&(&b.1.path, b.2, b.3)));
        for (event, src, line, col, typed) in sites {
            if self.payload_types.record_event(&event)
                || !unique(&event)
                || !unique(&src.owner)
                || covered.contains(src.path.as_str())
            {
                continue;
            }
            let Some(targets) = self.listeners.get(&event).filter(|t| t.len() <= MAX_FANOUT) else {
                continue;
            };
            for (target, is_legacy, target_binding) in targets {
                if typed.as_ref().is_some_and(|binding| {
                    target_binding.as_ref().is_none_or(|target_binding| {
                        !self.payload_types.proves(
                            binding,
                            &src,
                            target,
                            target_binding,
                            covered,
                            omissions,
                            scopes,
                        )
                    })
                }) || (*is_legacy && self.shadowed_sdk)
                    || (*is_legacy
                        && !self.inheritance.proves(
                            &event,
                            &src,
                            target,
                            &self.definitions,
                            covered,
                        ))
                    || !unique(&target.owner)
                    || target.id == src.id
                    || covered.contains(target.path.as_str())
                    || !seen.insert((src.id.clone(), target.id.clone()))
                {
                    continue;
                }
                let at = format!("{}:{line}", src.path);
                let mut edge = Edge {
                    source: src.id.clone(),
                    target: target.id.clone(),
                    kind: "calls".into(),
                    line: Some(line),
                    column: Some(col),
                    provenance: "heuristic".into(),
                    metadata: serde_json::json!({"synthesizedBy":"spring-event","via":event.rsplit('.').next(),"eventType":event,"registeredAt":at,"dispatchAt":at,"listenerContract":if *is_legacy{"ApplicationListener<ApplicationEvent subtype>"}else{"annotated-payload"},"registrationVerified":false,"deliveryVerified":false}),
                };
                if let Some(binding) = &typed {
                    edge.metadata["payloadEvidence"] = binding.form.label().into();
                }
                out.entry(src.path.clone()).or_default().push(edge);
            }
        }
        out
    }
}
fn legacy_event(c: Node, u: &Unit) -> Option<String> {
    let list = field(c, "interfaces").and_then(only)?;
    let mut result = None;
    for g in children(list).filter(|n| n.kind() == "generic_type") {
        let mut it = children(g);
        if u.resolve(it.next()?).as_deref() != Some(INTERFACE) {
            continue;
        }
        let t = u.resolve(only(it.next()?)?)?;
        if it.next().is_some() || result.replace(t).is_some() {
            return None;
        }
    }
    result
}
fn annotation_event(m: Node, u: &Unit) -> Option<String> {
    let params = field(m, "parameters")?;
    let param = only(params)
        .filter(|p| p.kind() == "formal_parameter")
        .and_then(|p| field(p, "type"))
        .and_then(|t| u.resolve(t));
    let modifiers = children(m).find(|n| n.kind() == "modifiers")?;
    let mut result = None;
    for a in children(modifiers).filter(|n| matches!(n.kind(), "annotation" | "marker_annotation"))
    {
        if !matches!(
            field(a, "name").and_then(|n| u.resolve(n)).as_deref(),
            Some(ANNOTATION | TRANSACTIONAL)
        ) {
            continue;
        }
        let event = if let Some(args) = field(a, "arguments") {
            let v = only(args)?;
            let lit = match v.kind() {
                "class_literal" => v,
                "element_value_pair"
                    if field(v, "key")
                        .is_some_and(|k| matches!(&u.src[k.byte_range()], "classes" | "value")) =>
                {
                    field(v, "value").filter(|n| n.kind() == "class_literal")?
                }
                _ => return None,
            };
            let e = u.resolve(only(lit)?)?;
            if params.named_child_count() > 0 && param.as_deref() != Some(e.as_str()) {
                return None;
            }
            e
        } else {
            param.clone()?
        };
        if result.replace(event).is_some() {
            return None;
        }
    }
    result
}
