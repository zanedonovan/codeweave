//! Bounded Kotlin legacy bridge source witnesses; no installed module or runtime proof.
use super::*;

const BASE: &str = "ReactContextBaseJavaModule";
const CONTEXT: &str = "ReactApplicationContext";
const METHOD: &str = "ReactMethod";
const CALLBACK: &str = "Callback";
const BRIDGE: &str = "com.facebook.react.bridge.";
const RESERVED: [&str; 6] = [BASE, CONTEXT, METHOD, CALLBACK, "String", "Unit"];
const SDK_TYPES: [&str; 12] = [
    "com.facebook.react.bridge.ReactContextBaseJavaModule",
    "com.facebook.react.bridge.ReactApplicationContext",
    "com.facebook.react.bridge.ReactMethod",
    "com.facebook.react.bridge.Callback",
    "com.facebook.react.bridge.NativeModule",
    "com.facebook.react.ReactPackage",
    "com.facebook.react.uimanager.ViewManager",
    "java.util.List",
    "java.util.Collections",
    "kotlin.String",
    "kotlin.Unit",
    "java.lang.String",
];

fn only(n: Node<'_>) -> Option<Node<'_>> {
    let mut it = kids(n);
    let first = it.next()?;
    it.next().is_none().then_some(first)
}
fn ascii_ident(s: &str) -> bool {
    let mut b = s.bytes();
    b.next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && b.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
fn atom(s: &str) -> Option<&str> {
    let s = s
        .strip_prefix('\x60')
        .and_then(|v| v.strip_suffix('\x60'))
        .unwrap_or(s);
    ascii_ident(s).then_some(s)
}
fn dotted(s: &str) -> Option<String> {
    Some(
        s.split('.')
            .map(atom)
            .collect::<Option<Vec<_>>>()?
            .join("."),
    )
}
fn token_kinds(n: Node<'_>) -> Vec<&str> {
    let mut walk = n.walk();
    n.children(&mut walk)
        .filter(|x| !x.is_extra())
        .map(|x| x.kind())
        .collect()
}
fn simple_type(n: Node<'_>, src: &str, want: &str) -> bool {
    n.kind() == "user_type"
        && only(n).is_some_and(|v| v.kind() == "type_identifier" && t(v, src) == want)
}
fn plain_parameter<'a>(n: Node<'_>, src: &'a str, kind: &str, ty: &str) -> Option<&'a str> {
    if n.kind() != kind || token_kinds(n) != ["simple_identifier", ":", "user_type"] {
        return None;
    }
    let mut cs = kids(n);
    let name = t(cs.next()?, src);
    (ascii_ident(name) && simple_type(cs.next()?, src, ty) && cs.next().is_none()).then_some(name)
}
fn name<'a>(n: Node<'_>, src: &'a str) -> Option<&'a str> {
    let v = t(find(n, "simple_identifier")?, src);
    ascii_ident(v).then_some(v)
}
fn modifiers(n: Node<'_>, src: &str, allowed: &[&str], required: &[&str]) -> bool {
    let mut got = BTreeSet::new();
    if let Some(mods) = find(n, "modifiers") {
        for m in kids(mods) {
            let v = t(m, src);
            if !allowed.contains(&v) || !got.insert(v) {
                return false;
            }
        }
    }
    required.iter().all(|v| got.contains(v))
}
fn literal_name(m: Node<'_>, src: &str) -> Option<String> {
    let b = find(m, "function_body")?;
    let x = only(b)?;
    let v = if x.kind() == "statements" {
        let ret = only(x)?;
        if ret.kind() != "jump_expression" || ret.child(0)?.kind() != "return" {
            return None;
        }
        only(ret)?
    } else {
        x
    };
    if v.kind() != "string_literal" {
        return None;
    }
    string(v, src).filter(|s| ascii_ident(s))
}
fn plain_get_name(m: Node<'_>, src: &str) -> Option<String> {
    if !modifiers(m, src, &["public", "final", "override"], &["override"])
        || name(m, src)? != "getName"
    {
        return None;
    }
    let cs: Vec<_> = kids(m).collect();
    let [mods, id, params, ty, body] = cs.as_slice() else {
        return None;
    };
    if mods.kind() != "modifiers"
        || id.kind() != "simple_identifier"
        || params.kind() != "function_value_parameters"
        || token_kinds(*params) != ["(", ")"]
        || !simple_type(*ty, src, "String")
        || body.kind() != "function_body"
        || token_kinds(*body) != ["=", "string_literal"]
    {
        return None;
    }
    literal_name(m, src)
}
// The SDK reflects Method.getName(), not the Kotlin source spelling. An
// otherwise ineligible @JvmName method may compete at an eligible export name.
fn jvm_alias(m: Node<'_>, src: &str) -> Result<Option<String>, ()> {
    let mut alias = None;
    let Some(mods) = find(m, "modifiers") else {
        return Ok(None);
    };
    for a in kids(mods).filter(|n| n.kind() == "annotation") {
        let Some(form) = only(a) else {
            return Err(());
        };
        let ty = if form.kind() == "constructor_invocation" {
            find(form, "user_type")
        } else {
            Some(form)
        };
        let Some(ty) = ty else {
            continue;
        };
        // The terminal Kotlin type atom is the annotation's spelling after
        // backtick normalization, independent of qualification trivia.
        if kids(ty)
            .filter(|n| n.kind() == "type_identifier")
            .last()
            .and_then(|n| atom(t(n, src)))
            != Some("JvmName")
        {
            continue;
        }
        if alias.is_some() {
            return Err(());
        }
        let lit = find(form, "value_arguments")
            .and_then(only)
            .filter(|v| v.kind() == "value_argument")
            .and_then(only)
            .filter(|v| v.kind() == "string_literal")
            .ok_or(())?;
        alias = Some(string(lit, src).filter(|s| ascii_ident(s)).ok_or(())?);
    }
    Ok(alias)
}
fn annotated_export(m: Node<'_>, src: &str, callback_imported: bool) -> Option<String> {
    if !modifiers(
        m,
        src,
        &["@ReactMethod", "@ReactMethod()", "public", "final"],
        &[],
    ) {
        return None;
    }
    let mods = find(m, "modifiers")?;
    let annotations: Vec<_> = kids(mods).filter(|v| v.kind() == "annotation").collect();
    let [a] = annotations.as_slice() else {
        return None;
    };
    if !matches!(t(*a, src), "@ReactMethod" | "@ReactMethod()") {
        return None;
    }
    let mut cs = kids(m);
    if cs.next()?.kind() != "modifiers" {
        return None;
    }
    let id = cs.next()?;
    let method = t(id, src);
    if id.kind() != "simple_identifier" || !ascii_ident(method) || method == "getName" {
        return None;
    }
    let ps = cs.next()?;
    if ps.kind() != "function_value_parameters" {
        return None;
    }
    match token_kinds(ps).as_slice() {
        ["(", ")"] => {}
        ["(", "parameter", ")"] if callback_imported => {
            plain_parameter(only(ps)?, src, "parameter", CALLBACK)?;
        }
        _ => return None,
    }
    let mut body = cs.next()?;
    if body.kind() == "user_type" {
        if !simple_type(body, src, "Unit") {
            return None;
        }
        body = cs.next()?;
    }
    if cs.next().is_some()
        || body.kind() != "function_body"
        || body.child(0).is_none_or(|x| x.kind() != "{")
    {
        return None;
    }
    Some(method.into())
}
fn anchor<'a>(
    g: &'a GraphFile,
    n: Node<'_>,
    src: &str,
    kind: &str,
    qname: &str,
    name: &str,
) -> Option<&'a Row> {
    let (line, col) = at(n, src);
    let end = n.end_position();
    let ec = src[n.end_byte() - end.column..n.end_byte()]
        .encode_utf16()
        .count() as u32;
    let mut rows = g.nodes.iter().filter(|r| {
        r.kind == kind
            && r.name == name
            && r.qualified_name == qname
            && r.file_path == g.path
            && (r.start_line, r.start_column, r.end_line, r.end_column)
                == (line, col, end.row as u32 + 1, ec)
    });
    let r = rows.next()?;
    (rows.next().is_none() && g.nodes.iter().filter(|v| v.id == r.id).count() == 1).then_some(r)
}

pub(super) fn scan(u: &mut Unit, g: &GraphFile, src: &str) {
    // All directly visible literal getName competitors are counted, even if not
    // eligible, before package/version/provider/SCIP filters. No guessed names.
    let Some(tree) = parse("kotlin", src).filter(|q| !q.root_node().has_error()) else {
        return;
    };
    let root = tree.root_node();
    let classes: Vec<_> = kids(root)
        .filter(|n| n.kind() == "class_declaration")
        .collect();
    for class in &classes {
        if let Some(body) = find(*class, "class_body") {
            for m in kids(body).filter(|m| m.kind() == "function_declaration") {
                if find(m, "simple_identifier").and_then(|p| atom(t(p, src))) == Some("getName") {
                    if let Some(value) = literal_name(m, src) {
                        u.kotlin_literal_modules.push(value);
                    } else if src.contains(BASE) {
                        u.kotlin_opaque = true;
                    }
                }
            }
        }
    }
    // A strict direct source profile: no file annotations, hidden imports,
    // type aliases or other top-level declarations.
    if kids(root).any(|n| {
        !matches!(
            n.kind(),
            "package_header" | "import_list" | "class_declaration"
        )
    }) {
        return;
    }
    let Some(pkg_n) = find(root, "package_header").and_then(only) else {
        return;
    };
    let pkg = t(pkg_n, src);
    if !pkg.split('.').all(ascii_ident)
        || kids(root).filter(|p| p.kind() == "package_header").count() != 1
    {
        return;
    }
    let Some(imports) = find(root, "import_list") else {
        return;
    };
    let mut known = BTreeSet::new();
    for im in kids(imports) {
        let Some(id) = only(im).filter(|p| p.kind() == "identifier") else {
            return;
        };
        let raw = t(id, src);
        let Some(symbol) = raw
            .strip_prefix(BRIDGE)
            .filter(|s| [BASE, CONTEXT, METHOD, CALLBACK].contains(s))
        else {
            return;
        };
        if im.kind() != "import_header"
            || token_kinds(im) != ["import", "identifier"]
            || !known.insert(symbol)
        {
            return;
        }
    }
    if ![BASE, CONTEXT, METHOD].iter().all(|k| known.contains(k)) {
        return;
    }
    if classes.iter().any(|c| {
        find(*c, "type_identifier")
            .and_then(|n| atom(t(n, src)))
            .is_some_and(|v| RESERVED.contains(&v))
    }) {
        return;
    }
    for class in classes {
        if !modifiers(class, src, &["public", "final"], &[])
            || !token_kinds(class).contains(&"class")
        {
            continue;
        }
        let mut cs = kids(class).filter(|p| p.kind() != "modifiers");
        let (Some(id), Some(ctor), Some(parent), Some(body)) =
            (cs.next(), cs.next(), cs.next(), cs.next())
        else {
            continue;
        };
        let cname = t(id, src);
        if cs.next().is_some()
            || id.kind() != "type_identifier"
            || !ascii_ident(cname)
            || ctor.kind() != "primary_constructor"
            || token_kinds(ctor) != ["(", "class_parameter", ")"]
            || parent.kind() != "delegation_specifier"
            || body.kind() != "class_body"
        {
            continue;
        }
        let Some(ctx) =
            only(ctor).and_then(|p| plain_parameter(p, src, "class_parameter", CONTEXT))
        else {
            continue;
        };
        let Some(base) = only(parent).filter(|v| v.kind() == "constructor_invocation") else {
            continue;
        };
        let bs: Vec<_> = kids(base).collect();
        let [ty, args] = bs.as_slice() else {
            continue;
        };
        if !simple_type(*ty, src, BASE)
            || args.kind() != "value_arguments"
            || token_kinds(*args) != ["(", "value_argument", ")"]
            || !only(*args)
                .and_then(only)
                .is_some_and(|v| v.kind() == "simple_identifier" && t(v, src) == ctx)
        {
            continue;
        }
        let ms: Vec<_> = kids(body).collect();
        if ms.iter().any(|v| v.kind() != "function_declaration") {
            continue;
        }
        let mut counts = BTreeMap::<String, usize>::new();
        let mut unknown_alias = false;
        for m in &ms {
            let source_name = find(*m, "simple_identifier").and_then(|p| atom(t(p, src)));
            if let Some(n) = source_name {
                *counts.entry(n.into()).or_default() += 1;
            }
            match jvm_alias(*m, src) {
                Ok(Some(alias)) if source_name != Some(alias.as_str()) => {
                    *counts.entry(alias).or_default() += 1
                }
                Ok(_) => {}
                Err(()) => unknown_alias = true,
            }
        }
        if unknown_alias {
            continue;
        }
        if counts.get("getName") != Some(&1) {
            continue;
        }
        let Some(module) = ms
            .iter()
            .find(|m| name(**m, src) == Some("getName"))
            .and_then(|m| plain_get_name(*m, src))
        else {
            continue;
        };
        let qclass = format!("{pkg}::{cname}");
        let Some(owner) = anchor(g, class, src, "class", &qclass, cname) else {
            continue;
        };
        u.kotlin_legacy
            .insert(owner.id.clone(), format!("{pkg}.{cname}"));
        for m in ms {
            let Some(method) = annotated_export(m, src, known.contains(CALLBACK)) else {
                continue;
            };
            if counts.get(method.as_str()) != Some(&1) {
                continue;
            }
            let Some(row) = anchor(g, m, src, "method", &format!("{qclass}::{method}"), &method)
            else {
                continue;
            };
            u.kotlin_defs.push(Def {
                owner: owner.id.clone(),
                module: module.clone(),
                method,
                platform: "android",
                family: Family::Legacy,
                row: row.clone(),
                existing: true,
            });
        }
    }
}

// This separate census never adds old Java or Kotlin definitions or providers.
// Record candidates omitted by the legacy raw kernel, and normalize only known
// equivalent escaped declaration atoms for ambiguity. Source admission stays strict.
pub(super) fn uncertain_kotlin_provider(src: &str) -> bool {
    if !src.contains("ReactPackage") || !src.contains("createNativeModules") {
        return false;
    }
    let Some(tree) = parse("kotlin", src).filter(|t| !t.root_node().has_error()) else {
        return true;
    };
    let found = kids(tree.root_node())
        .filter(|n| n.kind() == "class_declaration")
        .any(|c| {
            find(c, "class_body").is_some_and(|b| {
                kids(b).any(|m| {
                    m.kind() == "function_declaration"
                        && find(m, "simple_identifier").and_then(|n| atom(t(n, src)))
                            == Some("createNativeModules")
                })
            })
        });
    found
}

#[derive(Default)]
pub(super) struct JvmCensus {
    package: Option<String>,
    names: Vec<String>,
    opaque: bool,
}
impl JvmCensus {
    pub(super) fn inspect(g: &GraphFile, src: &str) -> Self {
        let mut c = Self::default();
        c.opaque = !g.diagnostics.is_empty() || (g.language == "java" && src.contains("\\u"));
        let packages: Vec<_> = g.nodes.iter().filter(|r| r.kind == "namespace").collect();
        c.package = match packages.as_slice() {
            [p] => dotted(&p.name),
            [] => None,
            _ => {
                c.opaque = true;
                None
            }
        };
        if let Some(pkg) = &c.package {
            for row in &g.nodes {
                if !matches!(
                    row.kind.as_str(),
                    "class" | "interface" | "enum" | "type_alias" | "object"
                ) {
                    continue;
                }
                let Some((raw_package, raw_name)) = row.qualified_name.split_once("::") else {
                    continue;
                };
                if dotted(raw_package).as_ref() != Some(pkg) {
                    continue;
                }
                if let Some(name) = atom(raw_name) {
                    c.names.push(format!("{pkg}.{name}"));
                }
            }
            if g.language == "java" && src.contains("record") {
                if let Some(tree) = parse("java", src).filter(|x| !x.root_node().has_error()) {
                    for r in kids(tree.root_node()).filter(|n| n.kind() == "record_declaration") {
                        if let Some(name) =
                            f(r, "name").map(|p| t(p, src)).filter(|n| ascii_ident(n))
                        {
                            c.names.push(format!("{pkg}.{name}"));
                        } else {
                            c.opaque = true;
                        }
                    }
                } else {
                    c.opaque = true;
                }
            }
        } else if !packages.is_empty() {
            c.opaque = true;
        }
        c
    }
}
/// All direct Java literal names and constructor sites in createNativeModules
/// compete with the new Kotlin candidate; uncertain wildcard imports veto by
/// simple name rather than authorize any target.
pub(super) fn java_witnesses(u: &mut Unit, root: Node<'_>, src: &str, im: &BTreeSet<&str>) {
    let pkg = find(root, "package_declaration")
        .and_then(only)
        .map(|p| t(p, src))
        .and_then(dotted);
    let wildcard = kids(root)
        .filter(|n| n.kind() == "import_declaration")
        .any(|n| t(n, src).contains('*') || token_kinds(n).contains(&"static"));
    for c in kids(root).filter(|n| n.kind() == "class_declaration") {
        let Some(b) = f(c, "body") else {
            continue;
        };
        for m in kids(b).filter(|n| n.kind() == "method_declaration") {
            let Some(name) = f(m, "name").map(|v| t(v, src)) else {
                continue;
            };
            if name == "getName" {
                if let Some(lit) = f(m, "body")
                    .and_then(only)
                    .filter(|r| r.kind() == "return_statement")
                    .and_then(only)
                    .filter(|n| n.kind() == "string_literal")
                    .and_then(|n| string(n, src))
                {
                    u.kotlin_literal_modules.push(lit);
                } else if src.contains(BASE) {
                    u.kotlin_opaque = true;
                }
            }
            if name != "createNativeModules" {
                continue;
            }
            let mut work: Vec<_> = f(m, "body").into_iter().collect();
            while let Some(n) = work.pop() {
                work.extend(kids(n));
                if n.kind() != "object_creation_expression" {
                    continue;
                }
                let Some(raw) = f(n, "type").map(|p| t(p, src)) else {
                    continue;
                };
                if raw.contains('.') {
                    if let Some(full) = dotted(raw) {
                        u.kotlin_factory_refs.push((full, false));
                    }
                } else if let Some(short) = atom(raw) {
                    let matches: Vec<_> = im
                        .iter()
                        .filter(|q| q.rsplit('.').next() == Some(short))
                        .collect();
                    match matches.as_slice() {
                        [full] if !wildcard => {
                            u.kotlin_factory_refs.push(((*full).to_string(), false))
                        }
                        [] if !wildcard && pkg.is_some() => u
                            .kotlin_factory_refs
                            .push((format!("{}.{short}", pkg.as_deref().unwrap()), false)),
                        _ => u.kotlin_factory_refs.push((short.to_string(), true)),
                    }
                }
            }
        }
    }
}

pub(super) struct Authority<'a> {
    types: BTreeMap<(&'a str, &'a str), usize>,
    opaque: BTreeSet<&'a str>,
    modules: BTreeMap<(&'a str, &'a str), usize>,
    providers: BTreeMap<(&'a str, &'a str), Vec<(&'a str, &'a str)>>,
    refs: BTreeMap<(&'a str, &'a str, bool), usize>,
    jvm: &'a BTreeMap<String, JvmCensus>,
}
impl<'a> Authority<'a> {
    pub(super) fn new(
        jvm: &'a BTreeMap<String, JvmCensus>,
        units: &'a BTreeMap<String, Unit>,
        scopes: &'a BTreeMap<String, manifest::Package>,
    ) -> Self {
        let mut a = Self {
            types: BTreeMap::new(),
            opaque: BTreeSet::new(),
            modules: BTreeMap::new(),
            providers: BTreeMap::new(),
            refs: BTreeMap::new(),
            jvm,
        };
        for (path, j) in jvm {
            let Some(cx) = scopes.get(path).filter(|x| x.rn) else {
                continue;
            };
            if j.opaque {
                a.opaque.insert(cx.root.as_str());
            }
            for n in &j.names {
                *a.types.entry((&cx.root, n)).or_default() += 1;
            }
        }
        for (p, u) in units {
            let Some(cx) = scopes.get(p).filter(|x| x.rn) else {
                continue;
            };
            for n in &u.kotlin_literal_modules {
                *a.modules.entry((&cx.root, n)).or_default() += 1;
            }
            if u.kotlin_opaque {
                a.opaque.insert(cx.root.as_str());
            }
            for (target, provider) in &u.kotlin_qualified_providers {
                a.providers
                    .entry((&cx.root, target))
                    .or_default()
                    .push((p, provider));
            }
            for (r, uncertain) in &u.kotlin_factory_refs {
                *a.refs.entry((&cx.root, r, *uncertain)).or_default() += 1;
            }
        }
        a
    }
    fn collision(&self, root: &str, package: &str, names: &[&str]) -> bool {
        names.iter().any(|n| {
            self.types
                .contains_key(&(root, format!("{package}.{n}").as_str()))
        })
    }
    pub(super) fn permits(
        &self,
        path: &str,
        cx: &manifest::Package,
        d: &Def,
        fqn: &str,
        covered: &BTreeSet<&str>,
    ) -> bool {
        let root = cx.root.as_str();
        let Some((pkg, short)) = fqn.rsplit_once('.') else {
            return false;
        };
        if !cx.kotlin_074
            || self.opaque.contains(root)
            || self.types.get(&(root, fqn)) != Some(&1)
            || self.modules.get(&(root, d.module.as_str())) != Some(&1)
            || self.refs.get(&(root, fqn, false)) != Some(&1)
            || self.refs.contains_key(&(root, short, true))
            || SDK_TYPES
                .iter()
                .any(|n| self.types.contains_key(&(root, *n)))
            || self.collision(root, pkg, &RESERVED)
            || covered.contains(path)
        {
            return false;
        }
        let Some([(provider, provider_fqn)]) = self.providers.get(&(root, fqn)).map(Vec::as_slice)
        else {
            return false;
        };
        let Some(known_provider) = self.jvm.get(*provider) else {
            return false;
        };
        let Some(provider_pkg) = known_provider.package.as_deref() else {
            return false;
        };
        if self.types.get(&(root, *provider_fqn)) != Some(&1)
            || !known_provider
                .names
                .iter()
                .any(|name| name.as_str() == *provider_fqn)
        {
            return false;
        }
        !covered.contains(provider)
            && !self.collision(
                root,
                provider_pkg,
                &[
                    "ReactPackage",
                    "ReactApplicationContext",
                    "NativeModule",
                    "ViewManager",
                    "List",
                    "Collections",
                ],
            )
    }
}
