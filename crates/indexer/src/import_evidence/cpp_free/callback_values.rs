//! A typed, fixed, file-scope function-pointer array initializer. This is a
//! declared function VALUE, never a dispatch/call or inferred pointer flow.
use super::*;

const MAX_SLOTS: usize = 32;
const MAX_ARGS: usize = 16;
const MAX_SITES: usize = 1024;

pub(super) struct Value {
    pub(super) call: Call,
    pub(super) raw_key: String,
}
#[derive(Default)]
pub(super) struct Values {
    sites: Vec<Value>,
    exhausted: bool,
}
impl Values {
    pub(super) fn scan(&mut self, f: &GraphFile, root: Node<'_>, src: &str, dialect: Dialect) {
        if self.exhausted || !primitive_unit(f, dialect) || header_file(f) {
            return;
        }
        let Some(sites) = collect(f, root, src, dialect) else {
            return;
        };
        if sites.len() > MAX_SITES - self.sites.len() {
            self.exhausted = true;
            self.sites.clear();
            return;
        }
        self.sites.extend(sites);
    }
    pub(super) fn iter(&self) -> impl Iterator<Item = &Value> {
        self.sites.iter()
    }
}
fn punctuation<'t>(n: Node<'t>, expected: &[&str]) -> bool {
    (0..n.child_count())
        .filter_map(|i| n.child(i))
        .filter(|c| !c.is_named() && !c.is_extra())
        .map(|c| c.kind())
        .eq(expected.iter().copied())
}
fn array_size(n: Node<'_>, src: &str) -> Option<usize> {
    if n.kind() != "number_literal" {
        return None;
    }
    let t = text(n, src);
    if t.is_empty() || t.starts_with('0') || !t.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: usize = t.parse().ok()?;
    (n <= MAX_SLOTS).then_some(n)
}
fn signature(result: Node<'_>, params: Node<'_>, src: &str, dialect: Dialect) -> Option<Signature> {
    if result.kind() != "primitive_type" || !plain_list(params) {
        return None;
    }
    let result = match text(result, src) {
        "int" => ResultTy::Int,
        "void" => ResultTy::Void,
        _ => return None,
    };
    let ps = children(params).collect::<Vec<_>>();
    if ps.len() > MAX_ARGS {
        return None;
    }
    let args = match ps.as_slice() {
        [] if dialect == Dialect::C => return None,
        [p] if void_parameter(*p, src) => vec![],
        _ => ps
            .into_iter()
            .map(|p| arg(p, src))
            .collect::<Option<Vec<_>>>()?,
    };
    let sig = Signature { result, args };
    sig.primitive().then_some(sig)
}
fn typed_array<'t>(d: Node<'t>, src: &str, dialect: Dialect) -> Option<(Signature, Vec<Node<'t>>)> {
    let t = d.child_by_field_name("type")?;
    let init = d.child_by_field_name("declarator")?;
    if init.kind() != "init_declarator" || !children(d).eq([t, init]) || !punctuation(d, &[";"]) {
        return None;
    }
    let decl = init.child_by_field_name("declarator")?;
    let list = init.child_by_field_name("value")?;
    if decl.kind() != "function_declarator"
        || list.kind() != "initializer_list"
        || !children(init).eq([decl, list])
        || !punctuation(init, &["="])
    {
        return None;
    }
    let parens = decl.child_by_field_name("declarator")?;
    let params = decl.child_by_field_name("parameters")?;
    if !children(decl).eq([parens, params])
        || !punctuation(decl, &[])
        || parens.kind() != "parenthesized_declarator"
        || !punctuation(parens, &["(", ")"])
    {
        return None;
    }
    let ptr = parens.named_child(0)?;
    if ptr.kind() != "pointer_declarator"
        || !children(parens).eq([ptr])
        || !punctuation(ptr, &["*"])
    {
        return None;
    }
    let array = ptr.child_by_field_name("declarator")?;
    if array.kind() != "array_declarator"
        || !children(ptr).eq([array])
        || !punctuation(array, &["[", "]"])
    {
        return None;
    }
    let name = array.child_by_field_name("declarator")?;
    let size = array.child_by_field_name("size")?;
    if name.kind() != "identifier" || !ident(text(name, src)) || !children(array).eq([name, size]) {
        return None;
    }
    let count = array_size(size, src)?;
    let signature = signature(t, params, src, dialect)?;
    let items = children(list).collect::<Vec<_>>();
    if items.len() != count {
        return None;
    }
    // Flat ordinary positional initializers only; no designated/nested
    // fields, casts, calls or additional non-literal operands.
    let mut ids = Vec::new();
    let mut seen = BTreeSet::new();
    for item in items {
        let id = match item.kind() {
            "identifier" => item,
            "pointer_expression"
                if item
                    .child_by_field_name("operator")
                    .is_some_and(|o| o.kind() == "&")
                    && punctuation(item, &["&"]) =>
            {
                let a = item.child_by_field_name("argument")?;
                if !children(item).eq([a]) {
                    return None;
                }
                a
            }
            _ => return None,
        };
        if id.kind() != "identifier" || !ident(text(id, src)) || !seen.insert(text(id, src)) {
            return None;
        }
        ids.push(id);
    }
    Some((signature, ids))
}
fn collect(f: &GraphFile, root: Node<'_>, src: &str, dialect: Dialect) -> Option<Vec<Value>> {
    let mut top = children(root);
    let include = top.next()?;
    if include.kind() != "preproc_include" {
        return None;
    }
    let literal = text(include.child_by_field_name("path")?, src);
    let name = literal.strip_prefix('"')?.strip_suffix('"')?;
    if !matches!(name.rsplit_once('.'), Some((stem, ext)) if ident(stem) && match dialect { Dialect::C => ext == "h", Dialect::Cpp => matches!(ext,"hpp"|"hxx"|"hh") })
    {
        return None;
    }
    let header = Path::new(&f.path).with_file_name(name).to_str()?.to_owned();
    let mut selected = None;
    for item in top {
        match item.kind() {
            "declaration" if selected.is_none() => {
                selected = Some(typed_array(item, src, dialect)?)
            }
            "function_definition"
                if sig(item, src, dialect).is_some_and(|(_, signature)| signature.primitive()) =>
            {
                ()
            }
            _ => return None,
        }
    }
    let (signature, ids) = selected?;
    let mut extra_preprocessor = false;
    walk(root, |n| {
        if n.kind().starts_with("preproc_") && n != include {
            extra_preprocessor = true;
        }
    });
    // preproc_include may contain a named path node, not other preproc nodes.
    if extra_preprocessor {
        return None;
    }
    let mut owners = f
        .nodes
        .iter()
        .filter(|n| n.kind == "file" && n.file_path == f.path && n.language == f.language);
    let owner = owners.next()?;
    if owners.next().is_some() || f.nodes.iter().filter(|n| n.id == owner.id).count() != 1 {
        return None;
    }
    let refs = References::of(f, "function_ref", src);
    let mut out = Vec::new();
    for id in ids {
        let spelling = text(id, src);
        let raw = refs.at(id, spelling)?;
        if raw.from_node_id != owner.id
            || raw.scip_symbol.is_some()
            || !raw.candidates.is_empty()
            || raw.source_file_path.as_ref().is_some_and(|p| p != &f.path)
        {
            return None;
        }
        out.push(Value {
            call: Call {
                dialect,
                header: header.clone(),
                name: spelling.into(),
                signature: signature.clone(),
                site: Site::new(f, raw),
            },
            raw_key: crate::resolution::callback_key(raw),
        });
    }
    Some(out)
}
