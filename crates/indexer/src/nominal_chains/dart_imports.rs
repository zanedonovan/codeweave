//! One exact Dart sibling library supplies a declared factory-result supertype.
//! No package resolution, source retention, global target-name fallback or runtime dispatch.
use super::*;

#[derive(Default)]
pub(super) struct Bridge {
    providers: BTreeMap<String, Library>,
    paths: BTreeMap<String, usize>,
    pending: Vec<Pending>,
}
struct Library {
    unit: File,
    methods: BTreeMap<(usize, String, String), String>,
}
struct Pending {
    path: String,
    import: String,
    parent: String,
    member: String,
    need: BTreeSet<String>,
    edge: Edge,
}
fn sibling(root: Node, src: &str, path: &str) -> Option<String> {
    let mut imports = kids(root).filter(|n| n.kind() == "import_or_export");
    let uri = crate::language_dependencies::dart_plain_import_uri(imports.next()?, src)?;
    if imports.next().is_some()
        || uri.contains('/')
        || uri.len() > 255
        || uri == ".dart"
        || kids(root).any(|n| {
            !matches!(
                n.kind(),
                "import_or_export" | "class_definition" | "function_signature" | "function_body"
            )
        })
        || deep(root).any(|n| {
            matches!(
                n.kind(),
                "part_directive"
                    | "part_of_directive"
                    | "extension_declaration"
                    | "extension_type_declaration"
                    | "library_augmentation"
            )
        })
    {
        return None;
    }
    let imported = path
        .rsplit_once('/')
        .map_or_else(|| uri.to_owned(), |(dir, _)| format!("{dir}/{uri}"));
    (imported != path).then_some(imported)
}
/// A closed scope: no parameter/local binding, loop, catch, pattern or nested
/// closure can shadow a type spelling in the written factory call.
fn direct_sites<'s>(root: Node, src: &'s str) -> Vec<(Site, usize, &'s str)> {
    let mut out = Vec::new();
    let top: Vec<_> = kids(root).collect();
    for pair in top.windows(2) {
        let [sig, body] = [pair[0], pair[1]];
        if sig.kind() != "function_signature"
            || body.kind() != "function_body"
            || token(body, "async")
            || token(body, "sync")
            || kids(body).count() != 1
            || kids(sig).count() != 3
            || !child(sig, "formal_parameter_list").is_some_and(|p| kids(p).next().is_none())
        {
            continue;
        }
        let (Some(name), Some(block)) = (name(sig, "name", src), child(body, "block")) else {
            continue;
        };
        let Some(sites) = kids(block)
            .map(|stmt| {
                (stmt.kind() == "expression_statement")
                    .then(|| dart::site(stmt, src))
                    .flatten()
            })
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        out.extend(sites.into_iter().map(|site| (site, sig.start_byte(), name)));
    }
    out
}
fn identities(g: &GraphFile) -> BTreeMap<&str, usize> {
    let mut ids = BTreeMap::new();
    for node in &g.nodes {
        *ids.entry(node.id.as_str()).or_default() += 1;
    }
    ids
}
fn anchored<'a>(
    g: &GraphFile,
    anchors: &Anchors<'a>,
    ids: &BTreeMap<&str, usize>,
    at: usize,
    name: &str,
    qualified: &str,
    kind: &str,
) -> Option<&'a cg_core::Node> {
    let n = single(anchors.get(&(at, name))?)?;
    (n.kind == kind
        && n.qualified_name == qualified
        && n.file_path == g.path
        && ids.get(n.id.as_str()) == Some(&1))
    .then_some(*n)
}
fn target(
    g: &GraphFile,
    anchors: &Anchors,
    ids: &BTreeMap<&str, usize>,
    at: usize,
    owner: &str,
    name: &str,
) -> Option<String> {
    Some(
        anchored(
            g,
            anchors,
            ids,
            at,
            name,
            &format!("{owner}::{name}"),
            "method",
        )?
        .id
        .clone(),
    )
}
impl Library {
    fn collect(g: &GraphFile, file: &File, anchors: &Anchors) -> Self {
        let ids = identities(g);
        let mut methods = BTreeMap::new();
        let mut types = file.types.clone();
        for (owner, classes) in &mut types {
            let Some(Some(class)) = single(classes) else {
                continue;
            };
            if anchored(g, anchors, &ids, class.at, owner, owner, "class").is_none() {
                *classes = vec![None];
                continue;
            }
            for (name, members) in &class.methods {
                let Some(Some(fun)) = single(members) else {
                    continue;
                };
                if let Some(id) = target(g, anchors, &ids, fun.at, owner, name) {
                    methods.insert((fun.at, owner.clone(), name.clone()), id);
                }
            }
        }
        Self {
            unit: File {
                types,
                shadows: file.shadows.clone(),
                ..Default::default()
            },
            methods,
        }
    }
}
impl Bridge {
    pub fn observe_path(&mut self, path: &str) {
        *self.paths.entry(path.to_ascii_lowercase()).or_default() += 1;
    }
    pub fn scan(&mut self, g: &GraphFile, root: Node, src: &str, file: &File) {
        if !file.external
            && !file.types.is_empty()
            && kids(root).all(|n| n.kind() == "class_definition")
        {
            self.providers.insert(
                g.path.clone(),
                Library::collect(g, file, &anchors_for(g, src)),
            );
            return;
        }
        let Some(import) = sibling(root, src, &g.path) else {
            return;
        };
        let sites = direct_sites(root, src);
        if sites.is_empty() {
            return;
        }
        let anchors = anchors_for(g, src);
        let ids = identities(g);
        let mut refs = BTreeMap::<(usize, &str), Vec<&Reference>>::new();
        for (i, off) in crate::lexical::reference_positions(
            src,
            g.references
                .iter()
                .enumerate()
                .filter(|(_, r)| r.reference_kind == "calls"),
        ) {
            let r = &g.references[i];
            refs.entry((off, &r.reference_name)).or_default().push(r);
        }
        for (s, caller_at, caller_name) in sites {
            let (Some(factory), Some(name)) = (&s.factory, &s.member) else {
                continue;
            };
            if !s.args.is_empty() || name.starts_with('_') {
                continue;
            }
            let expected = format!("{}.{factory}().{name}", s.first);
            let Some(r) = refs.get(&(s.at, expected.as_str())).and_then(|v| single(v)) else {
                continue;
            };
            if r.scip_symbol.is_some()
                || !r.candidates.is_empty()
                || r.source_file_path.as_deref().is_some_and(|p| p != g.path)
            {
                continue;
            }
            let Some(caller) = anchored(
                g,
                &anchors,
                &ids,
                caller_at,
                caller_name,
                caller_name,
                "function",
            ) else {
                continue;
            };
            if caller.id != r.from_node_id {
                continue;
            }
            let mut need = BTreeSet::new();
            let Some(c) = resolve(file, &s.first, &mut need) else {
                continue;
            };
            let Some(result) = factory_result(c, &s, "") else {
                continue;
            };
            let Some(local) = resolve(file, result, &mut need) else {
                continue;
            };
            let Some(selected) = member(file, result, name, "", &mut need) else {
                continue;
            };
            let (parent, resolved) = match selected {
                Member::Missing(parent) => (parent, String::new()),
                Member::Local { at, owner } => {
                    // Preserve the nearer local decision only for the same direct imported-supertype profile.
                    let Some(parent) = local.parent.as_deref() else {
                        continue;
                    };
                    if file.types.contains_key(parent) || file.shadows.contains(parent) {
                        continue;
                    }
                    let Some(id) = target(g, &anchors, &ids, at, owner, name) else {
                        continue;
                    };
                    (parent, id)
                }
            };
            if parent.starts_with('_') {
                continue;
            }
            self.pending.push(Pending { path: g.path.clone(), import: import.clone(), parent: parent.into(), member: name.clone(), need,
                edge: Edge { source: caller.id.clone(), target: resolved, kind: "calls".into(), line: Some(r.line), column: Some(r.column), provenance: "heuristic".into(),
                    metadata: serde_json::json!({"basis":"dart-explicit-import-factory-result","runtimeVerified":false}), ..Default::default() } });
        }
    }
    pub fn apply(
        self,
        covered: &BTreeSet<&str>,
        census: &BTreeMap<(String, String), u32>,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        for mut p in self.pending {
            if covered.contains(p.path.as_str())
                || covered.contains(p.import.as_str())
                || self.paths.get(&p.import.to_ascii_lowercase()) != Some(&1)
                || !p
                    .need
                    .iter()
                    .all(|n| census.get(&("dart".into(), n.clone())) == Some(&1))
            {
                continue;
            }
            let Some(lib) = self.providers.get(&p.import) else {
                continue;
            };
            let mut need = BTreeSet::new();
            if resolve(&lib.unit, &p.parent, &mut need).is_none() {
                continue;
            }
            if p.edge.target.is_empty() {
                let Some(Member::Local { at, owner }) =
                    member(&lib.unit, &p.parent, &p.member, "", &mut need)
                else {
                    continue;
                };
                if owner.starts_with('_') {
                    continue;
                }
                let Some(id) = lib.methods.get(&(at, owner.into(), p.member.clone())) else {
                    continue;
                };
                p.edge.target = id.clone();
            }
            out.entry(p.path).or_default().push(p.edge);
        }
        out
    }
}
