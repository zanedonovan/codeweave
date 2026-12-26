//! Direct global sort-family and shutdown callback values after one certified source-local load.
//! No autoload, include_path, runtime invocation or arbitrary pointer flow.
use super::*;

const MAX_FILES: usize = 4096;
const MAX_DEFINITIONS: usize = 16_384;
const MAX_UNIT_BYTES: usize = 128 * 1024;
const MAX_FUNCTIONS: usize = 128;
const MAX_SITES: usize = 1024;
#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum CallbackKind {
    Usort,
    Uasort,
    Uksort,
    Shutdown,
}
impl CallbackKind {
    fn builtin(self) -> &'static str {
        match self {
            Self::Usort => "usort",
            Self::Uasort => "uasort",
            Self::Uksort => "uksort",
            Self::Shutdown => "register_shutdown_function",
        }
    }
    fn basis(self) -> &'static str {
        match self {
            Self::Usort => "php-dir-literal-usort-callback",
            Self::Uasort => "php-dir-literal-uasort-callback",
            Self::Uksort => "php-dir-literal-uksort-callback",
            Self::Shutdown => "php-dir-literal-shutdown-callback",
        }
    }
    fn accepts_provider(self, n: Node, s: &str) -> bool {
        match self {
            Self::Usort | Self::Uasort | Self::Uksort => comparator(n, s),
            Self::Shutdown => zero_void_function(n, s),
        }
    }
}
const KINDS: [CallbackKind; 4] = [
    CallbackKind::Usort,
    CallbackKind::Uasort,
    CallbackKind::Uksort,
    CallbackKind::Shutdown,
];

#[derive(Default)]
pub(super) struct Evidence {
    rejected: bool,
    files: usize,
    definitions: usize,
    paths: BTreeMap<String, usize>,
    names: BTreeMap<String, usize>,
    providers: BTreeMap<String, Provider>,
    sites: Vec<Site>,
}
struct Provider {
    path: String,
    functions: BTreeMap<(CallbackKind, String), String>,
}
struct Site {
    path: String,
    file: String,
    include: (u32, u32),
    raw: Reference,
    kind: CallbackKind,
}
fn ident(s: &str) -> bool {
    let mut b = s.bytes();
    b.next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && b.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
fn coord(n: Node, s: &str) -> (u32, u32) {
    let p = n.start_position();
    (
        p.row as u32 + 1,
        s[n.start_byte() - p.column..n.start_byte()]
            .encode_utf16()
            .count() as u32,
    )
}
fn file_owner(f: &GraphFile) -> Option<&str> {
    let n = exact_one(
        f.nodes
            .iter()
            .filter(|n| n.kind == "file" && n.file_path == f.path && n.language == "php"),
    )?;
    (f.nodes.iter().filter(|v| v.id == n.id).count() == 1).then_some(n.id.as_str())
}
fn function_id<'g>(
    f: &'g GraphFile,
    sites: &Sites<'g>,
    file: &str,
    n: Node,
    s: &str,
) -> Option<&'g str> {
    let name = atom(n, "name", s)?;
    let id = sites.id(n, s)?;
    let v = exact_one(f.nodes.iter().filter(|v| v.id == id))?;
    let parent = exact_one(
        f.edges
            .iter()
            .filter(|e| e.kind == "contains" && e.target == id),
    )?;
    (v.kind == "function"
        && v.language == "php"
        && v.file_path == f.path
        && v.name == name
        && v.qualified_name == name
        && parent.source == file)
        .then_some(id)
}
fn plain_function(n: Node) -> bool {
    n.kind() == "function_definition"
        && n.child_by_field_name("attributes").is_none()
        && !children(n).any(|c| c.kind() == "reference_modifier")
        && n.child_by_field_name("body")
            .is_some_and(|b| b.kind() == "compound_statement")
}
fn primitive(n: Node, s: &str, ty: &str) -> bool {
    n.kind() == "primitive_type" && text(n, s) == ty
}
fn parameter<'s>(n: Node, s: &'s str, ty: Option<&str>) -> Option<&'s str> {
    if n.kind() != "simple_parameter"
        || ["attributes", "default_value", "reference_modifier"]
            .iter()
            .any(|k| n.child_by_field_name(k).is_some())
    {
        return None;
    }
    match (n.child_by_field_name("type"), ty) {
        (None, None) => (),
        (Some(t), Some(k)) if primitive(t, s, k) => (),
        _ => return None,
    }
    let v = n.child_by_field_name("name")?;
    let leaf = exact_one(children(v))?;
    let spelling = text(v, s);
    (v.kind() == "variable_name"
        && leaf.kind() == "name"
        && ident(text(leaf, s))
        && spelling.strip_prefix('$') == Some(text(leaf, s)))
    .then_some(spelling)
}
fn comparator(n: Node, s: &str) -> bool {
    (|| {
        if !plain_function(n)
            || !n
                .child_by_field_name("return_type")
                .is_some_and(|t| primitive(t, s, "int"))
        {
            return None;
        }
        let ps = children(n.child_by_field_name("parameters")?)
            .take(3)
            .collect::<Vec<_>>();
        let [a, b] = ps.as_slice() else {
            return None;
        };
        let a = parameter(*a, s, None)?;
        let b = parameter(*b, s, None)?;
        (a != b).then_some(())
    })()
    .is_some()
}
fn zero_void_function(n: Node, s: &str) -> bool {
    plain_function(n)
        && n.child_by_field_name("parameters")
            .is_some_and(|p| children(p).next().is_none())
        && n.child_by_field_name("return_type")
            .is_some_and(|t| primitive(t, s, "void"))
}
fn argument(n: Node<'_>) -> Option<Node<'_>> {
    if n.kind() != "argument"
        || n.child_by_field_name("name").is_some()
        || n.child_by_field_name("reference_modifier").is_some()
    {
        return None;
    }
    exact_one(children(n))
}
fn sort_callback<'t, 's>(n: Node<'t>, s: &'s str) -> Option<(CallbackKind, Node<'t>, &'s str)> {
    if !plain_function(n) {
        return None;
    }
    let p = exact_one(children(n.child_by_field_name("parameters")?))?;
    let items = parameter(p, s, Some("array"))?;
    let stmt = children(n.child_by_field_name("body")?).next()?;
    if stmt.kind() != "expression_statement" {
        return None;
    }
    let call = exact_one(children(stmt))?;
    if call.kind() != "function_call_expression" {
        return None;
    }
    let callee = call.child_by_field_name("function")?;
    if callee.kind() != "name" {
        return None;
    }
    let kind = match text(callee, s) {
        "usort" => CallbackKind::Usort,
        "uasort" => CallbackKind::Uasort,
        "uksort" => CallbackKind::Uksort,
        _ => return None,
    };
    let args = children(call.child_by_field_name("arguments")?)
        .take(3)
        .collect::<Vec<_>>();
    let [a, b] = args.as_slice() else {
        return None;
    };
    let a = argument(*a)?;
    let b = argument(*b)?;
    if a.kind() != "variable_name" || text(a, s) != items {
        return None;
    }
    let (quote, name) = literal_callback(b, s)?;
    Some((kind, quote, name))
}
fn literal_callback<'t, 's>(quote: Node<'t>, s: &'s str) -> Option<(Node<'t>, &'s str)> {
    if quote.kind() != "string" {
        return None;
    }
    let v = exact_one(children(quote)).filter(|n| n.kind() == "string_content")?;
    let name = text(v, s);
    (name.len() <= 128
        && ident(name)
        && text(quote, s)
            .strip_prefix('\'')
            .and_then(|v| v.strip_suffix('\''))
            == Some(name))
    .then_some((quote, name))
}
fn shutdown_callback<'t, 's>(n: Node<'t>, s: &'s str) -> Option<(Node<'t>, &'s str)> {
    if !zero_void_function(n, s) {
        return None;
    }
    let stmt = children(n.child_by_field_name("body")?).next()?;
    if stmt.kind() != "expression_statement" {
        return None;
    }
    let call = exact_one(children(stmt))?;
    if call.kind() != "function_call_expression" {
        return None;
    }
    let callee = call.child_by_field_name("function")?;
    if callee.kind() != "name" || text(callee, s) != CallbackKind::Shutdown.builtin() {
        return None;
    }
    let arg = exact_one(children(call.child_by_field_name("arguments")?))?;
    literal_callback(argument(arg)?, s)
}
fn callback<'t, 's>(n: Node<'t>, s: &'s str) -> Option<(CallbackKind, Node<'t>, &'s str)> {
    sort_callback(n, s).or_else(|| {
        shutdown_callback(n, s).map(|(quote, name)| (CallbackKind::Shutdown, quote, name))
    })
}
fn distinct_functions(fs: &[Node], s: &str) -> bool {
    let mut names = BTreeSet::new();
    fs.iter().all(|n| {
        n.kind() == "function_definition"
            && atom(*n, "name", s).is_some_and(|v| ident(v) && names.insert(key(v)))
    })
}
impl Evidence {
    pub(super) fn reject(&mut self) {
        self.rejected = true;
        self.providers.clear();
        self.sites.clear();
        self.names.clear();
        self.paths.clear();
    }
    pub(super) fn file(&mut self, f: &GraphFile) {
        if self.rejected {
            return;
        }
        self.files += 1;
        if self.files > MAX_FILES || !f.diagnostics.is_empty() {
            self.reject();
            return;
        }
        *self.paths.entry(key(&f.path)).or_default() += 1;
    }
    pub(super) fn observe(&mut self, n: Node, s: &str) {
        if self.rejected || n.kind() != "function_definition" {
            return;
        }
        self.definitions += 1;
        let Some(name) = atom(n, "name", s) else {
            self.reject();
            return;
        };
        if self.definitions > MAX_DEFINITIONS || name.len() > 1024 {
            self.reject();
            return;
        }
        if ident(name) {
            *self.names.entry(key(name)).or_default() += 1;
        }
    }
    pub(super) fn scan(&mut self, f: &GraphFile, s: &str, root: Node) {
        if self.rejected || s.len() > MAX_UNIT_BYTES || !f.path.ends_with(".php") {
            return;
        }
        let Some(file) = file_owner(f) else {
            return;
        };
        let mut top = children(root);
        let Some(tag) = top.next() else {
            return;
        };
        if tag.kind() != "php_tag" || text(tag, s) != "<?php" {
            return;
        }
        let rest = top.take(MAX_FUNCTIONS + 2).collect::<Vec<_>>();
        let Some((first, tail)) = rest.split_first() else {
            return;
        };
        let anchors = Sites::new(f, s);
        if rest.len() <= MAX_FUNCTIONS && distinct_functions(&rest, s) {
            let mut functions = BTreeMap::new();
            for n in &rest {
                let (Some(name), Some(id)) = (
                    atom(*n, "name", s),
                    function_id(f, &anchors, file, *n, s),
                ) else {
                    continue;
                };
                for kind in KINDS {
                    if kind.accepts_provider(*n, s) {
                        functions.insert((kind, key(name)), id.to_string());
                    }
                }
            }
            if !functions.is_empty()
                && self
                    .providers
                    .insert(
                        file.into(),
                        Provider {
                            path: f.path.clone(),
                            functions,
                        },
                    )
                    .is_some()
            {
                self.reject();
            }
            return;
        }
        if tail.len() > MAX_FUNCTIONS
            || !distinct_functions(tail, s)
            || first.kind() != "expression_statement"
        {
            return;
        }
        let Some(inc) = exact_one(children(*first)) else {
            return;
        };
        if inc.kind() != "require_once_expression" {
            return;
        }
        // Destination authority is the existing anchored import edge, joined in apply.
        let include = coord(inc, s);
        let raw_positions = crate::lexical::reference_positions(
            s,
            f.references
                .iter()
                .enumerate()
                .filter(|(_, r)| r.reference_kind == "function_ref"),
        );
        for n in tail {
            let Some((kind, quote, name)) = callback(*n, s) else {
                continue;
            };
            let Some(owner) = function_id(f, &anchors, file, *n, s) else {
                continue;
            };
            let Some((i, _)) = exact_one(
                raw_positions
                    .iter()
                    .filter(|(_, b)| *b == quote.start_byte()),
            ) else {
                continue;
            };
            let r = &f.references[*i];
            if r.from_node_id != owner
                || r.reference_name != name
                || r.scip_symbol.is_some()
                || !r.candidates.is_empty()
                || r.source_file_path.as_ref().is_some_and(|p| p != &f.path)
            {
                continue;
            }
            if self.sites.len() == MAX_SITES {
                self.reject();
                return;
            }
            self.sites.push(Site {
                path: f.path.clone(),
                file: file.into(),
                include,
                raw: r.clone(),
                kind,
            });
        }
    }
    pub(super) fn apply(
        self,
        covered: &BTreeSet<&str>,
        enabled: bool,
        out: &mut BTreeMap<String, Vec<Edge>>,
    ) {
        if self.rejected || !enabled {
            return;
        }
        let unique_path = |p: &str| self.paths.get(&key(p)) == Some(&1);
        for site in self.sites {
            if covered.contains(site.path.as_str())
                || !unique_path(&site.path)
                || self.names.contains_key(site.kind.builtin())
            {
                continue;
            }
            let name = key(&site.raw.reference_name);
            if self.names.get(&name) != Some(&1) {
                continue;
            }
            let Some(anchor) = out.get(&site.path).and_then(|es| {
                exact_one(es.iter().filter(|e| {
                    e.kind == "imports"
                        && e.metadata["basis"] == "php-dir-literal"
                        && e.source == site.file
                        && (e.line, e.column) == (Some(site.include.0), Some(site.include.1))
                }))
            }) else {
                continue;
            };
            let Some(dst) = self.providers.get(&anchor.target) else {
                continue;
            };
            if dst.path == site.path
                || covered.contains(dst.path.as_str())
                || !unique_path(&dst.path)
            {
                continue;
            }
            let Some(target) = dst.functions.get(&(site.kind, name)) else {
                continue;
            };
            let mut e = edge(&site.raw, target, site.kind.basis());
            e.kind = "references".into();
            e.metadata["fnRef"] = true.into();
            e.metadata["refKey"] = crate::resolution::callback_key(&site.raw).into();
            out.entry(site.path).or_default().push(e);
        }
    }
}
