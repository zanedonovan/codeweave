//! Strict producer-side signatures for a *single* directly included header.
//! A definition never establishes public/static access: that comes from the
//! declaration applicable to this translation unit.
use super::{Arg, Decl, Def, GraphFile, Header, Map, Shape, Sig, Source, Ty};
use crate::{
    factory_sites::{children, exact_one, text},
    resolution::{ident, norm},
};
use std::path::Path;
use tree_sitter::Node;
fn tokens(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.child_count())
        .filter_map(move |i| n.child(i))
        .filter(|n| !n.is_extra())
}
fn simple<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    matches!(
        n.kind(),
        "type_identifier" | "identifier" | "field_identifier" | "namespace_identifier"
    )
    .then(|| text(n, s))
    .filter(|n| ident(n))
}
fn string_arg(n: Node, s: &str) -> Option<Arg> {
    // Only const std::string& (optionally with a parameter name).
    if n.kind() != "parameter_declaration" {
        return None;
    }
    let mut qualified = false;
    let mut immutable = false;
    let mut borrowed = false;
    for c in children(n) {
        match c.kind() {
            "type_qualifier" if text(c, s) == "const" && !immutable => immutable = true,
            "qualified_identifier"
                if !qualified
                    && c.child_by_field_name("scope").and_then(|v| simple(v, s)) == Some("std")
                    && c.child_by_field_name("name").and_then(|v| simple(v, s))
                        == Some("string") =>
            {
                qualified = true
            }
            "reference_declarator" | "abstract_reference_declarator" if !borrowed => {
                let mut xs = tokens(c);
                if xs.next()?.kind() != "&" {
                    return None;
                }
                if let Some(x) = xs.next() {
                    if x.kind() != "identifier" || xs.next().is_some() {
                        return None;
                    }
                }
                borrowed = true;
            }
            _ => return None,
        }
    }
    (qualified && immutable && borrowed).then_some(Arg::StringRef)
}
fn signature<'s>(n: Node, s: &'s str) -> Option<(Option<&'s str>, &'s str, bool, Sig)> {
    let t = n.child_by_field_name("type")?;
    let mut f = n.child_by_field_name("declarator")?;
    let mut static_ = false;
    let body = n.child_by_field_name("body");
    for c in tokens(n) {
        if c == t || c == f || Some(c) == body || c.kind() == ";" {
            continue;
        }
        if c.kind() == "storage_class_specifier" && text(c, s) == "static" && !static_ {
            static_ = true
        } else {
            return None;
        }
    }
    let name = if t.kind() == "primitive_type" && text(t, s) == "void" {
        "void"
    } else {
        simple(t, s)?
    };
    let shape = if f.kind() == "function_declarator" {
        Shape::Value
    } else {
        let mut xs = tokens(f);
        let token = xs.next()?.kind();
        let shape = match (f.kind(), token) {
            ("pointer_declarator", "*") => Shape::Pointer,
            ("reference_declarator", "&") => Shape::Reference,
            _ => return None,
        };
        f = xs.next()?;
        if xs.next().is_some() || f.kind() != "function_declarator" {
            return None;
        }
        shape
    };
    let id = f.child_by_field_name("declarator")?;
    let ps = f.child_by_field_name("parameters")?;
    if children(f).any(|c| c != id && c != ps) {
        return None;
    }
    let (owner, method) = if id.kind() == "qualified_identifier" {
        (
            Some(simple(id.child_by_field_name("scope")?, s)?),
            simple(id.child_by_field_name("name")?, s)?,
        )
    } else {
        (None, simple(id, s)?)
    };
    let args = children(ps)
        .map(|p| string_arg(p, s))
        .collect::<Option<Vec<_>>>()?;
    Some((
        owner,
        method,
        static_,
        Sig {
            result: Ty {
                name: name.into(),
                shape,
            },
            args,
        },
    ))
}
fn recover_standard<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    let p = n.child_by_field_name("path")?;
    if p.kind() != "system_lib_string" {
        return None;
    }
    match text(p, s) {
        "<string>" => Some("string"),
        "<memory>" => Some("memory"),
        _ => None,
    }
}
// A directive nested inside a function can still alter the preprocessor state
// for following declarations. Only enumerated *direct* directives are trusted.
fn has_hidden_directive(root: Node) -> bool {
    let mut visit: Vec<_> = children(root)
        .filter(|c| !c.kind().starts_with("preproc_"))
        .collect();
    let mut budget = 200_000;
    while let Some(n) = visit.pop() {
        if budget == 0 || n.kind().starts_with("preproc_") {
            return true;
        }
        budget -= 1;
        visit.extend(children(n));
    }
    false
}
pub(super) fn header(root: Node, s: &str) -> Option<Header> {
    if has_hidden_directive(root) {
        return None;
    }
    let mut h = Header::default();
    let mut declarations_seen = false;
    for n in children(root) {
        match n.kind() {
            "preproc_call" if text(n, s).split_ascii_whitespace().eq(["#pragma", "once"]) => {}
            "preproc_include" if !declarations_seen => {
                h.standards.insert(recover_standard(n, s)?.into());
            }
            "class_specifier" | "struct_specifier" => {
                declarations_seen = true;
                let cname = simple(n.child_by_field_name("name")?, s)?;
                let body = n.child_by_field_name("body")?;
                if children(n).any(|c| c != body && Some(c) != n.child_by_field_name("name")) {
                    return None;
                }
                let mut members = Map::<_, Vec<_>>::new();
                let mut public = n.kind() == "struct_specifier";
                for m in children(body) {
                    if m.kind() == "access_specifier" {
                        public = text(m, s) == "public";
                        continue;
                    }
                    if m.kind() != "field_declaration" {
                        return None;
                    }
                    let (owner, name, static_, sig) = signature(m, s)?;
                    if owner.is_some() || (!sig.args.is_empty() && !h.standards.contains("string"))
                    {
                        return None;
                    }
                    members.entry(name.into()).or_default().push(Decl {
                        sig,
                        static_,
                        public,
                    });
                }
                if h.classes.insert(cname.into(), members).is_some() {
                    return None;
                }
            }
            "declaration" => {
                declarations_seen = true;
                let (owner, name, static_, sig) = signature(n, s)?;
                if static_ || owner.is_some() || !sig.args.is_empty() {
                    return None;
                }
                h.free.entry(name.into()).or_default().push(Decl {
                    sig,
                    public: true,
                    static_: false,
                });
            }
            _ => return None,
        }
    }
    Some(h)
}
fn quoted(n: Node, s: &str, path: &str) -> Option<String> {
    let inc = n.child_by_field_name("path")?;
    if inc.kind() != "string_literal" {
        return None;
    }
    let name = exact_one(children(inc))?;
    if name.kind() != "string_content" {
        return None;
    }
    let raw = text(name, s);
    if raw.is_empty() || raw.starts_with('/') || raw.contains(['\\', ':', '\0']) {
        return None;
    }
    norm(&Path::new(path).parent()?.join(raw))
}
/// Retain literal scopes from ambiguous/multi-include TUs so a second
/// definition in an unsupported translation unit cannot establish uniqueness.
/// Conditional includes *taint* possible scopes; they never establish access.
pub(super) fn quote_scopes(f: &GraphFile, root: Node, s: &str) -> Vec<String> {
    let mut scopes = super::Set::new();
    let mut visit = vec![root];
    while let Some(n) = visit.pop() {
        if n.kind() == "preproc_include" {
            if let Some(p) = quoted(n, s, &f.path) {
                scopes.insert(p);
            }
        } else {
            visit.extend(children(n));
        }
    }
    scopes.into_iter().collect()
}
pub(super) fn source(f: &GraphFile, root: Node, s: &str) -> Option<Source> {
    let include = exact_one(
        children(root)
            .filter(|n| n.kind() == "preproc_include")
            .filter_map(|n| quoted(n, s, &f.path)),
    )?;
    let mut out = Source {
        include,
        ..Default::default()
    };
    if has_hidden_directive(root) {
        out.incomplete = true;
        return Some(out);
    }
    let mut include_seen = false;
    let mut anchors = Map::<_, Vec<_>>::new();
    for (i, off) in crate::lexical::positioned_offsets(
        s,
        f.nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| matches!(n.kind.as_str(), "function" | "method"))
            .map(|(i, n)| (i, n.start_line, n.start_column)),
    ) {
        let n = &f.nodes[i];
        anchors
            .entry((off, n.qualified_name.as_str()))
            .or_default()
            .push(n);
    }
    for n in children(root) {
        let accept = (|| {
            match n.kind() {
                "preproc_include" => {
                    if quoted(n, s, &f.path).is_some() {
                        include_seen = true
                    } else {
                        recover_standard(n, s)?;
                    }
                }
                "function_definition" if include_seen => {
                    let (owner, name, internal, sig) = signature(n, s)?;
                    if internal {
                        return None;
                    }
                    let q = owner.map_or_else(|| name.into(), |c| format!("{c}::{name}"));
                    let [node] = anchors.get(&(n.start_byte(), q.as_str()))?.as_slice() else {
                        return None;
                    };
                    if node.end_line != n.end_position().row as u32 + 1
                        || node.kind
                            != if owner.is_some() {
                                "method"
                            } else {
                                "function"
                            }
                    {
                        return None;
                    }
                    out.defs.push(Def {
                        qname: q.clone(),
                        sig,
                        id: node.id.clone(),
                    });
                }
                _ => return None,
            }
            Some(())
        })();
        if accept.is_none() {
            out.incomplete = true;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse_header(s: &str) -> Option<Header> {
        let t = crate::factory_sites::tree("cpp", s)?;
        header(t.root_node(), s)
    }
    fn parse_source(s: &str) -> Option<Source> {
        let g = cg_extract::extract_raw("lib/impl.cpp", s, "cpp").ok()?;
        let t = crate::factory_sites::tree("cpp", s)?;
        source(&g, t.root_node(), s)
    }
    #[test]
    fn declaration_retains_reference_pointer_access_and_overload_multiplicity() {
        let code="#pragma once\n#include <string>\nstruct R { void output(const std::string&); }; class Factory { static R make(const std::string&); public: static R& make(); R* view(); }; R* open();";
        let h = parse_header(code).unwrap();
        let m = &h.classes["Factory"]["make"];
        assert_eq!(m.len(), 2);
        assert!(!m[0].public && m[0].static_);
        assert_eq!(m[0].sig.result.shape, Shape::Value);
        assert!(m[1].public && m[1].static_);
        assert_eq!(m[1].sig.result.shape, Shape::Reference);
        assert!(!h.classes["Factory"]["view"][0].static_);
        assert_eq!(h.free["open"][0].sig.result.shape, Shape::Pointer);
        assert_eq!(h.classes["R"]["output"][0].sig.args, [Arg::StringRef]);
        for bad in [
            code.replace("const std::string&", "std::string const*"),
            code.replace("struct R {", "struct R : Unknown {"),
            code.replace("<string>", "<vector>"),
            code.replace("R* open();", "struct R {};"),
            code.replace("R* open();", "extern \"C\" R* open();"),
            code.replace("R* open();", "R* open() noexcept;"),
        ] {
            assert!(parse_header(&bad).is_none(), "{bad}");
        }
    }
    #[test]
    fn canonical_header_and_exact_body_anchor_survive_name_collisions_but_directives_never_certify()
    {
        let c="#include \"../types.hpp\"\n/* 🐏 */ Widget& Factory::make() { static Widget w; return w; }\n";
        let v = parse_source(c).unwrap();
        assert_eq!(v.include, "types.hpp");
        assert!(!v.incomplete);
        let [d] = v.defs.as_slice() else {
            panic!("unique definition missing")
        };
        assert_eq!(
            (
                d.qname.as_str(),
                d.sig.result.name.as_str(),
                d.sig.result.shape
            ),
            ("Factory::make", "Widget", Shape::Reference)
        );
        assert!(!d.id.is_empty());
        for bad in [
            c.replace(
                "static Widget w;",
                "\n#define ANOTHER_NAME w\nstatic Widget w;",
            ),
            c.replace("Widget& Factory::make", "static Widget& Factory::make"),
            c.replace("/* 🐏 */", "#define X 0\n/* 🐏 */"),
        ] {
            assert!(parse_source(&bad).unwrap().incomplete, "{bad}");
        }
        let x = c.replace(
            "#include \"../types.hpp\"",
            "#include \"../types.hpp\"\n#include \"../others.hpp\"",
        );
        assert!(parse_source(&x).is_none());
        let t = crate::factory_sites::tree("cpp", c).unwrap();
        let mut g = cg_extract::extract_raw("lib/impl.cpp", c, "cpp").unwrap();
        g.nodes.retain(|n| n.kind != "method");
        assert!(source(&g, t.root_node(), c).unwrap().incomplete);
    }
}
