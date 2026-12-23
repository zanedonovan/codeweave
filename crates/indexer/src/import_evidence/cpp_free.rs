//! Navigation to a declared ordinary function, not build-system inference.
//! This small signature vocabulary is intentional: new types need overload tests.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Arg {
    String,
    Int,
}
type Args = Vec<Arg>;
type Names = BTreeMap<String, Args>;
type Definition = (String, Target, Args);
#[derive(Default)]
pub(super) struct Evidence {
    headers: BTreeMap<String, Names>,
    defs: BTreeMap<String, Vec<Definition>>,
    counts: BTreeMap<String, usize>,
    calls: Vec<(String, String, Args, Site)>,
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
fn sig(n: Node, s: &str) -> Option<(String, Args)> {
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
    if !string_ty(t, s) {
        let tail = extra.next()?;
        let desc = tail.named_child(0)?;
        if text(t, s) != "auto"
            || !named(tail, "trailing_return_type")
            || !named(desc, "type_descriptor")
            || desc.named_child_count() != 1
            || !string_ty(desc.child_by_field_name("type")?, s)
        {
            return None;
        }
    }
    if extra.next().is_some() || !plain_list(ps) {
        return None;
    }
    Some((
        text(id, s).into(),
        children(ps).map(|p| arg(p, s)).collect::<Option<_>>()?,
    ))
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
fn header_file(f: &GraphFile) -> bool {
    matches!(f.path.rsplit('.').next(), Some("h" | "hpp" | "hxx" | "hh"))
}
impl Evidence {
    pub fn census(&mut self, f: &GraphFile) {
        if !header_file(f) {
            for n in &f.nodes {
                if n.kind == "function" {
                    *self.counts.entry(n.name.clone()).or_default() += 1
                }
            }
        }
    }
    pub fn scan(&mut self, f: &GraphFile, root: Node, s: &str) {
        if s.len() > 128 * 1024 {
            return;
        }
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
                    if path == "<string>" {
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
            if !standard {
                return;
            }
            let mut names = Names::new();
            for n in declarations {
                let Some((name, args)) = sig(n, s) else {
                    return;
                };
                if names.insert(name, args).is_some() {
                    return;
                }
            }
            self.headers.insert(f.path.clone(), names);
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
                conditional = true
            }
        });
        if conditional {
            return;
        }
        for n in declarations {
            let Some((name, args)) = sig(n, s) else {
                continue;
            };
            let Some(owner) = declared.single(n.start_position().row, &name) else {
                continue;
            };
            self.defs.entry(name).or_default().push((
                h.clone(),
                Target {
                    path: f.path.clone(),
                    id: owner.id.clone(),
                },
                args.clone(),
            ));
            // The supported caller has no local/parameter scope that could
            // shadow a function. Do not model lambdas, captures or assignment.
            if !args.is_empty() {
                continue;
            }
            let Some(body) = n.child_by_field_name("body") else {
                continue;
            };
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
                        sites.push((h.clone(), callee, args, site));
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
    pub fn link(self, covered: &Covered, out: &mut Links) {
        for (h, name, args, site) in self.calls {
            if covered.contains(h.as_str())
                || self.counts.get(&name) != Some(&1)
                || self.headers.get(&h).and_then(|ds| ds.get(&name)) != Some(&args)
            {
                continue;
            }
            if let Some([(decl, target, actual)]) = self.defs.get(&name).map(Vec::as_slice) {
                if *decl == h && *actual == args {
                    site.emit(
                        target,
                        "calls",
                        "cpp-shared-header-free-function",
                        covered,
                        out,
                    );
                }
            }
        }
    }
}
