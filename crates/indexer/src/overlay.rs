//! Match compiler symbol identities to extracted declarations. Never treat
//! every mention of a callable as an invocation; SCIP roles aren't call roles.
use crate::wire::{Document, Index};
use anyhow::{bail, ensure, Context, Result};
use cg_core::{GraphFile, Node, Reference, Snapshot};
use prost::Message;
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
mod header;
pub use header::{scip_grouping_digest, scip_header, ScipHeader};
mod inputs;
pub use inputs::discover_scip_inputs;
#[derive(Default, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OverlayStats {
    pub documents: usize,
    pub covered_files: usize,
    pub definitions: usize,
    pub references: usize,
    pub unmatched: usize,
    pub outside_corpus: usize,
    pub relationships: usize,
}
pub type Docs = BTreeMap<String, Document>;
pub fn load(paths: &[PathBuf]) -> Result<Docs> {
    let inputs = inputs::Inputs::discover(paths)?;
    let mut docs = Docs::new();
    inputs.parse_each(|p, bytes| {
        let index = Index::decode(bytes)
            .with_context(|| format!("invalid SCIP protobuf: {}", p.display()))?;
        ensure!(
            !index.docs.is_empty(),
            "--scip: no documents in {}",
            p.display()
        );
        for d in index.docs {
            check_path(&d.path)?;
            match docs.entry(d.path.clone()) {
                std::collections::btree_map::Entry::Vacant(e) => {
                    e.insert(d);
                }
                std::collections::btree_map::Entry::Occupied(e) => {
                    ensure!(e.get() == &d, "conflicting SCIP documents for {}", d.path)
                }
            }
        }
        Ok(())
    })?;
    Ok(docs)
}
fn check_path(p: &str) -> Result<()> {
    ensure!(
        !p.is_empty()
            && p.len() <= 4096
            && !p.contains(['\\', '\0'])
            && p.as_bytes().get(1) != Some(&b':')
            && !p.split('/').any(|p| matches!(p, "" | "." | "..")),
        "noncanonical SCIP document path: {p:?}"
    );
    Ok(())
}
pub fn align(docs: Docs, paths: &BTreeSet<&str>) -> Result<(Docs, usize)> {
    let mut out = Docs::new();
    let mut misses = 0;
    let suffixes = suffix::Suffixes::new(paths);
    for (rel, d) in docs {
        let p = if let Some(&p) = paths.get(rel.as_str()) {
            Some(p)
        } else {
            suffixes.unique(&rel)
        };
        if let Some(p) = p {
            ensure!(
                out.insert(p.into(), d).is_none(),
                "overlapping SCIP paths for {p}"
            );
        } else {
            misses += 1
        }
    }
    Ok((out, misses))
}
mod covered_imports;
mod descriptor;
mod go_names;
mod inspect;
mod java_names;
pub(crate) mod java_dispatch;
mod js_names;
mod kotlin_names;
mod python_names;
mod suffix;
pub use inspect::{inspect_scip_documents, parse_scip_descriptor};
mod rust_names;
use descriptor::bare;
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Pos(u32, u32);
fn byte_column(text: &str, col: i32, enc: i32) -> Result<Option<usize>> {
    let col = usize::try_from(col).context("negative SCIP column")?;
    if enc == 1 || (enc == 0 && text.is_ascii()) {
        ensure!(text.is_char_boundary(col), "invalid SCIP byte column");
        return Ok(Some(col));
    }
    if enc == 0 {
        return Ok(None);
    } // no trustworthy encoding for this Unicode line
    ensure!(enc == 2 || enc == 3, "unknown SCIP position encoding");
    let mut offset = 0;
    for (i, c) in text.char_indices() {
        if offset == col {
            return Ok(Some(i));
        }
        offset += if enc == 2 { c.len_utf16() } else { 1 };
    }
    ensure!(
        offset == col,
        "SCIP column outside text or splits a surrogate pair"
    );
    Ok(Some(text.len()))
}
fn inner<'a>(nodes: impl Iterator<Item = &'a Node>, at: Pos) -> Option<&'a Node> {
    let mut best = None;
    let mut unique = true;
    for n in nodes {
        let (s, e) = (
            Pos(n.start_line, n.start_column),
            Pos(n.end_line, n.end_column),
        );
        if !(s <= at && at < e) {
            continue;
        }
        let key = (std::cmp::Reverse(s), e);
        match best {
            None => {
                best = Some((n, key));
                unique = true
            }
            Some((_, k)) if key < k => {
                best = Some((n, key));
                unique = true
            }
            Some((_, k)) if k == key => unique = false,
            _ => {}
        }
    }
    if unique {
        best.map(|(n, _)| n)
    } else {
        None
    }
}
pub fn apply(
    files: &mut [GraphFile],
    docs: &Docs,
    prior: Option<&Snapshot>,
    outside: usize,
) -> Result<OverlayStats> {
    let mut stats = OverlayStats {
        documents: docs.len() + outside,
        outside_corpus: outside,
        ..Default::default()
    };
    let old: BTreeMap<_, _> = prior
        .into_iter()
        .flat_map(|s| &s.files)
        .map(|f| (f.path.as_str(), f))
        .collect();
    let import_ids = (!docs.is_empty()).then(|| covered_imports::Ids::new(files));
    let kotlin_enabled = files
        .iter()
        .any(|f| f.language == "kotlin" && docs.contains_key(&f.path));
    let mut kotlin_claims = kotlin_names::Claims::default();
    let mut applied_pins = BTreeSet::new();
    for f in files.iter_mut() {
        let Some(d) = docs.get(&f.path) else { continue };
        let src = f
            .source
            .as_deref()
            .context("missing source for SCIP overlay")?;
        if !d.text.is_empty() {
            ensure!(d.text == src, "stale SCIP embedded text for {}", f.path);
        }
        let dh = format!("{:x}", Sha256::digest(d.encode_to_vec()));
        if let Some(last) = old.get(f.path.as_str()) {
            if d.text.is_empty()
                && last.content_hash != f.content_hash
                && last.nodes.iter().any(|n| {
                    n.kind == "file"
                        && n.metadata.get("scipDocumentHash").and_then(|v| v.as_str()) == Some(&dh)
                })
            {
                bail!("changed source with unchanged SCIP document {}; regenerate matching SCIP or explicitly drop coverage",f.path)
            }
        }
        let lines = src
            .split('\n')
            .map(|s| s.strip_suffix('\r').unwrap_or(s))
            .collect::<Vec<_>>();
        let go = (f.language == "go").then(|| go_names::inspect(f, src));
        let java = (f.language == "java").then(|| java_names::inspect(f, src));
        let kotlin = (f.language == "kotlin").then(|| kotlin_names::inspect(f, src));
        let js = matches!(
            f.language.as_str(),
            "javascript" | "jsx" | "typescript" | "tsx"
        )
        .then(|| js_names::inspect(f, src));
        let rust = (f.language == "rust").then(|| rust_names::declarations(f, src));
        let python = (f.language == "python").then(|| python_names::inspect(f, src));
        let defs = rust
            .as_ref()
            .or_else(|| js.as_ref().map(|j| &j.names))
            .or_else(|| python.as_ref().map(|p| &p.names));
        let mut pins: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut refs = vec![];
        for o in &d.occurrences {
            let Some((name, shape)) = descriptor::full(&o.symbol) else {
                continue;
            };
            let (l, c, el, ec) = o.span().context("missing SCIP symbol range")?;
            ensure!(
                l >= 0 && c >= 0 && ec >= 0 && (l, c) <= (el, ec),
                "invalid SCIP range"
            );
            let line = *lines
                .get(l as usize)
                .with_context(|| format!("SCIP location outside {}:{}", f.path, l as i64 + 1))?;
            let endline = *lines
                .get(el as usize)
                .context("SCIP range end outside source")?;
            let Some(byte) = byte_column(line, c, d.encoding)? else {
                stats.unmatched += 1;
                continue;
            };
            let Some(endbyte) = byte_column(endline, ec, d.encoding)? else {
                stats.unmatched += 1;
                continue;
            };
            let at = Pos(l as u32 + 1, line[..byte].encode_utf16().count() as u32);
            if o.roles & 1 != 0 {
                if let Some(kotlin) = &kotlin {
                    if l == el {
                        if let Some(id) = kotlin.definition(
                            (l as usize, byte, endbyte),
                            &line[byte..endbyte],
                            &name,
                            shape,
                            &o.symbol,
                        ) {
                            kotlin_claims.kotlin(&o.symbol);
                            pins.entry(id.into()).or_default().insert(o.symbol.clone());
                            continue;
                        }
                    }
                    stats.unmatched += 1;
                    continue;
                }
                if let Some(java) = &java {
                    if l == el {
                        if let Some(id) = java.definition(
                            (l as usize, byte, endbyte),
                            &line[byte..endbyte],
                            &name,
                            shape,
                        ) {
                            pins.entry(id.into()).or_default().insert(o.symbol.clone());
                            continue;
                        }
                    }
                    stats.unmatched += 1;
                    continue;
                }
                if let Some(go) = &go {
                    if el == l && &line[byte..endbyte] == name.as_ref() {
                        if let Some(def) = go
                            .names
                            .get(&(l as usize, byte, endbyte))
                            .filter(|def| def.shape == shape)
                        {
                            pins.entry(def.id.clone())
                                .or_default()
                                .insert(o.symbol.clone());
                            continue;
                        }
                    }
                    stats.unmatched += 1;
                    continue;
                }
                if let Some(defs) = defs {
                    if el != l {
                        stats.unmatched += 1;
                        continue;
                    }
                    let token = &line[byte..endbyte];
                    let matches_name = if f.language == "rust" {
                        token.strip_prefix("r#").unwrap_or(token)
                            == name.strip_prefix("r#").unwrap_or(name.as_ref())
                    } else {
                        token == name
                    };
                    if let Some(id) = defs
                        .get(&(l as usize, byte, endbyte))
                        .filter(|_| matches_name)
                    {
                        pins.entry(id.clone()).or_default().insert(o.symbol.clone());
                    } else {
                        stats.unmatched += 1
                    }
                    continue;
                }
                if let Some(n) = inner(
                    f.nodes
                        .iter()
                        .filter(|n| n.name == name && n.kind != "file" && n.kind != "import"),
                    at,
                ) {
                    pins.entry(n.id.clone())
                        .or_default()
                        .insert(o.symbol.clone());
                } else {
                    stats.unmatched += 1;
                }
            } else {
                let caller = inner(
                    f.nodes.iter().filter(|n| {
                        matches!(
                            n.kind.as_str(),
                            "function"
                                | "method"
                                | "class"
                                | "struct"
                                | "trait"
                                | "enum"
                                | "component"
                                | "variable"
                                | "constant"
                                | "property"
                                | "interface"
                                | "protocol"
                        )
                    }),
                    at,
                )
                .or_else(|| f.nodes.iter().find(|n| n.kind == "file"));
                let Some(caller) = caller else {
                    stats.unmatched += 1;
                    continue;
                };
                let spelled = if el == l { &line[byte..endbyte] } else { "" };
                let invoked = if let Some(j) = &js {
                    l == el && j.calls.contains(&(l as usize, byte, endbyte))
                } else if let Some(go) = &go {
                    l == el && go.calls.contains(shape, l as usize, byte, endbyte)
                } else if let Some(java) = &java {
                    l == el && java.invoked((l as usize, byte, endbyte), spelled, &name, shape)
                } else if let Some(p) = &python {
                    l == el && p.calls.contains(&(l as usize, byte, endbyte))
                } else if let Some(kotlin) = &kotlin {
                    l == el
                        && kotlin.invoked(
                            (l as usize, byte, endbyte),
                            spelled,
                            &name,
                            shape,
                            &caller.id,
                        )
                } else {
                    let matching_call_site = f.references.iter().any(|r| {
                        r.from_node_id == caller.id
                            && r.reference_kind == "calls"
                            && r.line == at.0
                            && (r.column == at.1
                                || r.reference_name.rsplit(['.', ':']).next() == Some(spelled)
                                    && r.column <= at.1
                                    && at.1 - r.column
                                        <= r.reference_name.encode_utf16().count() as u32)
                    });
                    matching_call_site
                        && el == l
                        && endline[endbyte..].trim_start().starts_with('(')
                };
                let kind = if o.roles & 2 != 0 {
                    "imports"
                } else if invoked {
                    "calls"
                } else {
                    "references"
                };
                refs.push(Reference {
                    from_node_id: caller.id.clone(),
                    reference_name: name.into(),
                    reference_kind: kind.into(),
                    line: at.0,
                    column: at.1,
                    scip_symbol: Some(o.symbol.clone()),
                    ..Default::default()
                });
            }
        }
        if kotlin_enabled {
            kotlin_claims.candidates(&f.path, &pins);
        }
        for n in &mut f.nodes {
            if n.kind == "file" {
                if !n.metadata.is_object() {
                    n.metadata = json!({});
                }
                n.metadata["scipDocumentHash"] = json!(dh);
            }
            if let Some(set) = pins.get(&n.id) {
                if set.len() == 1 {
                    n.scip_symbol = set.first().cloned();
                    if kotlin_enabled {
                        applied_pins.insert((f.path.clone(), n.id.clone()));
                    }
                    stats.definitions += 1
                } else {
                    stats.unmatched += set.len();
                }
            }
        }
        if let (Some(j), Some(ids)) = (js.as_ref(), import_ids.as_ref()) {
            ids.append(f, &j.imports);
        }
        f.references = refs;
        stats.references += f.references.len();
        stats.covered_files += 1;
    }
    let (removed, total) = kotlin_claims.retract(files, &applied_pins);
    stats.definitions -= removed;
    stats.unmatched += total;
    let mut types: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for n in files.iter().flat_map(|f| &f.nodes) {
        if let Some(k) = &n.scip_symbol {
            types.entry(k.clone()).or_default().insert(n.kind.clone());
        }
    }
    for f in files {
        let Some(d) = docs.get(&f.path) else { continue };
        for info in &d.symbols {
            let mut defs = f
                .nodes
                .iter()
                .filter(|n| n.scip_symbol.as_deref() == Some(&info.symbol));
            let Some(owner) = defs.next() else { continue };
            if defs.next().is_some() {
                continue;
            }
            for rel in &info.relations {
                if !rel.implementation {
                    continue;
                }
                let Some(name) = bare(&rel.symbol) else {
                    continue;
                };
                // A duplicate compiler key carrying incompatible kinds cannot
                // justify classifying an inheritance relationship as extends or implements.
                if types.get(&rel.symbol).is_some_and(|kinds| kinds.len() > 1) {
                    stats.unmatched += 1;
                    continue;
                }
                let k = if info.symbol.ends_with(").") && rel.symbol.ends_with(").") {
                    "overrides"
                } else if types.get(&rel.symbol).is_some_and(|set| {
                    set.len() == 1
                        && set
                            .iter()
                            .any(|s| matches!(s.as_str(), "interface" | "trait" | "protocol"))
                }) {
                    "implements"
                } else {
                    "extends"
                };
                f.references.push(Reference {
                    from_node_id: owner.id.clone(),
                    reference_name: name.into(),
                    reference_kind: k.into(),
                    line: owner.start_line,
                    column: owner.start_column,
                    scip_symbol: Some(rel.symbol.clone()),
                    ..Default::default()
                });
                stats.relationships += 1;
            }
        }
    }
    Ok(stats)
}

#[cfg(test)]
mod tests;
