//! Navigation to a declared ordinary function, not build-system inference.
//! This small signature vocabulary is intentional: new types need overload tests.
use super::*;
mod callback_values;
pub(crate) use callback_values::same_tu_c_cast_types;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Arg {
    String,
    Int,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Dialect {
    C,
    Cpp,
}
impl Dialect {
    fn of(f: &GraphFile) -> Option<Self> {
        match f.language.as_str() {
            "c" => Some(Self::C),
            "cpp" => Some(Self::Cpp),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ResultTy {
    String,
    Int,
    Void,
}
type Args = Vec<Arg>;

#[derive(Clone, Debug, Eq, PartialEq)]
struct Signature {
    result: ResultTy,
    args: Args,
}
impl Signature {
    fn primitive(&self) -> bool {
        self.result != ResultTy::String && self.args.iter().all(|a| *a == Arg::Int)
    }
}
type Names = BTreeMap<String, Signature>;
type Identity = (Dialect, String);

struct Definition {
    header: String,
    target: Target,
    signature: Signature,
}
struct Call {
    dialect: Dialect,
    header: String,
    name: String,
    signature: Signature,
    site: Site,
}

#[derive(Default)]
pub(super) struct Evidence {
    headers: BTreeMap<Identity, Names>,
    defs: BTreeMap<Identity, Vec<Definition>>,
    counts: BTreeMap<Identity, usize>,
    calls: Vec<Call>,
    callback_values: callback_values::Values,
}
fn named(n: Node<'_>, k: &str) -> bool {
    n.kind() == k
}
fn string_ty(n: Node, s: &str) -> bool {
    named(n, "qualified_identifier") && text(n, s) == "std::string"
}
fn arg(p: Node, s: &str) -> Option<Arg> {
    if !named(p, "parameter_declaration") {
        return None;
    }
    let t = p.child_by_field_name("type")?;
    let decl = p.child_by_field_name("declarator");
    if t.kind() == "primitive_type"
        && text(t, s) == "int"
        && decl.is_none_or(|v| named(v, "identifier"))
        && children(p).all(|n| n == t || Some(n) == decl)
    {
        return Some(Arg::Int);
    }
    let d = decl?;
    let cs = children(p).collect::<Vec<_>>();
    if cs.len() != 3
        || text(cs[0], s) != "const"
        || cs[1] != t
        || cs[2] != d
        || !string_ty(t, s)
        || !matches!(
            d.kind(),
            "reference_declarator" | "abstract_reference_declarator"
        )
        || d.child(0)?.kind() != "&"
        || !children(d).all(|n| named(n, "identifier"))
    {
        return None;
    }
    Some(Arg::String)
}
fn sig(n: Node, s: &str, dialect: Dialect) -> Option<(String, Signature)> {
    let t = n.child_by_field_name("type")?;
    let f = n.child_by_field_name("declarator")?;
    if !named(f, "function_declarator")
        || children(n).any(|c| c != t && c != f && Some(c) != n.child_by_field_name("body"))
    {
        return None;
    }
    let id = f
        .child_by_field_name("declarator")
        .filter(|c| named(*c, "identifier"))?;
    let ps = f.child_by_field_name("parameters")?;
    let mut extra = children(f).filter(|c| *c != id && *c != ps);
    let result = if named(t, "primitive_type") && text(t, s) == "int" {
        ResultTy::Int
    } else if named(t, "primitive_type") && text(t, s) == "void" {
        ResultTy::Void
    } else if dialect == Dialect::Cpp && string_ty(t, s) {
        ResultTy::String
    } else {
        let tail = extra.next()?;
        let desc = tail.named_child(0)?;
        if dialect != Dialect::Cpp
            || text(t, s) != "auto"
            || !named(tail, "trailing_return_type")
            || !named(desc, "type_descriptor")
            || desc.named_child_count() != 1
            || !string_ty(desc.child_by_field_name("type")?, s)
        {
            return None;
        }
        ResultTy::String
    };
    if extra.next().is_some() || !plain_list(ps) {
        return None;
    }
    let params = children(ps).collect::<Vec<_>>();
    let args = match params.as_slice() {
        [] if dialect == Dialect::C => return None,
        [p] if result != ResultTy::String && void_parameter(*p, s) => vec![],
        _ => params
            .into_iter()
            .map(|p| arg(p, s))
            .collect::<Option<_>>()?,
    };
    let signature = Signature { result, args };
    if result != ResultTy::String && !signature.primitive() {
        return None;
    }
    Some((text(id, s).into(), signature))
}

fn void_parameter(p: Node, s: &str) -> bool {
    named(p, "parameter_declaration")
        && p.child_by_field_name("declarator").is_none()
        && p.child_by_field_name("type").is_some_and(|t| {
            named(t, "primitive_type") && text(t, s) == "void" && children(p).eq([t])
        })
}
fn plain_list(n: Node) -> bool {
    (0..n.child_count())
        .filter_map(|i| n.child(i))
        .filter(|n| !n.is_named())
        .all(|n| matches!(n.kind(), "(" | ")" | ","))
}
fn literal(n: Node, s: &str) -> Option<Arg> {
    let s = text(n, s);
    match n.kind() {
        "number_literal"
            if (s == "0" || !s.starts_with('0'))
                && s.bytes().all(|b| b.is_ascii_digit())
                && s.parse::<i32>().is_ok() =>
        {
            Some(Arg::Int)
        }
        "string_literal" if s.starts_with('"') && s.ends_with('"') => Some(Arg::String),
        _ => None,
    }
}
pub(super) fn header_file(f: &GraphFile) -> bool {
    matches!(f.path.rsplit('.').next(), Some("h" | "hpp" | "hxx" | "hh"))
}

fn primitive_header(f: &GraphFile, dialect: Dialect) -> bool {
    match dialect {
        Dialect::C => f.path.ends_with(".h"),
        Dialect::Cpp => matches!(f.path.rsplit('.').next(), Some("hpp" | "hxx" | "hh")),
    }
}

fn primitive_unit(f: &GraphFile, dialect: Dialect) -> bool {
    match dialect {
        Dialect::C => f.path.ends_with(".c"),
        Dialect::Cpp => matches!(
            f.path.rsplit('.').next(),
            Some("cpp" | "cc" | "cxx" | "c++" | "C")
        ),
    }
}

/// A primitive caller contains only one direct return or expression call.
/// The caller's known result type is the required callee result type.
fn primitive_call(
    body: Node,
    src: &str,
    result: ResultTy,
    refs: &References<'_>,
    f: &GraphFile,
    owner: &str,
) -> Option<(String, Signature, Site)> {
    let mut statements = children(body);
    let stmt = statements.next()?;
    if statements.next().is_some()
        || !named(
            stmt,
            match result {
                ResultTy::Int => "return_statement",
                ResultTy::Void => "expression_statement",
                ResultTy::String => return None,
            },
        )
    {
        return None;
    }
    let mut expressions = children(stmt);
    let call = expressions.next()?;
    if expressions.next().is_some() || !named(call, "call_expression") {
        return None;
    }
    let id = call
        .child_by_field_name("function")
        .filter(|n| named(*n, "identifier"))?;
    let xs = call.child_by_field_name("arguments")?;
    if !plain_list(xs) {
        return None;
    }
    let args = children(xs)
        .map(|x| literal(x, src))
        .collect::<Option<Vec<_>>>()?;
    let signature = Signature { result, args };
    if !signature.primitive() {
        return None;
    }
    let name = text(id, src);
    let reference = refs.at(call, name).filter(|r| r.from_node_id == owner)?;
    Some((name.into(), signature, Site::new(f, reference)))
}

impl Evidence {
    pub fn census(&mut self, f: &GraphFile) {
        let Some(dialect) = Dialect::of(f) else {
            return;
        };
        if !header_file(f) {
            for n in &f.nodes {
                if n.kind == "function" {
                    *self.counts.entry((dialect, n.name.clone())).or_default() += 1;
                }
            }
        }
    }
    pub fn scan(&mut self, f: &GraphFile, root: Node, s: &str) {
        let Some(dialect) = Dialect::of(f) else {
            return;
        };
        if s.len() > 128 * 1024 {
            return;
        }
        // Value evidence has a separate, strict initializer grammar. The old
        // function-only TU authority below is not widened by this lane.
        self.callback_values.scan(f, root, s, dialect);
        let header = header_file(f);
        let mut included = None;
        let mut standard = false;
        let mut declarations = vec![];
        let mut prelude = true;
        for n in children(root) {
            match n.kind() {
                "preproc_call" if header && prelude && text(n, s).trim() == "#pragma once" => {}
                "preproc_include" if prelude => {
                    let Some(p) = n.child_by_field_name("path") else {
                        return;
                    };
                    let path = text(p, s);
                    if dialect == Dialect::Cpp && path == "<string>" {
                        standard = true;
                        continue;
                    }
                    if header || included.is_some() {
                        return;
                    }
                    let Some(name) = path.strip_prefix('"').and_then(|v| v.strip_suffix('"'))
                    else {
                        return;
                    };
                    if !matches!(name.rsplit_once('.'),Some((stem,"h"|"hpp"|"hxx"|"hh")) if ident(stem))
                    {
                        return;
                    }
                    included = Some(
                        Path::new(&f.path)
                            .with_file_name(name)
                            .to_string_lossy()
                            .into_owned(),
                    );
                }
                "declaration" if header => {
                    prelude = false;
                    declarations.push(n);
                }
                "function_definition" if !header => {
                    prelude = false;
                    declarations.push(n);
                }
                _ => return,
            }
        }
        if header {
            let mut names = Names::new();
            for n in declarations {
                let Some((name, signature)) = sig(n, s, dialect) else {
                    return;
                };
                if names.insert(name, signature).is_some() {
                    return;
                }
            }
            // Keep the historical all-String header profile exact. Primitive
            // declarations need no standard include, and never mix profiles.
            let supported = if standard {
                names.values().all(|s| s.result == ResultTy::String)
            } else {
                primitive_header(f, dialect) && names.values().all(Signature::primitive)
            };
            if supported && !names.is_empty() {
                self.headers.insert((dialect, f.path.clone()), names);
            }
            return;
        }
        let Some(h) = included else { return };
        let declared = Declared::of(f, &["function"]);
        let refs = References::of(f, "calls", s);
        // Preprocessor state can change even inside a preceding function body.
        let mut conditional = false;
        walk(root, |n| {
            if n.kind().starts_with("preproc_")
                && (n.kind() != "preproc_include" || n.parent() != Some(root))
            {
                conditional = true;
            }
        });
        if conditional {
            return;
        }
        for n in declarations {
            let Some((name, signature)) = sig(n, s, dialect) else {
                continue;
            };
            let Some(owner) = declared.single(n.start_position().row, &name) else {
                continue;
            };
            if signature.primitive() {
                let pos = n.start_position();
                let column = s[n.start_byte() - pos.column..n.start_byte()]
                    .encode_utf16()
                    .count() as u32;
                if standard
                    || !primitive_unit(f, dialect)
                    || owner.file_path != f.path
                    || owner.language != f.language
                    || owner.qualified_name != name
                    || owner.start_column != column
                {
                    continue;
                }
            }
            self.defs
                .entry((dialect, name))
                .or_default()
                .push(Definition {
                    header: h.clone(),
                    target: Target {
                        path: f.path.clone(),
                        id: owner.id.clone(),
                    },
                    signature: signature.clone(),
                });
            // The supported caller has no local/parameter scope that could
            // shadow a function. Do not model lambdas, captures or assignment.
            if !signature.args.is_empty() {
                continue;
            }
            let Some(body) = n.child_by_field_name("body") else {
                continue;
            };
            if signature.primitive() {
                if let Some((name, signature, site)) =
                    primitive_call(body, s, signature.result, &refs, f, &owner.id)
                {
                    self.calls.push(Call {
                        dialect,
                        header: h.clone(),
                        name,
                        signature,
                        site,
                    });
                }
                continue;
            }
            let mut ok = true;
            let mut sites = vec![];
            walk(body, |v| match v.kind() {
                "compound_statement" | "return_statement" | "binary_expression"
                | "argument_list" | "string_literal" | "string_content" | "number_literal"
                | "identifier" | "comment" => {}
                "call_expression" => {
                    if let Some((callee, args, site)) = (|| {
                        let id = v
                            .child_by_field_name("function")
                            .filter(|n| named(*n, "identifier"))?;
                        let xs = v.child_by_field_name("arguments")?;
                        let name = text(id, s);
                        let args = children(xs)
                            .map(|x| literal(x, s))
                            .collect::<Option<Vec<_>>>()?;
                        let r = refs.at(v, name).filter(|r| r.from_node_id == owner.id)?;
                        Some((name.to_owned(), args, Site::new(f, r)))
                    })() {
                        sites.push(Call {
                            dialect,
                            header: h.clone(),
                            name: callee,
                            signature: Signature {
                                result: ResultTy::String,
                                args,
                            },
                            site,
                        });
                    }
                }
                _ if v.is_named() => ok = false,
                _ => {}
            });
            if ok {
                self.calls.extend(sites)
            }
        }
    }
    fn shared_definition(
        &self,
        call: &Call,
        covered: &Covered,
        visible: &BTreeSet<(String, String)>,
    ) -> Option<&Definition> {
        let identity = (call.dialect, call.name.clone());
        let header = (call.dialect, call.header.clone());
        if covered.contains(call.header.as_str())
            || self.counts.get(&identity) != Some(&1)
            || self.headers.get(&header).and_then(|ds| ds.get(&identity.1)) != Some(&call.signature)
        {
            return None;
        }
        let [def] = self.defs.get(&identity)?.as_slice() else {
            return None;
        };
        if def.header != call.header || def.signature != call.signature {
            return None;
        }
        // Both primitive TUs must reference the actual default-selected
        // header. No lexical basename or explicit compiler-config override.
        if call.signature.primitive()
            && (!visible.contains(&(call.site.path.clone(), call.header.clone()))
                || !visible.contains(&(def.target.path.clone(), call.header.clone())))
        {
            return None;
        }
        Some(def)
    }
    pub fn link(
        self,
        covered: &Covered,
        visible: &BTreeSet<(String, String)>,
        values_enabled: bool,
        out: &mut Links,
    ) {
        for call in &self.calls {
            let Some(def) = self.shared_definition(call, covered, visible) else {
                continue;
            };
            let basis = if call.signature.primitive() {
                "c-family-shared-header-primitive-call"
            } else {
                "cpp-shared-header-free-function"
            };
            call.site.emit(&def.target, "calls", basis, covered, out);
        }
        if !values_enabled {
            return;
        }
        for value in self.callback_values.iter() {
            let call = &value.call;
            let Some(def) = self.shared_definition(call, covered, visible) else {
                continue;
            };
            let site = &call.site;
            // A plain C++ tag or local typedef cannot inherit an ordinary
            // same-named function declaration from the shared primitive header.
            if self.headers.get(&(call.dialect, call.header.clone())).is_some_and(|names| {
                value.implicit_tag.iter().chain(value.local_typedef.iter())
                    .any(|name| names.contains_key(name))
            }) {
                continue;
            }
            if !call.signature.primitive()
                || def.target.path == site.path
                || covered.contains(site.path.as_str())
                || covered.contains(def.target.path.as_str())
            {
                continue;
            }
            out.entry(site.path.clone()).or_default().push(Edge {
                source: site.owner.clone(),
                target: def.target.id.clone(),
                kind: "references".into(),
                line: Some(site.line),
                column: Some(site.col),
                provenance: "heuristic".into(),
                metadata: serde_json::json!({"basis":"c-family-shared-header-callback-value","fnRef":true,"refKey":value.raw_key,"runtimeVerified":false}),
            });
        }
    }
}
