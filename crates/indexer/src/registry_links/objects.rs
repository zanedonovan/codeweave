//! Supported shape: a class field object of named class imports and
//! `new this.table[parameter]().method()` in the same class. This is not a JS interpreter.
use super::*;
use crate::es_modules::Module;
use std::path::Path;
#[derive(Default)]
pub(super) struct Objects {
    pub(super) paths: BTreeSet<String>,
    methods: BTreeMap<(String, String, String), Vec<String>>,
    uses: Vec<Use>,
}
struct Use {
    file: String,
    dispatcher: String,
    at: (u32, u32),
    method: String,
    reg_line: u32,
    bindings: Vec<(String, String, String)>,
}
fn named_export(n: Node) -> Option<Node> {
    if n.kind() != "export_statement"
        || (0..n.child_count())
            .filter_map(|i| n.child(i))
            .any(|x| x.kind() == "default")
    {
        return None;
    }
    field(n, "declaration").filter(|c| c.kind() == "class_declaration")
}
fn unquote(token: &str) -> Option<&str> {
    let q = token.chars().next()?;
    if !matches!(q, '\'' | '"') {
        return None;
    }
    let s = token.strip_prefix(q)?.strip_suffix(q)?;
    (!s.contains(['\\', '\n'])).then_some(s)
}
fn literal_key(n: Node, src: &str, constants: &BTreeMap<String, String>) -> Option<String> {
    match n.kind() {
        "property_identifier" | "number" => Some(text(n, src).into()),
        "string" => unquote(text(n, src)).map(str::to_owned),
        "computed_property_name" => {
            let v = children(n).next()?;
            if v.kind() != "member_expression" {
                return None;
            }
            let a = field(v, "object")?;
            let k = field(v, "property")?;
            (ident(a, src) && ident(k, src)).then_some(())?;
            constants
                .get(&format!("{}.{}", text(a, src), text(k, src)))
                .cloned()
        }
        _ => None,
    }
}
fn constants(root: Node, src: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut dup = BTreeSet::new();
    for decl in children(root).filter(|n| {
        n.kind() == "lexical_declaration"
            && (0..n.child_count())
                .filter_map(|i| n.child(i))
                .any(|t| t.kind() == "const")
    }) {
        for v in children(decl).filter(|n| n.kind() == "variable_declarator") {
            let Some((name, obj)) = field(v, "name").zip(field(v, "value")) else {
                continue;
            };
            if !ident(name, src) || obj.kind() != "object" {
                continue;
            }
            for pair in children(obj) {
                let Some((k, value)) = field(pair, "key").zip(field(pair, "value")) else {
                    continue;
                };
                if !ident(k, src) || value.kind() != "string" {
                    continue;
                }
                let Some(lit) = unquote(text(value, src)) else {
                    continue;
                };
                let key = format!("{}.{}", text(name, src), text(k, src));
                if out.insert(key.clone(), lit.into()).is_some() {
                    dup.insert(key);
                }
            }
        }
    }
    for k in dup {
        out.remove(&k);
    }
    out
}
fn registry(
    obj: Node,
    src: &str,
    constants: &BTreeMap<String, String>,
    imports: &Module,
) -> Option<Vec<(String, String, String)>> {
    if obj.kind() != "object" || !(2..=64).contains(&obj.named_child_count()) {
        return None;
    }
    let mut entries = BTreeMap::new();
    for p in children(obj) {
        if p.kind() != "pair" {
            return None;
        }
        let key = literal_key(field(p, "key")?, src, constants)?;
        let v = field(p, "value")?;
        if !ident(v, src) {
            return None;
        }
        let name = text(v, src);
        let imported = imports.binding(name, true)?;
        if imported.type_only || imported.name == "*" || imported.name == "default" {
            return None;
        }
        if entries
            .insert(key, (imported.module, imported.name, name.into()))
            .is_some()
        {
            return None;
        }
    }
    (entries.len() >= 2).then(|| entries.into_values().collect())
}
fn call<'s>(n: Node, src: &'s str) -> Option<(&'s str, &'s str, &'s str)> {
    if n.kind() != "call_expression" {
        return None;
    }
    let member = field(n, "function")?;
    if member.kind() != "member_expression" {
        return None;
    }
    let method = field(member, "property")?;
    let new = field(member, "object")?;
    if new.kind() != "new_expression" || !ident(method, src) {
        return None;
    }
    let sub = field(new, "constructor")?;
    if sub.kind() != "subscript_expression" {
        return None;
    }
    let idx = field(sub, "index")?;
    let table = field(sub, "object")?;
    if table.kind() != "member_expression"
        || !ident(idx, src)
        || field(table, "object")?.kind() != "this"
    {
        return None;
    }
    let key = field(table, "property")?;
    ident(key, src).then(|| (text(key, src), text(idx, src), text(method, src)))
}
fn method_sites(n: Node, mut inspect: impl FnMut(Node)) {
    let mut stack = vec![n];
    while let Some(node) = stack.pop() {
        // A nested function/class has a different receiver or lexical owner.
        if matches!(
            node.kind(),
            "function_declaration"
                | "function_expression"
                | "arrow_function"
                | "class_declaration"
                | "class"
                | "method_definition"
        ) {
            continue;
        }
        inspect(node);
        stack.extend(children(node));
    }
}
impl Objects {
    pub(super) fn scan(&mut self, file: &GraphFile, src: &str, root: Node) {
        let constants = constants(root, src);
        let imports = src
            .contains('[')
            .then(|| Module::parse(&file.language, src))
            .flatten();
        for top in children(root) {
            let exported = named_export(top);
            let Some(cl) = exported.or_else(|| (top.kind() == "class_declaration").then_some(top))
            else {
                continue;
            };
            let Some((name, body)) = field(cl, "name").zip(field(cl, "body")) else {
                continue;
            };
            let cname = text(name, src);
            let mut regs: BTreeMap<String, Vec<(u32, Vec<_>)>> = BTreeMap::new();
            let mut writes = BTreeSet::new();
            let mut sites = Vec::new();
            for item in children(body) {
                if matches!(item.kind(), "public_field_definition" | "field_definition") {
                    if let (Some(n), Some(v), Some(m)) = (
                        field(item, "name").or_else(|| field(item, "property")),
                        field(item, "value"),
                        imports.as_ref(),
                    ) {
                        if let Some(b) = registry(v, src, &constants, m) {
                            regs.entry(text(n, src).into())
                                .or_default()
                                .push((point(item, src).0, b));
                        }
                    }
                    continue;
                }
                if item.kind() != "method_definition" {
                    continue;
                }
                let Some(n) = field(item, "name") else {
                    continue;
                };
                let methodname = text(n, src);
                let Some(owner) = method(file, cname, methodname, point(n, src).0) else {
                    continue;
                };
                if exported.is_some() && owner.metadata["isStatic"].as_bool() != Some(true) {
                    self.methods
                        .entry((file.path.clone(), cname.into(), methodname.into()))
                        .or_default()
                        .push(owner.id.clone());
                }
                let Some(b) = field(item, "body") else {
                    continue;
                };
                let mut args = BTreeSet::new();
                if let Some(p) = field(item, "parameters") {
                    for a in children(p) {
                        let val = field(a, "pattern").unwrap_or(a);
                        if ident(val, src) {
                            args.insert(text(val, src));
                        }
                    }
                }
                // Block-scoped redeclarations make a parameter-based dispatch ambiguous.
                let mut shadowed = BTreeSet::new();
                method_sites(b, |x| {
                    if x.kind() == "variable_declarator" {
                        if let Some(n) = field(x, "name") {
                            shadowed.insert(text(n, src).to_string());
                        }
                    }
                });
                method_sites(b, |site| {
                    if matches!(
                        site.kind(),
                        "assignment_expression"
                            | "augmented_assignment_expression"
                            | "update_expression"
                    ) {
                        if let Some(left) = field(site, "left").or_else(|| field(site, "argument"))
                        {
                            let mut target = left;
                            while target.kind() == "subscript_expression" {
                                let Some(obj) = field(target, "object") else {
                                    break;
                                };
                                target = obj;
                            }
                            if target.kind() == "member_expression"
                                && field(target, "object").is_some_and(|o| o.kind() == "this")
                            {
                                if let Some(k) = field(target, "property") {
                                    writes.insert(text(k, src).to_string());
                                }
                            }
                        }
                    }
                    if let Some((key, idx, m)) = call(site, src) {
                        if args.contains(idx) && !shadowed.contains(idx) {
                            sites.push((
                                owner.id.clone(),
                                point(site, src),
                                key.to_string(),
                                m.to_string(),
                            ));
                        }
                    }
                });
            }
            for (dispatcher, at, table, method) in sites {
                if writes.contains(&table) {
                    continue;
                }
                if let Some([one]) = regs.get(&table).map(Vec::as_slice) {
                    self.uses.push(Use {
                        file: file.path.clone(),
                        dispatcher,
                        at,
                        method,
                        reg_line: one.0,
                        bindings: one.1.clone(),
                    });
                }
            }
        }
    }
    pub(super) fn apply(self, covered: &BTreeSet<&str>, out: &mut BTreeMap<String, Vec<Edge>>) {
        for u in &self.uses {
            if covered.contains(u.file.as_str()) {
                continue;
            }
            let mut seen = BTreeSet::new();
            for (module, orig, local) in &u.bindings {
                let Some(file) = relative(&self.paths, &u.file, module) else {
                    continue;
                };
                if covered.contains(file.as_str()) {
                    continue;
                }
                if let Some([to]) = self
                    .methods
                    .get(&(file, orig.clone(), u.method.clone()))
                    .map(Vec::as_slice)
                {
                    if seen.insert(to) {
                        emit(
                            out,
                            &u.file,
                            &u.dispatcher,
                            to,
                            u.at,
                            serde_json::json!({"synthesizedBy":"object-registry","via":local,"registeredAt":format!("{}:{}",u.file,u.reg_line)}),
                        );
                    }
                }
            }
        }
    }
}
fn relative(paths: &BTreeSet<String>, src: &str, spec: &str) -> Option<String> {
    if !(spec.starts_with("./") || spec.starts_with("../")) || spec.contains(['\\', '\0', ':']) {
        return None;
    }
    // GraphFile.path is a repository identity, not an operating-system path.
    // Normalize imports in that same slash-separated namespace on every host.
    let mut parts: Vec<_> = src
        .rsplit_once('/')
        .map_or_else(Vec::new, |(dir, _)| dir.split('/').collect());
    for part in spec.split('/') {
        match part {
            "." | "" => (),
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    let raw = parts.join("/");
    if raw.is_empty() {
        return None;
    }
    if Path::new(&raw).extension().is_some() {
        return paths.get(&raw).cloned();
    }
    let mut names = ["ts", "tsx", "js", "jsx"]
        .into_iter()
        .flat_map(|ext| [format!("{raw}.{ext}"), format!("{raw}/index.{ext}")])
        .filter(|v| paths.contains(v));
    let one = names.next()?;
    names.next().is_none().then_some(one)
}
