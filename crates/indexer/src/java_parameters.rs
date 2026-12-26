//! Bounded Java calls through explicitly typed parameters and fields.
//! A supported interface contributes only its own declared instance members.
//! Existing field-backed Lombok projections are navigation evidence, not
//! proof of annotation processing or concrete virtual dispatch.
use cg_core::{Edge, GraphFile, Node};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node as Ast, Parser};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ty {
    Void,
    Bool,
    String,
}
impl Ty {
    fn parse(n: Ast<'_>, src: &str) -> Option<Self> {
        match (n.kind(), text(n, src)) {
            ("void_type", "void") => Some(Self::Void),
            ("boolean_type", "boolean") => Some(Self::Bool),
            ("type_identifier", "String") => Some(Self::String),
            _ => None,
        }
    }
    fn spelling(self) -> &'static str {
        match self {
            Self::Void => "void",
            Self::Bool => "boolean",
            Self::String => "String",
        }
    }
}
#[derive(Clone)]
struct Member {
    id: String,
    arg: Option<Ty>,
    ret: Ty,
    projected: bool,
}
struct Provider {
    file: String,
    class: String,
    kind: &'static str,
    strict_source: bool,
    members: BTreeMap<String, Vec<Member>>,
}
#[derive(Clone)]
struct FieldOrigin {
    field_id: String,
    constructor_id: String,
}
#[derive(Clone)]
struct Receiver<'s> {
    name: &'s str,
    ty: TypeSyntax<'s>,
    field: Option<FieldOrigin>,
}
#[derive(Clone)]
struct TypeSyntax<'s> {
    spelling: &'s str,
    segments: Vec<(&'s str, u32, u32)>,
}
#[derive(Clone)]
enum TypeAuthority {
    Imported,
    Qualified { prefix_competitors: Vec<String> },
}
struct Site {
    file: String,
    owner: String,
    origin: String,
    field: Option<FieldOrigin>,
    authority: TypeAuthority,
    target: String,
    local_key: String,
    name: String,
    arg: Option<Ty>,
    ret: Option<Ty>,
    line: u32,
    column: u32,
}
#[derive(Default)]
pub(super) struct Bridge {
    providers: BTreeMap<String, Vec<Provider>>,
    sites: Vec<Site>,
}
fn kids(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn only(n: Ast<'_>) -> Option<Ast<'_>> {
    let mut it = kids(n);
    let one = it.next()?;
    it.next().is_none().then_some(one)
}
fn text<'s>(n: Ast<'_>, src: &'s str) -> &'s str {
    &src[n.byte_range()]
}
fn field<'s>(n: Ast<'_>, name: &str, src: &'s str) -> Option<&'s str> {
    Some(text(n.child_by_field_name(name)?, src))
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
fn ident(s: &str) -> bool {
    crate::resolution::ident(s)
}
fn package(root: Ast<'_>, src: &str) -> Option<String> {
    let mut declarations = kids(root).filter(|n| n.kind() == "package_declaration");
    let part = only(declarations.next()?)?;
    let name = text(part, src);
    (declarations.next().is_none() && name.split('.').all(ident)).then(|| name.into())
}
fn imports(root: Ast<'_>, src: &str) -> Option<BTreeMap<String, String>> {
    let mut result = BTreeMap::new();
    for n in kids(root).filter(|n| n.kind() == "import_declaration") {
        let q = only(n)?;
        if q.kind() != "scoped_identifier" || text(n, src).contains('*') {
            return None;
        }
        let name = text(q, src);
        // Reject static/wildcard imports, trivia inside the spelling, and
        // repeated bindings even when the repeated target is identical.
        let raw = text(n, src)
            .strip_prefix("import")?
            .trim()
            .strip_suffix(';')?
            .trim();
        if raw != name || !name.split('.').all(ident) {
            return None;
        }
        let (pkg, short) = name.rsplit_once('.')?;
        if result
            .insert(short.into(), format!("{pkg}::{short}"))
            .is_some()
        {
            return None;
        }
    }
    Some(result)
}
fn modifier<'s>(n: Ast<'_>, src: &'s str) -> Option<&'s str> {
    kids(n)
        .find(|n| n.kind() == "modifiers")
        .map(|m| text(m, src))
}
fn anchor<'a>(f: &'a GraphFile, n: Ast<'_>, src: &str, key: &str, kind: &str) -> Option<&'a Node> {
    let (line, column) = point(n, src);
    let mut candidates = f.nodes.iter().filter(|v| {
        v.kind == kind
            && v.qualified_name == key
            && v.start_line == line
            && v.start_column == column
            && v.end_line == n.end_position().row as u32 + 1
            && v.scip_symbol.is_none()
    });
    let target = candidates.next()?;
    (candidates.next().is_none() && f.nodes.iter().filter(|v| v.id == target.id).count() == 1)
        .then_some(target)
}
fn owned(f: &GraphFile, class: &str, member: &str) -> bool {
    f.edges
        .iter()
        .filter(|e| e.kind == "contains" && e.target == member)
        .count()
        == 1
        && f.edges
            .iter()
            .any(|e| e.kind == "contains" && e.source == class && e.target == member)
}
fn ordinary_member(
    f: &GraphFile,
    class: &Node,
    n: Ast<'_>,
    src: &str,
    interface: bool,
) -> Option<Member> {
    let mods = modifier(n, src);
    // Bodyless interface methods with only the exact public/abstract spellings
    // are implicitly public, even when the raw extractor records no visibility.
    let implicit_public = interface && matches!(mods, None | Some("abstract"));
    let body = n.child_by_field_name("body");
    if (if interface {
        !matches!(
            mods,
            None | Some("public" | "abstract" | "public abstract" | "abstract public")
        ) || body.is_some()
    } else {
        mods != Some("public") || body.is_none()
    }) || n.child_by_field_name("type_parameters").is_some()
        || n.child_by_field_name("dimensions").is_some()
        || kids(n).any(|c| c.kind() == "throws")
    {
        return None;
    }
    let ret = Ty::parse(n.child_by_field_name("type")?, src)?;
    let mut params = kids(n.child_by_field_name("parameters")?);
    let arg = if let Some(p) = params.next() {
        if params.next().is_some()
            || p.kind() != "formal_parameter"
            || kids(p).count() != 2
            || modifier(p, src).is_some()
        {
            return None;
        }
        Some(Ty::parse(p.child_by_field_name("type")?, src)?)
    } else {
        None
    };
    let name = field(n, "name", src)?;
    let key = format!("{}::{name}", class.qualified_name);
    let v = anchor(f, n, src, &key, "method")?;
    if (if implicit_public {
        !v.metadata["visibility"].is_null()
    } else {
        v.metadata["visibility"] != "public"
    }) || v.metadata["isStatic"] != false
        || v.metadata["model"].is_string()
        || !owned(f, &class.id, &v.id)
    {
        return None;
    }
    Some(Member {
        id: v.id.clone(),
        arg,
        ret,
        projected: false,
    })
}
fn projected_field(
    f: &GraphFile,
    class: &Node,
    n: Ast<'_>,
    src: &str,
) -> Option<Vec<(String, Member)>> {
    if modifier(n, src) != Some("private") || kids(n).count() != 3 {
        return None;
    }
    let ty = Ty::parse(n.child_by_field_name("type")?, src)?;
    if ty == Ty::Void {
        return None;
    }
    let decl = n.child_by_field_name("declarator")?;
    if decl.kind() != "variable_declarator" || kids(decl).count() != 1 {
        return None;
    }
    let name = field(decl, "name", src)?;
    if !ident(name)
        || !name.as_bytes().first()?.is_ascii_lowercase()
        || (ty == Ty::Bool && name.starts_with("is"))
    {
        return None;
    }
    let cap = format!("{}{}", name[..1].to_ascii_uppercase(), &name[1..]);
    let getter = format!("{}{}", if ty == Ty::Bool { "is" } else { "get" }, cap);
    let setter = format!("set{cap}");
    let (line, column) = point(decl, src);
    let mut members = Vec::new();
    for (m, arg, ret, sig) in [
        (
            getter.clone(),
            None,
            ty,
            format!("{} {getter}()", ty.spelling()),
        ),
        (
            setter.clone(),
            Some(ty),
            Ty::Void,
            format!("void {setter}({} {name})", ty.spelling()),
        ),
    ] {
        let key = format!("{}::{m}", class.qualified_name);
        let mut candidates = f
            .nodes
            .iter()
            .filter(|v| v.kind == "method" && v.qualified_name == key);
        let Some(v) = candidates.next() else { continue };
        if candidates.next().is_some()
            || v.start_line != line
            || v.start_column != column
            || v.metadata["model"] != "lombok-source-projection"
            || v.metadata["processorVerified"] != false
            || v.metadata["visibility"] != "public"
            || v.metadata["isStatic"] == true
            || v.scip_symbol.is_some()
            || v.signature.as_deref() != Some(sig.as_str())
            || !owned(f, &class.id, &v.id)
        {
            continue;
        }
        members.push((
            m,
            Member {
                id: v.id.clone(),
                arg,
                ret,
                projected: true,
            },
        ));
    }
    Some(members)
}
fn provider(
    f: &GraphFile,
    class: Ast<'_>,
    src: &str,
    key: &str,
    bindings: &BTreeMap<String, String>,
) -> Option<Provider> {
    let mods = modifier(class, src)?;
    let interface = class.kind() == "interface_declaration";
    let kind = if interface { "interface" } else { "class" };
    let strict_source = public_source(f, src, key);
    // The existing extractor, not this bridge, certifies annotation identity.
    let modeled = mods.split_whitespace().collect::<Vec<_>>() == ["@Data", "public"]
        && bindings.get("Data").is_some_and(|s| s == "lombok::Data");
    if if interface {
        mods != "public" || !strict_source
    } else {
        mods != "public" && mods != "public final" && !modeled
    } {
        return None;
    }
    let class_node = anchor(f, class, src, key, kind)?;
    let body = class.child_by_field_name("body")?;
    let mut members = BTreeMap::<String, Vec<Member>>::new();
    let mut declared = BTreeMap::<String, usize>::new();
    for n in kids(body) {
        match n.kind() {
            "method_declaration" => {
                let name = field(n, "name", src)?.to_owned();
                *declared.entry(name.clone()).or_default() += 1;
                if let Some(m) = ordinary_member(f, class_node, n, src, interface) {
                    members.entry(name).or_default().push(m);
                }
            }
            "field_declaration" if !interface => {
                if modeled {
                    for (name, m) in projected_field(f, class_node, n, src).unwrap_or_default() {
                        members.entry(name).or_default().push(m);
                    }
                }
            }
            // No nested types, inherited/initializer or unmodeled scope.
            _ => return None,
        }
    }
    members.retain(|name, ms| {
        let count = declared.get(name).copied().unwrap_or(0);
        ms.len() == 1 && count == if ms[0].projected { 0 } else { 1 }
    });
    Some(Provider {
        file: f.path.clone(),
        class: class_node.id.clone(),
        kind,
        strict_source,
        members,
    })
}
fn public_source(f: &GraphFile, src: &str, key: &str) -> bool {
    let Some((_, name)) = key.rsplit_once("::") else {
        return false;
    };
    !src.contains("\\u") && f.path.rsplit('/').next() == Some(format!("{name}.java").as_str())
}
impl<'s> TypeSyntax<'s> {
    fn parse(n: Ast<'_>, src: &'s str) -> Option<Self> {
        fn segments<'s>(
            n: Ast<'_>,
            src: &'s str,
            depth: usize,
            out: &mut Vec<(&'s str, u32, u32)>,
        ) -> Option<()> {
            if depth >= 8 {
                return None;
            }
            if n.kind() == "type_identifier" {
                let name = text(n, src);
                let mut bytes = name.bytes();
                if !bytes
                    .next()
                    .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_' || b == b'$')
                    || !bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'$')
                {
                    return None;
                }
                let (line, column) = point(n, src);
                out.push((name, line, column));
                return Some(());
            }
            if n.kind() != "scoped_type_identifier" {
                return None;
            }
            let mut parts = kids(n);
            let left = parts.next()?;
            let right = parts.next()?;
            if parts.next().is_some()
                || right.kind() != "type_identifier"
                || text(n, src) != format!("{}.{}", text(left, src), text(right, src))
            {
                return None;
            }
            segments(left, src, depth + 1, out)?;
            segments(right, src, depth + 1, out)
        }
        let spelling = text(n, src);
        if n.kind() == "type_identifier" {
            // Preserve the existing simple import profile exactly.
            let (line, column) = point(n, src);
            return Some(Self {
                spelling,
                segments: vec![(spelling, line, column)],
            });
        }
        if spelling.len() > 256 {
            return None;
        }
        let mut parts = Vec::new();
        segments(n, src, 0, &mut parts)?;
        if !(2..=8).contains(&parts.len()) {
            return None;
        }
        Some(Self {
            spelling,
            segments: parts,
        })
    }
    fn qualified(&self) -> bool {
        self.segments.len() > 1
    }
    fn leaf(&self) -> &'s str {
        self.segments.last().expect("nonempty type syntax").0
    }
    fn raw_segments(&self, f: &GraphFile, owner: &str) -> bool {
        self.segments.iter().all(|(name, line, column)| {
            f.references
                .iter()
                .filter(|r| {
                    r.from_node_id == owner
                        && r.reference_kind == "references"
                        && r.reference_name == *name
                        && r.line == *line
                        && r.column == *column
                        && r.scip_symbol.is_none()
                        && r.candidates.is_empty()
                        && r.source_file_path.as_deref().is_none_or(|p| p == f.path)
                })
                .count()
                == 1
        })
    }
}
fn type_binding(
    f: &GraphFile,
    src: &str,
    pkg: &str,
    key: &str,
    bindings: &BTreeMap<String, String>,
    receiver: &Receiver<'_>,
    owner: &Node,
) -> Option<(String, TypeAuthority)> {
    if !receiver.ty.qualified() {
        let target = bindings.get(receiver.ty.spelling)?;
        let import_name = target.replace("::", ".");
        if f.references
            .iter()
            .filter(|r| {
                r.reference_kind == "imports"
                    && r.reference_name == import_name
                    && r.scip_symbol.is_none()
            })
            .count()
            != 1
        {
            return None;
        }
        return Some((target.clone(), TypeAuthority::Imported));
    }
    if !public_source(f, src, key)
        || receiver.field.is_none() && !receiver.ty.raw_segments(f, &owner.id)
    {
        return None;
    }
    let parts: Vec<_> = receiver.ty.segments.iter().map(|s| s.0).collect();
    let first = *parts.first()?;
    if bindings.contains_key(first) {
        return None;
    }
    // A qualified type may begin with a visible type rather than a package.
    // Abstain on any indexed class competing at the first or intermediate
    // package prefix, without treating a same-leaf decoy as a prefix.
    let mut prefix_competitors = vec![
        format!("{pkg}::{first}"),
        format!("java.lang::{first}"),
        first.to_owned(),
        format!("::{first}"),
    ];
    for i in 1..parts.len() - 1 {
        prefix_competitors.push(format!("{}::{}", parts[..i].join("."), parts[i]));
    }
    let target = format!(
        "{}::{}",
        parts[..parts.len() - 1].join("."),
        receiver.ty.leaf()
    );
    Some((target, TypeAuthority::Qualified { prefix_competitors }))
}
fn parameter<'s>(params: Ast<'_>, src: &'s str) -> Option<Receiver<'s>> {
    formal_parameter(only(params)?, src)
}
fn formal_parameter<'s>(param: Ast<'_>, src: &'s str) -> Option<Receiver<'s>> {
    if param.kind() != "formal_parameter" || kids(param).count() != 2 {
        return None;
    }
    let ty = TypeSyntax::parse(param.child_by_field_name("type")?, src)?;
    Some(Receiver {
        name: field(param, "name", src)?,
        ty,
        field: None,
    })
}
fn this_field(n: Ast<'_>, src: &str, name: &str) -> bool {
    n.kind() == "field_access"
        && kids(n).count() == 2
        && n.child_by_field_name("object")
            .is_some_and(|o| o.kind() == "this")
        && n.child_by_field_name("field")
            .is_some_and(|f| f.kind() == "identifier" && text(f, src) == name)
}
fn declared_field<'s>(
    f: &GraphFile,
    class: &Node,
    declaration: Ast<'_>,
    src: &'s str,
    key: &str,
) -> Option<(&'s str, TypeSyntax<'s>, String)> {
    if modifier(declaration, src)? != "private final" {
        return None;
    }
    let ty = TypeSyntax::parse(declaration.child_by_field_name("type")?, src)?;
    let type_name = ty.spelling;
    let mut declarators = kids(declaration).filter(|n| n.kind() == "variable_declarator");
    let declarator = declarators.next()?;
    if declarators.next().is_some()
        || kids(declarator).count() != 1
        || declarator.child_by_field_name("value").is_some()
        || declarator.child_by_field_name("dimensions").is_some()
    {
        return None;
    }
    let name = field(declarator, "name", src)?;
    if !ident(name) || !ty.qualified() && !ident(type_name) {
        return None;
    }
    let node = anchor(f, declarator, src, &format!("{key}::{name}"), "field")?;
    if !owned(f, &class.id, &node.id)
        || node.signature.as_deref() != Some(format!("{type_name} {name}").as_str())
        || node.metadata["visibility"] != "private"
        || node.metadata["isStatic"] != false
    {
        return None;
    }
    Some((name, ty, node.id.clone()))
}
fn constructor_fields<'s>(
    f: &GraphFile,
    class: &Node,
    body: Ast<'_>,
    src: &'s str,
    key: &str,
) -> Option<BTreeMap<&'s str, Receiver<'s>>> {
    const MAX_FIELDS: usize = 16;
    let mut fields = BTreeMap::new();
    for declaration in kids(body).filter(|n| n.kind() == "field_declaration") {
        let (name, ty, field_id) = declared_field(f, class, declaration, src, key)?;
        if fields.len() == MAX_FIELDS || fields.insert(name, (ty, field_id)).is_some() {
            return None;
        }
    }
    if fields.is_empty() {
        return None;
    }
    let mut constructors = kids(body).filter(|n| n.kind() == "constructor_declaration");
    let ctor = constructors.next()?;
    let (_, class_name) = key.rsplit_once("::")?;
    if constructors.next().is_some()
        || modifier(ctor, src)? != "public"
        || field(ctor, "name", src)? != class_name
        || kids(ctor).any(|n| {
            !matches!(
                n.kind(),
                "modifiers" | "identifier" | "formal_parameters" | "constructor_body"
            )
        })
    {
        return None;
    }
    let constructor = anchor(f, ctor, src, &format!("{key}::{class_name}"), "method")?;
    if !owned(f, &class.id, &constructor.id) {
        return None;
    }
    let mut params = BTreeMap::new();
    for param in kids(ctor.child_by_field_name("parameters")?) {
        let param = formal_parameter(param, src)?;
        if params.len() == MAX_FIELDS || params.insert(param.name, param.ty).is_some() {
            return None;
        }
    }
    if params.len() != fields.len() {
        return None;
    }
    // Consume every field and constructor parameter exactly once by name, not
    // declaration or statement position. No initialization behavior is inferred.
    let mut receivers = BTreeMap::new();
    for statement in kids(ctor.child_by_field_name("body")?) {
        if statement.kind() != "expression_statement" {
            return None;
        }
        let assignment = only(statement)?;
        if assignment.kind() != "assignment_expression"
            || field(assignment, "operator", src)? != "="
        {
            return None;
        }
        let left = assignment.child_by_field_name("left")?;
        let name = field(left, "field", src)?;
        if !this_field(left, src, name) {
            return None;
        }
        let right = assignment.child_by_field_name("right")?;
        if right.kind() != "identifier" {
            return None;
        }
        let (ty, field_id) = fields.remove(name)?;
        let param = params.remove(text(right, src))?;
        if param.spelling != ty.spelling
            || ty.qualified()
                && (!ty.raw_segments(f, &field_id) || !param.raw_segments(f, &constructor.id))
        {
            return None;
        }
        receivers.insert(
            name,
            Receiver {
                name,
                ty,
                field: Some(FieldOrigin {
                    field_id,
                    constructor_id: constructor.id.clone(),
                }),
            },
        );
    }
    (fields.is_empty() && params.is_empty()).then_some(receivers)
}
enum ReceiverSet<'a, 's> {
    Parameter(Receiver<'s>),
    Fields(&'a BTreeMap<&'s str, Receiver<'s>>),
}
impl<'a, 's> ReceiverSet<'a, 's> {
    fn choose(&self, object: Ast<'_>, src: &str) -> Option<&Receiver<'s>> {
        match self {
            Self::Parameter(param) => {
                (object.kind() == "identifier" && text(object, src) == param.name).then_some(param)
            }
            Self::Fields(fields) => {
                if object.kind() == "identifier" {
                    fields.get(text(object, src))
                } else {
                    let name = field(object, "field", src)?;
                    if !this_field(object, src, name) {
                        return None;
                    }
                    fields.get(name)
                }
            }
        }
    }
}
fn exact_caller_visibility(node: &Node, modifiers: Option<&str>) -> bool {
    match modifiers {
        Some("public") => node.metadata["visibility"] == "public",
        None => node.metadata["visibility"].is_null(),
        _ => false,
    }
}
struct CallerScope<'a> {
    pkg: &'a str,
    key: &'a str,
    bindings: &'a BTreeMap<String, String>,
    restricted: bool,
}
fn sites(
    f: &GraphFile,
    class: Ast<'_>,
    src: &str,
    pkg: &str,
    key: &str,
    bindings: &BTreeMap<String, String>,
) -> Vec<Site> {
    let class_modifiers = modifier(class, src);
    let restricted_class = class_modifiers.is_none();
    if !matches!(class_modifiers, None | Some("public")) {
        return Vec::new();
    }
    let Some(body) = class.child_by_field_name("body") else {
        return Vec::new();
    };
    let Some(class_node) = anchor(f, class, src, key, "class") else {
        return Vec::new();
    };
    let params_only =
        kids(body).all(|n| matches!(n.kind(), "field_declaration" | "method_declaration"));
    let field_receivers = if !params_only
        && !restricted_class
        && public_source(f, src, key)
        && kids(body).all(|n| {
            matches!(
                n.kind(),
                "field_declaration" | "method_declaration" | "constructor_declaration"
            )
        }) {
        constructor_fields(f, class_node, body, src, key)
    } else {
        None
    };
    let methods = || kids(body).filter(|n| n.kind() == "method_declaration");
    // Only the newly admitted caller profile needs a no-overload census.
    let mut method_names = BTreeMap::new();
    if restricted_class || methods().any(|m| modifier(m, src).is_none()) {
        for method in methods() {
            if let Some(name) = field(method, "name", src) {
                *method_names.entry(name).or_insert(0usize) += 1;
            }
        }
    }
    let mut result = Vec::new();
    for method in methods() {
        let Some(params) = method.child_by_field_name("parameters") else {
            continue;
        };
        let receivers = if params_only {
            parameter(params, src).map(ReceiverSet::Parameter)
        } else if kids(params).next().is_none() {
            field_receivers.as_ref().map(ReceiverSet::Fields)
        } else {
            None
        };
        let Some(receivers) = receivers else { continue };
        let method_modifiers = modifier(method, src);
        let restricted = restricted_class || method_modifiers.is_none();
        if restricted
            && (!public_source(f, src, key)
                || !matches!(&receivers, ReceiverSet::Parameter(r)
                    if !r.ty.qualified() && ident(r.ty.spelling) && ident(r.name))
                || !exact_caller_visibility(class_node, class_modifiers)
                || !class_node.metadata["isStatic"].is_null()
                || !class_node.metadata["model"].is_null()
                || field(method, "name", src)
                    .and_then(|name| method_names.get(name))
                    != Some(&1))
        {
            continue;
        }
        let scope = CallerScope {
            pkg,
            key,
            bindings,
            restricted,
        };
        let Some(collect) = method_sites(f, method, src, scope, receivers) else {
            continue;
        };
        if collect
            .iter()
            .all(|site| owned(f, &class_node.id, &site.owner))
        {
            result.extend(collect);
        }
    }
    result
}
fn method_sites(
    f: &GraphFile,
    method: Ast<'_>,
    src: &str,
    scope: CallerScope<'_>,
    receivers: ReceiverSet<'_, '_>,
) -> Option<Vec<Site>> {
    let CallerScope {
        pkg,
        key,
        bindings,
        restricted,
    } = scope;
    let method_modifiers = modifier(method, src);
    if !(method_modifiers == Some("public") || restricted && method_modifiers.is_none())
        || method.child_by_field_name("type_parameters").is_some()
        || method.child_by_field_name("dimensions").is_some()
    {
        return None;
    }
    let name = field(method, "name", src)?;
    let owner = anchor(f, method, src, &format!("{key}::{name}"), "method")?;
    if restricted
        && (!exact_caller_visibility(owner, method_modifiers)
            || owner.metadata["isStatic"] != false
            || !owner.metadata["model"].is_null()
            || !matches!(&receivers, ReceiverSet::Parameter(r)
                if r.ty.raw_segments(f, &owner.id))
            || kids(method).any(|n| n.kind() == "throws"))
    {
        return None;
    }
    let ret = Ty::parse(method.child_by_field_name("type")?, src)?;
    let body = method.child_by_field_name("body")?;
    let stmts: Vec<_> = kids(body).collect();
    if stmts.is_empty()
        || stmts.len() > 32
        || (ret != Ty::Void && stmts.last()?.kind() != "return_statement")
    {
        return None;
    }
    let mut result = Vec::new();
    for (i, stmt) in stmts.iter().enumerate() {
        let returned = match stmt.kind() {
            "expression_statement" => None,
            "return_statement" if i + 1 == stmts.len() && ret != Ty::Void => Some(ret),
            _ => return None,
        };
        let call = only(*stmt)?;
        if call.kind() != "method_invocation"
            || call.child_by_field_name("type_arguments").is_some()
        {
            return None;
        }
        let object = call.child_by_field_name("object")?;
        let receiver = receivers.choose(object, src)?;
        let (target, authority) = type_binding(f, src, pkg, key, bindings, receiver, owner)?;
        let member = field(call, "name", src)?;
        let mut args = kids(call.child_by_field_name("arguments")?);
        let arg = if let Some(a) = args.next() {
            if args.next().is_some() || !matches!(text(a, src), "true" | "false") {
                return None;
            }
            Some(Ty::Bool)
        } else {
            None
        };
        let (line, column) = point(call, src);
        let reference_name = format!("{}.{member}", receiver.name);
        let mut refs = f.references.iter().filter(|r| {
            r.from_node_id == owner.id
                && r.reference_kind == "calls"
                && r.reference_name == reference_name
                && r.line == line
                && r.column == column
                && r.scip_symbol.is_none()
        });
        refs.next()?;
        if refs.next().is_some() {
            return None;
        }
        result.push(Site {
            file: f.path.clone(),
            owner: owner.id.clone(),
            origin: key.into(),
            field: receiver.field.clone(),
            authority: authority.clone(),
            target: target.clone(),
            local_key: format!("{pkg}::{}", receiver.ty.leaf()),
            name: member.into(),
            arg,
            ret: returned,
            line,
            column,
        });
    }
    Some(result)
}
impl Bridge {
    pub fn scan(&mut self, f: &GraphFile, src: &str) {
        let mut parser = Parser::new();
        let Some(lang) = cg_kernel::grammar_for("java") else {
            return;
        };
        if parser.set_language(&lang).is_err() {
            return;
        }
        let Some(tree) = parser.parse(src, None) else {
            return;
        };
        let root = tree.root_node();
        if root.has_error() {
            return;
        }
        let Some(pkg) = package(root, src) else {
            return;
        };
        let Some(bindings) = imports(root, src) else {
            return;
        };
        let mut classes = kids(root)
            .filter(|n| matches!(n.kind(), "class_declaration" | "interface_declaration"));
        let Some(class) = classes.next() else { return };
        let interface = class.kind() == "interface_declaration";
        let body_kind = if interface {
            "interface_body"
        } else {
            "class_body"
        };
        if classes.next().is_some()
            || kids(root).any(|n| {
                !matches!(
                    n.kind(),
                    "class_declaration"
                        | "interface_declaration"
                        | "import_declaration"
                        | "package_declaration"
                )
            })
            || kids(class)
                .any(|n| !matches!(n.kind(), "modifiers" | "identifier") && n.kind() != body_kind)
        {
            return;
        }
        let Some(name) = field(class, "name", src) else {
            return;
        };
        let key = format!("{pkg}::{name}");
        // No local or explicit String shadowing. A whole-index package census
        // also checks same-package declarations before publishing.
        if name == "String" || bindings.contains_key("String") {
            return;
        }
        if let Some(p) = provider(f, class, src, &key, &bindings) {
            self.providers.entry(key.clone()).or_default().push(p);
        }
        if !interface {
            self.sites
                .extend(sites(f, class, src, &pkg, &key, &bindings));
        }
    }
    pub fn finish(
        self,
        files: &[GraphFile],
        covered: &BTreeSet<&str>,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        let mut census = BTreeMap::<&str, Vec<(&str, &Node)>>::new();
        let mut by_path = BTreeMap::<&str, &GraphFile>::new();
        for f in files.iter().filter(|f| f.language == "java") {
            by_path.insert(&f.path, f);
            for n in &f.nodes {
                if matches!(
                    n.kind.as_str(),
                    "class"
                        | "interface"
                        | "enum"
                        | "struct"
                        | "type_alias"
                        | "annotation"
                        | "record"
                ) {
                    census
                        .entry(&n.qualified_name)
                        .or_default()
                        .push((&f.path, n));
                }
            }
        }
        for site in self.sites {
            let Some([p]) = self.providers.get(&site.target).map(Vec::as_slice) else {
                continue;
            };
            let Some([(path, class)]) = census.get(site.target.as_str()).map(Vec::as_slice) else {
                continue;
            };
            let Some([(origin_path, origin)]) = census.get(site.origin.as_str()).map(Vec::as_slice)
            else {
                continue;
            };
            let Some(source_file) = by_path.get(site.file.as_str()) else {
                continue;
            };
            if *origin_path != site.file
                || origin.scip_symbol.is_some()
                || !owned(source_file, &origin.id, &site.owner)
                || *path != p.file
                || class.id != p.class
                || class.kind != p.kind
                // The interface declaration profile is independently qualified
                // only for ordinary explicit imports.
                || p.kind == "interface" && matches!(&site.authority, TypeAuthority::Qualified { .. })
                || class.scip_symbol.is_some()
                || covered.contains(site.file.as_str())
                || covered.contains(p.file.as_str())
                || p.file == site.file
            {
                continue;
            }
            match &site.authority {
                TypeAuthority::Imported
                    if site.local_key != site.target
                        && census.contains_key(site.local_key.as_str()) =>
                {
                    continue;
                }
                TypeAuthority::Qualified { prefix_competitors }
                    if !p.strict_source
                        || prefix_competitors
                            .iter()
                            .any(|key| census.contains_key(key.as_str())) =>
                {
                    continue;
                }
                _ => {}
            }
            if let Some(field) = &site.field {
                if !p.strict_source
                    || !owned(source_file, &origin.id, &field.field_id)
                    || !owned(source_file, &origin.id, &field.constructor_id)
                {
                    continue;
                }
                let mut fields = source_file.nodes.iter().filter(|n| n.id == field.field_id);
                let Some(node) = fields.next() else { continue };
                if fields.next().is_some()
                    || node.kind != "field"
                    || node.scip_symbol.is_some()
                    || node.metadata["visibility"] != "private"
                    || node.metadata["isStatic"] != false
                {
                    continue;
                }
                let mut constructors = source_file
                    .nodes
                    .iter()
                    .filter(|n| n.id == field.constructor_id);
                let Some(ctor) = constructors.next() else {
                    continue;
                };
                if constructors.next().is_some()
                    || ctor.kind != "method"
                    || ctor.scip_symbol.is_some()
                {
                    continue;
                }
            }
            let Some([member]) = p.members.get(&site.name).map(Vec::as_slice) else {
                continue;
            };
            if member.arg != site.arg || site.ret.is_some_and(|ret| ret != member.ret) {
                continue;
            }
            let string_shadowed = [&site.local_key, &site.target].iter().any(|q| {
                q.rsplit_once("::")
                    .is_some_and(|(pkg, _)| census.contains_key(format!("{pkg}::String").as_str()))
            });
            if (member.ret == Ty::String || member.arg == Some(Ty::String))
                && (string_shadowed || census.contains_key("java.lang::String"))
            {
                continue;
            }
            let Some(target_file) = by_path.get(p.file.as_str()) else {
                continue;
            };
            // Revalidate after the Lombok configuration/provider veto and SCIP
            // overlays; never resurrect a discarded synthetic node.
            let mut matching = target_file.nodes.iter().filter(|n| n.id == member.id);
            let Some(target) = matching.next() else {
                continue;
            };
            if matching.next().is_some()
                || target.scip_symbol.is_some()
                || !owned(target_file, &p.class, &member.id)
                || p.kind == "interface"
                    && (target.kind != "method"
                        || target.metadata["isStatic"] != false
                        || !target.metadata["model"].is_null()
                        || !(target.metadata["visibility"].is_null()
                            || target.metadata["visibility"] == "public"))
                || member.projected
                    && (target.metadata["model"] != "lombok-source-projection"
                        || target.metadata["processorVerified"] != false)
            {
                continue;
            }
            let basis = match (&site.authority, site.field.is_some()) {
                (TypeAuthority::Imported, false) => "java-imported-parameter-member",
                (TypeAuthority::Imported, true) => "java-imported-field-member",
                (TypeAuthority::Qualified { .. }, false) => "java-qualified-parameter-member",
                (TypeAuthority::Qualified { .. }, true) => "java-qualified-field-member",
            };
            let mut metadata = serde_json::json!({"basis":basis,"dispatch":"possible-virtual","runtimeVerified":false});
            if p.kind == "interface" {
                metadata["declaredReceiverKind"] = "interface".into();
            }
            if member.projected {
                metadata["processorVerified"] = false.into();
            }
            out.entry(site.file).or_default().push(Edge {
                source: site.owner,
                target: member.id.clone(),
                kind: "calls".into(),
                line: Some(site.line),
                column: Some(site.column),
                provenance: "heuristic".into(),
                metadata,
            });
        }
        out
    }
}
