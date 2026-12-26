//! Typed, fixed, file-scope function-pointer initializer values. This is a
//! declared function VALUE, never a dispatch/call or inferred pointer flow.
use super::*;

const MAX_SLOTS: usize = 32;
const MAX_ARGS: usize = 16;
const MAX_SITES: usize = 1024;

pub(super) struct Value {
    pub(super) call: Call,
    pub(super) raw_key: String,
    pub(super) implicit_tag: Option<String>,
    pub(super) local_typedef: Option<String>,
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
fn array_extent(array: Node<'_>, name: Node<'_>, list: Node<'_>, src: &str) -> Option<usize> {
    if array.kind() != "array_declarator"
        || name.kind() != "identifier"
        || !ident(text(name, src))
        || !punctuation(array, &["[", "]"])
        || list.kind() != "initializer_list"
    {
        return None;
    }
    match array.child_by_field_name("size") {
        Some(size) if children(array).eq([name, size]) => array_size(size, src),
        None if children(array).eq([name]) => {
            let count = children(list).take(MAX_SLOTS + 1).count();
            (count <= MAX_SLOTS && positional_list(list, count)).then_some(count)
        }
        _ => None,
    }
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
/// One exact ordinary pointer typedef in the same translation unit, not an
/// alias chain or a function type awaiting an additional pointer declarator.
struct LocalTypedef<'s> {
    name: &'s str,
    signature: Signature,
}
fn local_typedef<'s>(d: Node<'_>, src: &'s str, dialect: Dialect) -> Option<LocalTypedef<'s>> {
    let t = d.child_by_field_name("type")?;
    let fun = d.child_by_field_name("declarator")?;
    if d.kind() != "type_definition"
        || !children(d).eq([t, fun])
        || !punctuation(d, &["typedef", ";"])
    {
        return None;
    }
    let (name, signature) = pointer_signature(t, fun, src, dialect, "type_identifier")?;
    Some(LocalTypedef {
        name: text(name, src),
        signature,
    })
}
/// Same-unit C address-cast ambiguity is admitted only by the identical
/// primitive pointer typedef / static provider signature authority.
pub(crate) fn same_tu_c_cast_types(
    alias_decl: Node<'_>,
    provider: Node<'_>,
    src: &str,
    alias_name: &str,
    provider_name: &str,
) -> bool {
    let Some(alias) = local_typedef(alias_decl, src, Dialect::C) else {
        return false;
    };
    if alias.name != alias_name || provider.kind() != "function_definition" {
        return false;
    }
    let Some(t) = provider.child_by_field_name("type") else {
        return false;
    };
    let Some(f) = provider.child_by_field_name("declarator") else {
        return false;
    };
    let Some(body) = provider.child_by_field_name("body") else {
        return false;
    };
    let Some(storage) = children(provider).next() else {
        return false;
    };
    if storage.kind() != "storage_class_specifier"
        || text(storage, src) != "static"
        || !children(provider).eq([storage, t, f, body])
        || !punctuation(provider, &[])
        || f.kind() != "function_declarator"
        || body.kind() != "compound_statement"
    {
        return false;
    }
    let Some(id) = f.child_by_field_name("declarator") else {
        return false;
    };
    let Some(params) = f.child_by_field_name("parameters") else {
        return false;
    };
    id.kind() == "identifier"
        && text(id, src) == provider_name
        && ident(provider_name)
        && children(f).eq([id, params])
        && punctuation(f, &[])
        && signature(t, params, src, Dialect::C).is_some_and(|s| s == alias.signature)
}
fn exact_typedef_use(n: Node<'_>, alias: &LocalTypedef<'_>, src: &str) -> bool {
    n.kind() == "type_identifier"
        && text(n, src) == alias.name
        && children(n).next().is_none()
        && punctuation(n, &[])
}
fn typedef_array<'t>(
    d: Node<'t>,
    alias: &LocalTypedef<'_>,
    src: &str,
) -> Option<(Signature, Vec<Node<'t>>)> {
    let t = d.child_by_field_name("type")?;
    let init = d.child_by_field_name("declarator")?;
    let array = init.child_by_field_name("declarator")?;
    let list = init.child_by_field_name("value")?;
    let name = array.child_by_field_name("declarator")?;
    if d.kind() != "declaration"
        || !exact_typedef_use(t, alias, src)
        || !children(d).eq([t, init])
        || !punctuation(d, &[";"])
        || init.kind() != "init_declarator"
        || !children(init).eq([array, list])
        || !punctuation(init, &["="])
        || text(name, src) == alias.name
    {
        return None;
    }
    let count = array_extent(array, name, list, src)?;
    if !positional_list(list, count) {
        return None;
    }
    Some((
        alias.signature.clone(),
        array_values(list, count, src, &[alias.name, text(name, src)])?,
    ))
}
fn array_values<'t>(
    list: Node<'t>,
    count: usize,
    src: &str,
    forbidden: &[&str],
) -> Option<Vec<Node<'t>>> {
    let items = children(list).take(MAX_SLOTS + 1).collect::<Vec<_>>();
    if items.len() != count {
        return None;
    }
    let mut ids = Vec::new();
    let mut seen = BTreeSet::new();
    for item in items {
        let id = callback_identifier(item, src)?;
        let spelling = text(id, src);
        if forbidden.contains(&spelling) || !seen.insert(spelling) {
            return None;
        }
        ids.push(id);
    }
    Some(ids)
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
    if !children(ptr).eq([array]) {
        return None;
    }
    let name = array.child_by_field_name("declarator")?;
    let count = array_extent(array, name, list, src)?;
    let signature = signature(t, params, src, dialect)?;
    // Flat ordinary positional initializers only; no designated/nested
    // fields, casts, calls or additional non-literal operands.
    Some((signature, array_values(list, count, src, &[])?))
}
/// C-family positional registration table with a local, complete two-field
/// struct. Only an independently checked immediately preceding local pointer
/// typedef may stand in for the callback field; never infer layout from labels.
fn struct_table<'t>(
    structure: Node<'t>,
    table: Node<'t>,
    src: &str,
    dialect: Dialect,
    alias: Option<&LocalTypedef<'_>>,
) -> Option<(Signature, Vec<Node<'t>>, Option<String>)> {
    let tag = structure.child_by_field_name("name")?;
    let fields = structure.child_by_field_name("body")?;
    if structure.kind() != "struct_specifier"
        || tag.kind() != "type_identifier"
        || !ident(text(tag, src))
        || fields.kind() != "field_declaration_list"
        || !children(structure).eq([tag, fields])
        || !punctuation(structure, &["struct"])
        || !punctuation(fields, &["{", "}"])
    {
        return None;
    }
    let members = children(fields).collect::<Vec<_>>();
    let [label, callback] = members.as_slice() else {
        return None;
    };
    if label.kind() != "field_declaration" || callback.kind() != "field_declaration" {
        return None;
    }
    let label_id = label_field(*label, src)?;
    let (callback_id, signature) = match alias {
        Some(alias) => typedef_field(*callback, alias, src)?,
        None => callback_field(*callback, src, dialect)?,
    };
    if alias.is_some_and(|alias| text(tag, src) == alias.name || text(label_id, src) == alias.name) {
        return None;
    }
    if text(label_id, src) == text(callback_id, src) {
        return None;
    }
    let (name, list, count, implicit) = table_initializer(table, tag, src, dialect)?;
    if alias.is_some_and(|alias| text(name, src) == alias.name) {
        return None;
    }
    let rows = children(list).take(MAX_SLOTS + 1).collect::<Vec<_>>();
    if rows.len() != count || !positional_list(list, rows.len()) {
        return None;
    }
    let mut ids = Vec::new();
    let mut seen = BTreeSet::new();
    for row in rows {
        let values = children(row).collect::<Vec<_>>();
        let [label, value] = values.as_slice() else {
            return None;
        };
        if row.kind() != "initializer_list" || !positional_list(row, 2) {
            return None;
        }
        // No encoding prefixes, escapes, concatenation or macro expressions.
        let spelling = text(*label, src).strip_prefix('"')?.strip_suffix('"')?;
        if label.kind() != "string_literal"
            || spelling.is_empty()
            || !spelling
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            return None;
        }
        let id = callback_identifier(*value, src)?;
        if text(id, src) == text(name, src)
            || alias.is_some_and(|alias| text(id, src) == alias.name)
            || !seen.insert(text(id, src))
        {
            return None;
        }
        ids.push(id);
    }
    Some((signature, ids, implicit.then(|| text(tag, src).to_owned())))
}
fn label_field<'t>(label: Node<'t>, src: &str) -> Option<Node<'t>> {
    // const char *label; only one unqualified pointer and a distinct field.
    let label_ty = label.child_by_field_name("type")?;
    let label_ptr = label.child_by_field_name("declarator")?;
    let label_fields = children(label).collect::<Vec<_>>();
    let [qualifier, ty, ptr] = label_fields.as_slice() else {
        return None;
    };
    let label_id = label_ptr.child_by_field_name("declarator")?;
    if qualifier.kind() != "type_qualifier"
        || text(*qualifier, src) != "const"
        || *ty != label_ty
        || label_ty.kind() != "primitive_type"
        || text(label_ty, src) != "char"
        || *ptr != label_ptr
        || label_ptr.kind() != "pointer_declarator"
        || label_id.kind() != "field_identifier"
        || !ident(text(label_id, src))
        || !children(label_ptr).eq([label_id])
        || !punctuation(label_ptr, &["*"])
        || !punctuation(label, &[";"])
    {
        return None;
    }
    Some(label_id)
}
fn typedef_field<'t>(
    field: Node<'t>,
    alias: &LocalTypedef<'_>,
    src: &str,
) -> Option<(Node<'t>, Signature)> {
    let t = field.child_by_field_name("type")?;
    let id = field.child_by_field_name("declarator")?;
    if !exact_typedef_use(t, alias, src)
        || id.kind() != "field_identifier"
        || !ident(text(id, src))
        || text(id, src) == alias.name
        || !children(field).eq([t, id])
        || !punctuation(field, &[";"])
    {
        return None;
    }
    Some((id, alias.signature.clone()))
}
fn callback_field<'t>(
    callback: Node<'t>,
    src: &str,
    dialect: Dialect,
) -> Option<(Node<'t>, Signature)> {
    let result_ty = callback.child_by_field_name("type")?;
    let fun = callback.child_by_field_name("declarator")?;
    if !children(callback).eq([result_ty, fun]) || !punctuation(callback, &[";"]) {
        return None;
    }
    pointer_signature(result_ty, fun, src, dialect, "field_identifier")
}
fn pointer_signature<'t>(
    result_ty: Node<'t>,
    fun: Node<'t>,
    src: &str,
    dialect: Dialect,
    identifier_kind: &str,
) -> Option<(Node<'t>, Signature)> {
    // Shared proof of void|int (*identifier)(int,...), preserving the
    // distinction between a field identifier and a declared typedef name.
    let parens = fun.child_by_field_name("declarator")?;
    let params = fun.child_by_field_name("parameters")?;
    let pointer = parens.named_child(0)?;
    let id = pointer.child_by_field_name("declarator")?;
    if fun.kind() != "function_declarator"
        || !children(fun).eq([parens, params])
        || !punctuation(fun, &[])
        || parens.kind() != "parenthesized_declarator"
        || !children(parens).eq([pointer])
        || !punctuation(parens, &["(", ")"])
        || pointer.kind() != "pointer_declarator"
        || !children(pointer).eq([id])
        || !punctuation(pointer, &["*"])
        || id.kind() != identifier_kind
        || !ident(text(id, src))
    {
        return None;
    }
    Some((id, signature(result_ty, params, src, dialect)?))
}
fn table_declaration_shape(
    table: Node<'_>,
    storage: Node<'_>,
    ty: Node<'_>,
    init: Node<'_>,
    src: &str,
) -> bool {
    let parts: Vec<_> = children(table).collect();
    let is_const = |n: Node<'_>| {
        n.kind() == "type_qualifier" && text(n, src) == "const" && children(n).next().is_none()
    };
    match parts.as_slice() {
        [s, t, d] => [*s, *t, *d] == [storage, ty, init],
        [s, q, t, d] if is_const(*q) => [*s, *t, *d] == [storage, ty, init],
        [s, t, q, d] if is_const(*q) => [*s, *t, *d] == [storage, ty, init],
        _ => false,
    }
}
fn table_initializer<'t>(
    table: Node<'t>,
    tag: Node<'t>,
    src: &str,
    dialect: Dialect,
) -> Option<(Node<'t>, Node<'t>, usize, bool)> {
    // A single, explicitly static, optionally const fixed array of that same
    // complete local tag. C++ permits the exact injected class name as well as
    // explicit struct spelling; the shared header gate checks name hiding.
    let table_ty = table.child_by_field_name("type")?;
    let init = table.child_by_field_name("declarator")?;
    let storage = children(table).next()?;
    let implicit = match table_ty.kind() {
        "struct_specifier" => {
            let reference_tag = table_ty.child_by_field_name("name")?;
            if reference_tag.kind() != "type_identifier"
                || text(reference_tag, src) != text(tag, src)
                || !children(table_ty).eq([reference_tag])
                || !punctuation(table_ty, &["struct"])
            {
                return None;
            }
            false
        }
        "type_identifier"
            if dialect == Dialect::Cpp
                && text(table_ty, src) == text(tag, src)
                && children(table_ty).next().is_none()
                && punctuation(table_ty, &[]) =>
        {
            true
        }
        _ => return None,
    };
    let array = init.child_by_field_name("declarator")?;
    let list = init.child_by_field_name("value")?;
    let name = array.child_by_field_name("declarator")?;
    if table.kind() != "declaration"
        || storage.kind() != "storage_class_specifier"
        || text(storage, src) != "static"
        || !table_declaration_shape(table, storage, table_ty, init, src)
        || !punctuation(table, &[";"])
        || init.kind() != "init_declarator"
        || !children(init).eq([array, list])
        || !punctuation(init, &["="])
        || (implicit && text(name, src) == text(tag, src))
    {
        return None;
    }
    Some((name, list, array_extent(array, name, list, src)?, implicit))
}
fn positional_list(list: Node<'_>, count: usize) -> bool {
    if count == 0 {
        return false;
    }
    let mut separators = vec!["{"];
    separators.extend(std::iter::repeat_n(",", count - 1));
    separators.push("}");
    if punctuation(list, &separators) {
        return true;
    }
    separators.insert(separators.len() - 1, ",");
    punctuation(list, &separators)
}
fn callback_identifier<'t>(item: Node<'t>, src: &str) -> Option<Node<'t>> {
    let id = match item.kind() {
        "identifier" => item,
        "pointer_expression"
            if item
                .child_by_field_name("operator")
                .is_some_and(|o| o.kind() == "&")
                && punctuation(item, &["&"]) =>
        {
            let argument = item.child_by_field_name("argument")?;
            if !children(item).eq([argument]) {
                return None;
            }
            argument
        }
        _ => return None,
    };
    (id.kind() == "identifier" && ident(text(id, src))).then_some(id)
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
    let mut top = top.peekable();
    // Deliberately adjacent to the admitted include and selected declaration.
    // A second alias, other intervening declaration or opaque use abstains.
    let alias = if top.peek().is_some_and(|n| n.kind() == "type_definition") {
        Some(local_typedef(top.next()?, src, dialect)?)
    } else {
        None
    };
    if top.peek().is_some_and(|n| n.kind() == "struct_specifier") {
        let structure = top.next()?;
        selected = Some(struct_table(
            structure,
            top.next()?,
            src,
            dialect,
            alias.as_ref(),
        )?);
    } else if let Some(alias) = &alias {
        let (signature, ids) = typedef_array(top.next()?, alias, src)?;
        selected = Some((signature, ids, None));
    }
    for item in top {
        match item.kind() {
            "declaration" if selected.is_none() => {
                let (signature, ids) = typed_array(item, src, dialect)?;
                selected = Some((signature, ids, None))
            }
            "function_definition"
                if sig(item, src, dialect).is_some_and(|(name, signature)| {
                    signature.primitive() && !alias.as_ref().is_some_and(|alias| name == alias.name)
                }) =>
            {
                ()
            }
            _ => return None,
        }
    }
    let (signature, ids, implicit_tag) = selected?;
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
            implicit_tag: implicit_tag.clone(),
            local_typedef: alias.as_ref().map(|alias| alias.name.to_owned()),
        });
    }
    Some(out)
}
