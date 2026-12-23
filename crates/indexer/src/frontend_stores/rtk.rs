//! Generated RTK React hooks are tied to the exact API value and builder method.
//! A same-named endpoint from a second API in the file is not interchangeable.
use super::*;
// Render possible hook spellings forward. A query named lazyGetUser and
// the lazy hook for getUser legitimately collide; never strip "Lazy" to guess.
type Endpoints = BTreeMap<String, Vec<(String, String)>>;
fn returned_endpoints(api: Node<'_>, src: &str, f: &GraphFile) -> Option<Endpoints> {
    let args = api.child_by_field_name("arguments")?;
    let opt = kids(args).next()?;
    let field_node = object_member(opt, "endpoints", src)?;
    let fun = if field_node.kind() == "method_definition" {
        field_node
    } else {
        field_node.child_by_field_name("value")?
    };
    let params = fun
        .child_by_field_name("parameters")
        .or_else(|| fun.child_by_field_name("parameter"))?;
    let param = if params.kind() == "identifier" {
        params
    } else {
        kids(params).next()?
    };
    let builder = ident(param, src).or_else(|| ident(param.named_child(0)?, src))?;
    let object = ret_object(fun)?;
    let mut keys = BTreeSet::new();
    if kids(object).any(|x| prop(x, src).is_none_or(|key| !keys.insert(key))) {
        return None;
    }
    let mut out = Endpoints::new();
    for pair in kids(object) {
        let Some(key) = prop(pair, src) else { continue };
        let Some(call) = pair
            .child_by_field_name("value")
            .filter(|n| n.kind() == "call_expression")
        else {
            continue;
        };
        let Some(method) = call.child_by_field_name("function").filter(|n| {
            n.kind() == "member_expression" && field(*n, "object", src) == Some(builder)
        }) else {
            continue;
        };
        let Some(kind) = field(method, "property", src)
            .filter(|k| matches!(*k, "query" | "mutation" | "infiniteQuery"))
        else {
            continue;
        };
        if let Some(n) = unique_symbol(f, key, pair, src) {
            let mut chars = key.chars();
            let Some(first) = chars.next() else { continue };
            let cap = format!("{}{}", first.to_ascii_uppercase(), chars.as_str());
            let suffix = match kind {
                "query" => "Query",
                "mutation" => "Mutation",
                _ => "InfiniteQuery",
            };
            let mut insert = |hook| {
                out.entry(hook)
                    .or_default()
                    .push((key.into(), n.id.clone()))
            };
            insert(format!("use{cap}{suffix}"));
            if kind == "query" {
                insert(format!("useLazy{cap}Query"))
            }
        }
    }
    Some(out)
}
// Only this new cross-file catalog needs the stricter producer certificate.
// Preserve older in-file hook-to-endpoint evidence as its own projection.
fn simple_pattern(n: Node<'_>, src: &str) -> bool {
    let mut names = BTreeSet::new();
    n.kind() == "object_pattern"
        && kids(n).all(|c| {
            c.kind() == "shorthand_property_identifier_pattern" && names.insert(txt(c, src))
        })
        && !names.is_empty()
}
fn walk(root: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    let mut stack = vec![root];
    std::iter::from_fn(move || {
        let n = stack.pop()?;
        stack.extend(kids(n));
        Some(n)
    })
}
fn opaque_lexical_source(root: Node<'_>, src: &str) -> bool {
    src.contains("\\u")
        || walk(root).any(|n| {
            n.kind() == "with_statement" || n.kind() == "identifier" && txt(n, src) == "eval"
        })
}
fn builder_certificate(api: Node<'_>, src: &str) -> bool {
    let Some(args) = api.child_by_field_name("arguments") else {
        return false;
    };
    let mut argv = kids(args);
    let Some(options) = argv.next() else {
        return false;
    };
    if api.kind() != "call_expression" || argv.next().is_some() {
        return false;
    }
    let Some(endpoint_field) = object_member(options, "endpoints", src) else {
        return false;
    };
    let fun = if endpoint_field.kind() == "method_definition" {
        endpoint_field
    } else if let Some(fun) = endpoint_field.child_by_field_name("value") {
        fun
    } else {
        return false;
    };
    if !matches!(
        fun.kind(),
        "method_definition" | "arrow_function" | "function_expression"
    ) || (0..fun.child_count())
        .filter_map(|i| fun.child(i))
        .any(|x| matches!(x.kind(), "get" | "set" | "async" | "*"))
    {
        return false;
    }
    let Some(params) = fun
        .child_by_field_name("parameters")
        .or_else(|| fun.child_by_field_name("parameter"))
    else {
        return false;
    };
    let param = if params.kind() == "identifier" {
        params
    } else {
        let mut ps = kids(params);
        let Some(p) = ps.next() else { return false };
        if ps.next().is_some() {
            return false;
        }
        let p = if p.kind() == "required_parameter" {
            let Some(v) = p.child_by_field_name("pattern") else {
                return false;
            };
            if p.child_by_field_name("value").is_some() {
                return false;
            }
            v
        } else {
            p
        };
        p
    };
    if param.kind() != "identifier" {
        return false;
    }
    let builder = txt(param, src);
    let Some(body) = fun.child_by_field_name("body") else {
        return false;
    };
    if body.kind() == "statement_block" {
        let mut statements = kids(body);
        if statements
            .next()
            .is_none_or(|n| n.kind() != "return_statement")
            || statements.next().is_some()
        {
            return false;
        }
    }
    let Some(object) = ret_object(fun) else {
        return false;
    };
    let allowed: BTreeSet<_> = kids(object)
        .filter_map(|pair| {
            let call = pair.child_by_field_name("value")?;
            if call.kind() != "call_expression" {
                return None;
            }
            let method = call.child_by_field_name("function")?;
            if method.kind() != "member_expression"
                || !matches!(
                    field(method, "property", src),
                    Some("query" | "mutation" | "infiniteQuery")
                )
            {
                return None;
            }
            let obj = method.child_by_field_name("object")?;
            (obj.kind() == "identifier" && txt(obj, src) == builder).then_some(obj.start_byte())
        })
        .collect();
    walk(body).all(|n| {
        !matches!(
            n.kind(),
            "identifier"
                | "shorthand_property_identifier"
                | "shorthand_property_identifier_pattern"
        ) || txt(n, src) != builder
            || allowed.contains(&n.start_byte())
    })
}
pub(super) type Hooks = BTreeMap<String, Vec<String>>;
pub(super) fn edges(f: &GraphFile, src: &str, m: &Module, root: Node<'_>) -> (Vec<Edge>, Hooks) {
    let mut apis = BTreeMap::<&str, Vec<(usize, Endpoints)>>::new();
    let mut hooks = vec![];
    let mut strict_api = BTreeMap::new();
    let mut destructures = Vec::new();
    let mut factory_sites = Vec::new();
    let strict_bounded = src.len() <= 256 * 1024
        && consts(root).take(129).count() <= 128
        // Explicit dynamic lexical access and Unicode-escaped identifier
        // spellings can bypass a raw identifier occurrence census.
        && !opaque_lexical_source(root,src);
    for d in consts(root) {
        let (Some(name), Some(v)) = (
            d.child_by_field_name("name"),
            d.child_by_field_name("value"),
        ) else {
            continue;
        };
        if let Some(id) = ident(name, src) {
            let Some(factory) = v.child_by_field_name("function").map(|n| txt(n, src)) else {
                continue;
            };
            if origin(m, factory, "@reduxjs/toolkit/query/react", "createApi") {
                if let Some(e) = returned_endpoints(v, src, f) {
                    if strict_bounded && builder_certificate(v, src) {
                        if let Some(callee) = v
                            .child_by_field_name("function")
                            .filter(|x| x.kind() == "identifier")
                        {
                            let factory = txt(callee, src);
                            if !walk(root).all(|n| {
                                !matches!(
                                    n.kind(),
                                    "identifier"
                                        | "shorthand_property_identifier"
                                        | "shorthand_property_identifier_pattern"
                                        | "type_identifier"
                                ) || txt(n, src) != factory
                                    || n.parent().is_some_and(|p| {
                                        p.kind() == "import_specifier"
                                            || p.kind() == "call_expression"
                                                && p.child_by_field_name("function") == Some(n)
                                    })
                            }) {
                                // Another value declaration or escape of the factory
                                // precludes the stricter cross-file certificate.
                                apis.entry(id).or_default().push((d.end_byte(), e));
                                continue;
                            }
                            let (line, column) = point(callee, src, false);
                            factory_sites.push((
                                id,
                                d.end_byte(),
                                Reference {
                                    reference_name: txt(callee, src).into(),
                                    reference_kind: "calls".into(),
                                    line,
                                    column,
                                    ..Default::default()
                                },
                            ));
                            strict_api.insert((id, d.end_byte()), name.start_byte());
                        }
                    }
                    apis.entry(id).or_default().push((d.end_byte(), e));
                }
            }
        } else if name.kind() == "object_pattern" {
            if let Some(inst) = ident(v, src) {
                if strict_bounded && simple_pattern(name, src) {
                    destructures.push((
                        inst,
                        v.start_byte(),
                        d.start_byte(),
                        kids(name).map(|h| txt(h, src)).collect::<Vec<_>>(),
                    ));
                }
                let exported = simple_pattern(name, src)
                    && d.parent().and_then(|n| n.parent()).is_some_and(|p| {
                        p.kind() == "export_statement"
                            && p.child_by_field_name("declaration") == d.parent()
                    });
                for h in kids(name) {
                    if let Some(hook) = ident(h, src) {
                        hooks.push((inst, hook, h, d.start_byte(), exported))
                    }
                }
            }
        }
    }
    // Only the generated hooks for this actual API can be safely
    // destructured in the closed producer profile. Escaping a method such as
    // injectEndpoints or an arbitrary API property is not evidence.
    let safe_rhs: BTreeSet<_> = destructures.into_iter().filter_map(|(api,rhs,at,names)| {
        let [(declared, ends)] = apis.get(api)?.as_slice() else { return None };
        (*declared <= at && names.iter().all(|hook|
            matches!(ends.get(*hook).map(Vec::as_slice),Some([(key,_)]) if key!="__proto__"))).then_some(rhs)
    }).collect();
    let refs: Vec<_> = factory_sites.iter().map(|(_, _, r)| r.clone()).collect();
    let factory_shadowed = crate::lexical::blocked(&f.language, src, &refs);
    for (i, (api, at, _)) in factory_sites.iter().enumerate() {
        if factory_shadowed.contains(&i) {
            strict_api.remove(&(*api, *at));
        }
    }
    let mut out = vec![];
    let mut exports = Hooks::new();
    let bounded = strict_bounded && hooks.len() <= 128;
    for (api, hook, h, destructure_at, exported) in hooks {
        let Some([(declared, ends)]) = apis.get(api).map(Vec::as_slice) else {
            continue;
        };
        if *declared > destructure_at {
            continue;
        }
        let Some([(key, dst)]) = ends.get(hook).map(Vec::as_slice) else {
            continue;
        };
        let Some(binding) = unique_symbol(f, hook, h, src)
            .filter(|n| n.signature.as_deref() == Some("= RTK Query generated hook"))
        else {
            continue;
        };
        // The known producer must remain a closed value in this source.
        // A hoisted function declared after the destructure might mutate
        // the API before it; textual ordering alone is insufficient.
        if bounded
            && exported
            && hook.is_ascii()
            && key != "__proto__"
            && strict_api.contains_key(&(api, *declared))
            && !m.has_import(hook)
            && f.nodes.iter().filter(|n| n.name == hook).count() == 1
            && walk(root).all(|n| {
                let k = n.kind();
                if !matches!(
                    k,
                    "identifier"
                        | "shorthand_property_identifier"
                        | "shorthand_property_identifier_pattern"
                        | "type_identifier"
                ) {
                    return true;
                }
                let spelling = txt(n, src);
                if spelling == hook {
                    return n == h
                        || n.parent().is_some_and(|p| {
                            p.kind() == "call_expression"
                                && p.child_by_field_name("function") == Some(n)
                        });
                }
                spelling != api
                    || strict_api.get(&(api, *declared)) == Some(&n.start_byte())
                    || safe_rhs.contains(&n.start_byte())
            })
        {
            exports
                .entry(hook.into())
                .or_default()
                .push(binding.id.clone());
        }
        out.push(edge(
            &binding.id,
            dst,
            "rtk-query",
            &key,
            &f.path,
            binding.start_line,
        ));
    }
    (out, exports)
}

// The consumer only joins direct recorded imported call sites to the strict
// catalog. It does not expose a generated-hook-specific global name index.
use crate::es_modules::Binding;
pub(super) struct Consumer {
    from: String,
    line: u32,
    column: u32,
    binding: Binding,
}
fn imported(m: &Module, r: &Reference) -> Option<Binding> {
    if r.reference_kind != "calls" || !crate::resolution::ident(&r.reference_name) {
        return None;
    }
    let b = m.binding(&r.reference_name, true)?;
    ((b.module.starts_with("./") || b.module.starts_with("../"))
        && b.name.is_ascii()
        && b.name.starts_with("use")
        && ["Query", "Mutation", "InfiniteQuery"]
            .iter()
            .any(|suffix| b.name.ends_with(suffix)))
    .then_some(b)
}
pub(super) fn has_consumer(f: &GraphFile, m: &Module) -> bool {
    f.references.iter().any(|r| imported(m, r).is_some())
}
pub(super) fn consumers(f: &GraphFile, src: &str, m: &Module, root: Node<'_>) -> Vec<Consumer> {
    let selected: Vec<_> = f
        .references
        .iter()
        .enumerate()
        .filter_map(|(i, r)| imported(m, r).map(|_| i))
        .collect();
    if selected.is_empty() || selected.len() > 4096 || opaque_lexical_source(root, src) {
        return Vec::new();
    }
    let local = crate::lexical::local_calls::from_tree(f, src, root, selected.clone());
    let blocked = crate::lexical::blocked(&f.language, src, &f.references);
    let mut result = Vec::new();
    for (i, off) in
        crate::lexical::reference_positions(src, selected.iter().map(|&i| (i, &f.references[i])))
    {
        let r = &f.references[i];
        if local.contains_key(&i)
            || blocked.contains(&i)
            || r.source_file_path.as_deref().is_some_and(|p| p != f.path)
        {
            continue;
        }
        let Some(site) = root.descendant_for_byte_range(off, off.saturating_add(1)) else {
            continue;
        };
        if site.kind() != "identifier"
            || site.start_byte() != off
            || txt(site, src) != r.reference_name
            || !site.parent().is_some_and(|p| {
                p.kind() == "call_expression"
                    && p.child_by_field_name("function") == Some(site)
                    && !(0..p.child_count())
                        .filter_map(|i| p.child(i))
                        .any(|x| x.kind() == "optional_chain")
            })
        {
            continue;
        }
        let mut caller = f.nodes.iter().filter(|n| n.id == r.from_node_id);
        let Some(c) = caller.next() else { continue };
        if caller.next().is_some()
            || !matches!(c.kind.as_str(), "function" | "method")
            || (r.line, r.column) < (c.start_line, c.start_column)
            || (r.line, r.column) > (c.end_line, c.end_column)
        {
            continue;
        }
        if let Some(binding) = imported(m, r) {
            result.push(Consumer {
                from: r.from_node_id.clone(),
                line: r.line,
                column: r.column,
                binding,
            });
        }
    }
    result
}
fn direct_file(from: &str, spec: &str, known: &BTreeSet<&str>, paths: &Paths) -> Option<String> {
    // The existing relative resolver provides the actual admitted selection;
    // an extensionless slug with multiple admitted source candidates is not
    // sufficient for this extra heuristic.
    let chosen = paths.module(from, spec)?;
    let parent = from.rsplit_once('/').map_or("", |x| x.0);
    let joined = std::path::Path::new(parent).join(spec);
    let mut parts = Vec::new();
    for part in joined.components() {
        use std::path::Component;
        match part {
            Component::Normal(p) => parts.push(p.to_str()?),
            Component::CurDir => (),
            Component::ParentDir => {
                parts.pop()?;
            }
            _ => return None,
        }
    }
    let base = parts.join("/");
    let mut candidates = BTreeSet::new();
    if known.contains(base.as_str()) {
        candidates.insert(base.clone());
    }
    if std::path::Path::new(&base).extension().is_none() {
        for ext in ["ts", "tsx", "js", "jsx", "mts", "cts", "mjs", "cjs", "ets"] {
            for p in [format!("{base}.{ext}"), format!("{base}/index.{ext}")] {
                if known.contains(p.as_str()) {
                    candidates.insert(p);
                }
            }
        }
    }
    (candidates.len() == 1 && candidates.contains(&chosen)).then_some(chosen)
}
impl Consumer {
    pub(super) fn link(
        self,
        path: &str,
        hooks: &BTreeMap<String, Hooks>,
        known: &BTreeSet<&str>,
        covered: &BTreeSet<&str>,
        paths: &Paths,
    ) -> Option<Edge> {
        let target = direct_file(path, &self.binding.module, known, paths)?;
        if covered.contains(target.as_str()) || target == path {
            return None;
        }
        let [dst] = hooks.get(&target)?.get(&self.binding.name)?.as_slice() else {
            return None;
        };
        Some(Edge {
            source: self.from,
            target: dst.clone(),
            kind: "calls".into(),
            line: Some(self.line),
            column: Some(self.column),
            provenance: "heuristic".into(),
            metadata: serde_json::json!({"basis":"rtk-generated-hook-import","runtimeVerified":false}),
        })
    }
}
