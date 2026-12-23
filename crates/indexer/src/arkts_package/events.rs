//! Same-source named ArkUI emitter-channel navigation. A possible subscription
//! is not a call to the subscriber, nor a runtime delivery witness.
use super::{
    arity, at, children, class, contains, declaration, field, one, ordinary_method, text, tok,
    visible, Facts,
};
use crate::es_modules::Modules;
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

const PROVIDER: &str = "@ohos.events.emitter";
const MAX_BYTES: usize = 256 * 1024;
const MAX_SITES: usize = 256;

pub(super) struct Observation {
    provider: String,
    constant: String,
    wrapper: String,
    caller: String,
    emission: bool,
    site: (u32, u32),
}
fn default_import<'s>(root: Node<'_>, s: &'s str) -> Option<(&'s str, usize)> {
    let n = one(children(root).filter(|n| {
        n.kind() == "import_statement"
            && field(*n, "source", s)
                .is_some_and(|p| p == "'@ohos.events.emitter'" || p == "\"@ohos.events.emitter\"")
    }))?;
    let clause = one(children(n).filter(|n| n.kind() == "import_clause"))?;
    let local = one(children(clause))?;
    (local.kind() == "identifier" && !tok(n, "type")).then(|| (text(local, s), local.id()))
}
fn written(n: Node<'_>) -> bool {
    let mut at = n.parent();
    while let Some(p) = at {
        if matches!(
            p.kind(),
            "statement_block" | "method_definition" | "function_declaration"
        ) {
            break;
        }
        if (matches!(
            p.kind(),
            "assignment_expression" | "augmented_assignment_expression" | "update_expression"
        ) && p
            .child_by_field_name("left")
            .or_else(|| p.child_by_field_name("argument"))
            .is_some_and(|x| contains(x, n)))
            || p.kind() == "unary_expression" && tok(p, "delete")
        {
            return true;
        }
        at = p.parent();
    }
    false
}
#[derive(Default)]
struct Uses<'s> {
    constant_veto: BTreeSet<&'s str>,
    wrapper_veto: BTreeSet<&'s str>,
    provider_calls: BTreeSet<usize>,
}
impl<'s> Uses<'s> {
    fn scan(
        root: Node<'_>,
        s: &'s str,
        provider: &str,
        import_id: usize,
        readonly_fields: &BTreeMap<&str, BTreeSet<&str>>,
    ) -> Option<Self> {
        let mut result = Self::default();
        let mut stack = vec![root];
        while let Some(n) = stack.pop() {
            if matches!(
                n.kind(),
                "identifier"
                    | "shorthand_property_identifier"
                    | "shorthand_property_identifier_pattern"
            ) {
                let name = text(n, s);
                let parent = n.parent()?;
                let member = parent.kind() == "member_expression"
                    && parent.child_by_field_name("object") == Some(n);
                let constructor = parent.kind() == "new_expression"
                    && parent.child_by_field_name("constructor") == Some(n);
                let declaration = parent.kind() == "class_declaration"
                    && parent.child_by_field_name("name") == Some(n);
                if name == provider && n.id() != import_id {
                    let direct =
                        member && matches!(field(parent, "property", s), Some("emit" | "on"));
                    let Some(call) = parent.parent().filter(|p| {
                        direct
                            && p.kind() == "call_expression"
                            && p.child_by_field_name("function") == Some(parent)
                            && !tok(*p, "?.")
                            && !tok(parent, "?.")
                    }) else {
                        return None;
                    };
                    result.provider_calls.insert(call.id());
                    if result.provider_calls.len() > MAX_SITES {
                        return None;
                    }
                }
                let constructor_value = member
                    && field(parent, "property", s).is_some_and(|p| {
                        readonly_fields
                            .get(name)
                            .is_some_and(|fields| fields.contains(p))
                    })
                    && !written(parent)
                    && parent.parent().is_some_and(|args| {
                        args.kind() == "arguments"
                            && one(children(args)) == Some(parent)
                            && args.parent().is_some_and(|p| {
                                p.kind() == "new_expression"
                                    && p.child_by_field_name("arguments") == Some(args)
                            })
                    });
                if !declaration && !constructor_value {
                    result.constant_veto.insert(name);
                }
                if !declaration && !constructor {
                    result.wrapper_veto.insert(name);
                }
            }
            stack.extend(children(n));
        }
        Some(result)
    }
}
fn number_type(n: Node<'_>, s: &str) -> bool {
    n.child_by_field_name("type")
        .and_then(|n| one(children(n)))
        .is_some_and(|t| t.kind() == "predefined_type" && text(t, s) == "number")
}
fn numeric(n: Node<'_>, s: &str) -> bool {
    n.kind() == "number"
        && text(n, s).bytes().all(|b| b.is_ascii_digit())
        && text(n, s).parse::<u32>().is_ok()
}
fn literal_readonly_fields<'s>(c: Node<'_>, s: &'s str) -> Option<BTreeSet<&'s str>> {
    let mut names = BTreeSet::new();
    if !children(c.child_by_field_name("body")?).all(|n| {
        n.kind() == "public_field_definition"
            && tok(n, "static")
            && tok(n, "readonly")
            && visible(n, s)
            && number_type(n, s)
            && n.child_by_field_name("value")
                .is_some_and(|v| numeric(v, s))
            && field(n, "name", s).is_some_and(|k| names.insert(k))
    }) {
        return None;
    }
    Some(names)
}
fn constant<'a>(
    classes: &BTreeMap<&str, Node<'_>>,
    facts: &Facts<'a>,
    n: Node<'_>,
    s: &str,
    uses: &Uses<'_>,
) -> Option<String> {
    if n.kind() != "member_expression" || tok(n, "?.") {
        return None;
    }
    let owner = n.child_by_field_name("object")?;
    let member = n.child_by_field_name("property")?;
    if owner.kind() != "identifier" || member.kind() != "property_identifier" {
        return None;
    }
    let owner = text(owner, s);
    let member = text(member, s);
    if uses.constant_veto.contains(owner) {
        return None;
    }
    let c = *classes.get(owner)?;
    if !literal_readonly_fields(c, s)?.contains(member) {
        return None;
    }
    let b = c.child_by_field_name("body")?;
    let d = one(children(b).filter(|n| field(*n, "name", s) == Some(member)))?;
    if d.kind() != "public_field_definition"
        || !tok(d, "static")
        || !tok(d, "readonly")
        || !visible(d, s)
        || !number_type(d, s)
        || !numeric(d.child_by_field_name("value")?, s)
    {
        return None;
    }
    let k = facts.node("property", d, s, member)?;
    (k.qualified_name == format!("{owner}::{member}")).then(|| k.id.clone())
}
fn wrapper<'a>(
    classes: &BTreeMap<&str, Node<'_>>,
    facts: &Facts<'a>,
    name: &str,
    s: &str,
    uses: &Uses<'_>,
) -> Option<String> {
    if uses.wrapper_veto.contains(name) {
        return None;
    }
    let c = *classes.get(name)?;
    let mut fields = children(c.child_by_field_name("body")?);
    let property = fields.next()?;
    let ctor = fields.next()?;
    if fields.next().is_some()
        || property.kind() != "public_field_definition"
        || field(property, "name", s) != Some("eventId")
        || !number_type(property, s)
        || tok(property, "static")
        || !visible(property, s)
        || property.child_by_field_name("value").is_some()
        || !ordinary_method(ctor)
        || !visible(ctor, s)
        || field(ctor, "name", s) != Some("constructor")
        || arity(ctor, s) != Some(1)
    {
        return None;
    }
    let param = one(children(ctor.child_by_field_name("parameters")?))?;
    if !number_type(param, s) {
        return None;
    }
    let binding = field(param, "pattern", s)?;
    let stmt = one(children(ctor.child_by_field_name("body")?))?;
    let assignment = one(children(stmt))?;
    if stmt.kind() != "expression_statement"
        || assignment.kind() != "assignment_expression"
        || !tok(assignment, "=")
    {
        return None;
    }
    let left = assignment.child_by_field_name("left")?;
    let right = assignment.child_by_field_name("right")?;
    if left.kind() != "member_expression"
        || left.child_by_field_name("object")?.kind() != "this"
        || field(left, "property", s) != Some("eventId")
        || right.kind() != "identifier"
        || text(right, s) != binding
    {
        return None;
    }
    Some(facts.node("class", c, s, name)?.id.clone())
}
struct Site<'s, 't> {
    wrapper: &'s str,
    constant: Node<'t>,
    call: Node<'t>,
    method: &'s str,
    local: &'s str,
}
fn site<'s, 't>(m: Node<'t>, s: &'s str, provider: &str) -> Option<Site<'s, 't>> {
    if !ordinary_method(m) {
        return None;
    }
    let mut statements = children(m.child_by_field_name("body")?);
    let first = statements.next()?;
    let second = statements.next()?;
    if statements.next().is_some()
        || first.kind() != "lexical_declaration"
        || second.kind() != "expression_statement"
    {
        return None;
    }
    let d = one(children(first))?;
    if d.kind() != "variable_declarator" || d.child_by_field_name("name")?.kind() != "identifier" {
        return None;
    }
    let local = field(d, "name", s)?;
    let ty = one(children(d.child_by_field_name("type")?))?;
    let v = d.child_by_field_name("value")?;
    let ctor = v.child_by_field_name("constructor")?;
    if ty.kind() != "type_identifier"
        || v.kind() != "new_expression"
        || ctor.kind() != "identifier"
        || v.child_by_field_name("type_arguments").is_some()
        || text(ty, s) != text(ctor, s)
    {
        return None;
    }
    let constant = one(children(v.child_by_field_name("arguments")?))?;
    let call = one(children(second))?;
    if call.kind() != "call_expression"
        || tok(call, "?.")
        || call.child_by_field_name("type_arguments").is_some()
    {
        return None;
    }
    let f = call.child_by_field_name("function")?;
    let object = f.child_by_field_name("object")?;
    let method = f.child_by_field_name("property")?;
    if f.kind() != "member_expression"
        || tok(f, "?.")
        || object.kind() != "identifier"
        || text(object, s) != provider
        || method.kind() != "property_identifier"
    {
        return None;
    }
    let method = text(method, s);
    let mut args = children(call.child_by_field_name("arguments")?);
    let first = args.next()?;
    if first.kind() != "identifier" || text(first, s) != local {
        return None;
    }
    match method {
        "emit" if args.next().is_none() => (),
        "on" if args
            .next()
            .is_some_and(|n| matches!(n.kind(), "arrow_function" | "function_expression"))
            && args.next().is_none() =>
        {
            ()
        }
        _ => return None,
    }
    Some(Site {
        wrapper: text(ty, s),
        constant,
        call,
        method,
        local,
    })
}
pub(super) fn scan(
    f: &GraphFile,
    s: &str,
    root: Node<'_>,
    facts: &Facts<'_>,
    occurrences: &BTreeMap<&str, usize>,
) -> Vec<Observation> {
    if f.language != "arkts" || s.len() > MAX_BYTES || !s.contains(PROVIDER) {
        return Vec::new();
    }
    let Some((provider, import_id)) = default_import(root, s) else {
        return Vec::new();
    };
    if occurrences.contains_key(provider) {
        return Vec::new();
    }
    let mut classes = BTreeMap::new();
    for c in children(root).map(declaration).filter(|n| class(*n)) {
        let Some(n) = field(c, "name", s) else {
            continue;
        };
        if occurrences.get(n) == Some(&1) && facts.node("class", c, s, n).is_some() {
            classes.insert(n, c);
        }
    }
    let literal_fields = classes
        .iter()
        .filter_map(|(&name, &c)| literal_readonly_fields(c, s).map(|fields| (name, fields)))
        .collect();
    let Some(uses) = Uses::scan(root, s, provider, import_id, &literal_fields) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut accounted = BTreeSet::new();
    for (&name, &c) in &classes {
        let Some(body) = c.child_by_field_name("body") else {
            continue;
        };
        let members: Vec<_> = children(body).collect();
        let mut counts = BTreeMap::<&str, usize>::new();
        for m in &members {
            if let Some(n) = field(*m, "name", s) {
                *counts.entry(n).or_default() += 1;
            }
        }
        for m in members.iter().copied() {
            let Some(site) = site(m, s, provider) else {
                continue;
            };
            let Some(method) = field(m, "name", s) else {
                continue;
            };
            if method == "constructor" || counts.get(method) != Some(&1) || arity(m, s).is_none() {
                continue;
            }
            let Some(owner) = site
                .constant
                .child_by_field_name("object")
                .map(|n| text(n, s))
            else {
                continue;
            };
            if [provider, site.wrapper, owner].contains(&site.local)
                || children(m.child_by_field_name("parameters").unwrap()).any(|p| {
                    field(p, "pattern", s)
                        .is_some_and(|n| [provider, site.wrapper, owner, site.local].contains(&n))
                })
            {
                continue;
            }
            let Some(const_id) = constant(&classes, facts, site.constant, s, &uses) else {
                continue;
            };
            let Some(wrapper_id) = wrapper(&classes, facts, site.wrapper, s, &uses) else {
                continue;
            };
            let Some(caller) = facts
                .node("method", m, s, method)
                .filter(|n| n.qualified_name == format!("{name}::{method}"))
            else {
                continue;
            };
            let raw_name = format!("{provider}.{}", site.method);
            if facts
                .reference(site.call, s, "calls", &raw_name)
                .is_none_or(|(_, r)| r.from_node_id != caller.id)
            {
                continue;
            }
            if out.len() >= MAX_SITES {
                return Vec::new();
            }
            accounted.insert(site.call.id());
            out.push(Observation {
                provider: provider.into(),
                constant: const_id,
                wrapper: wrapper_id,
                caller: caller.id.clone(),
                emission: site.method == "emit",
                site: at(site.call, s),
            });
        }
    }
    if accounted != uses.provider_calls {
        return Vec::new();
    }
    out
}
pub(super) fn apply(
    files: BTreeMap<String, Vec<Observation>>,
    covered: &BTreeSet<&str>,
    modules: &Modules,
    out: &mut BTreeMap<String, Vec<Edge>>,
) {
    for (path, observations) in files {
        if covered.contains(path.as_str()) {
            continue;
        }
        let Some(module) = modules.0.get(&path) else {
            continue;
        };
        let mut groups = BTreeMap::<(&str, &str, &str), Vec<&Observation>>::new();
        for o in &observations {
            if module
                .binding(&o.provider, true)
                .is_some_and(|b| b.module == PROVIDER && b.name == "default")
            {
                groups
                    .entry((&o.provider, &o.constant, &o.wrapper))
                    .or_default()
                    .push(o);
            }
        }
        for (_, v) in groups {
            let Some(publish) = one(v.iter().copied().filter(|o| o.emission)) else {
                continue;
            };
            let Some(subscribe) = one(v.iter().copied().filter(|o| !o.emission)) else {
                continue;
            };
            if publish.caller == subscribe.caller {
                continue;
            }
            out.entry(path.clone()).or_default().push(Edge{
                source:publish.caller.clone(),target:subscribe.caller.clone(),kind:"possible_event_subscription".into(),
                line:Some(publish.site.0),column:Some(publish.site.1),provenance:"heuristic".into(),
                metadata:serde_json::json!({"basis":"arkui-emitter","synthesizedBy":"arkui-emitter",
                    "channelDeclaration":publish.constant,"provider":PROVIDER,"deliveryVerified":false,
                    "runtimeVerified":false,"subscriptionAt":{"line":subscribe.site.0,"column":subscribe.site.1}})
            });
        }
    }
}
