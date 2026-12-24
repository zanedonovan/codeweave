//! Source-free certificates for ordinary bare JS/TS function calls.
//! A reference name normalized from a member expression is insufficient.
use cg_core::{Edge, GraphFile};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(crate) struct Sites(BTreeSet<(String, u32, u32)>);
fn pos(n: Node<'_>, s: &str, end: bool) -> (u32, u32) {
    let (b, p) = if end {
        (n.end_byte(), n.end_position())
    } else {
        (n.start_byte(), n.start_position())
    };
    (
        p.row as u32 + 1,
        s[b - p.column..b].encode_utf16().count() as u32,
    )
}
type Anchors<'a> = BTreeMap<(&'a str, (u32, u32), (u32, u32)), Option<&'a str>>;
fn owner<'a>(anchors: &Anchors<'a>, n: Node<'_>, s: &'a str) -> Option<&'a str> {
    let mut at = n.parent();
    for _ in 0..96 {
        let v = at?;
        if v.kind() == "function_declaration" {
            let name = v.child_by_field_name("name")?;
            if name.kind() != "identifier" {
                return None;
            }
            let name = s.get(name.byte_range())?;
            return anchors
                .get(&(name, pos(v, s, false), pos(v, s, true)))
                .copied()
                .flatten();
        }
        if matches!(
            v.kind(),
            "method_definition"
                | "arrow_function"
                | "function_expression"
                | "generator_function"
                | "generator_function_declaration"
                | "class_declaration"
        ) {
            return None;
        }
        at = v.parent();
    }
    None
}
impl Sites {
    pub(crate) fn from_tree(f: &GraphFile, s: &str, root: Node<'_>) -> Self {
        if root.has_error()
            || !matches!(
                f.language.as_str(),
                "typescript" | "javascript" | "tsx" | "jsx"
            )
            || f.references.len() > 65536
            || f.nodes.len() > 65536
        {
            return Self::default();
        }
        let mut anchors = Anchors::new();
        for n in f.nodes.iter().filter(|n| n.kind == "function") {
            let key = (
                n.name.as_str(),
                (n.start_line, n.start_column),
                (n.end_line, n.end_column),
            );
            anchors
                .entry(key)
                .and_modify(|v| *v = None)
                .or_insert((n.id.len() <= 1024).then_some(n.id.as_str()));
        }
        let mut counts = BTreeMap::new();
        for r in f.references.iter().filter(|r| r.reference_kind == "calls") {
            *counts
                .entry((r.from_node_id.as_str(), r.line, r.column))
                .or_insert(0usize) += 1;
        }
        let mut out = BTreeSet::new();
        for (i, off) in crate::lexical::reference_positions(
            s,
            f.references
                .iter()
                .enumerate()
                .filter(|(_, r)| r.reference_kind == "calls"),
        ) {
            let r = &f.references[i];
            if counts.get(&(r.from_node_id.as_str(), r.line, r.column)) != Some(&1)
                || r.from_node_id.len() > 1024
            {
                continue;
            }
            let Some(site) = root.descendant_for_byte_range(off, off.saturating_add(1)) else {
                continue;
            };
            if site.kind() != "identifier"
                || site.start_byte() != off
                || s.get(site.byte_range()) != Some(r.reference_name.as_str())
            {
                continue;
            }
            let Some(call) = site.parent().filter(|p| {
                p.kind() == "call_expression" && p.child_by_field_name("function") == Some(site)
            }) else {
                continue;
            };
            let Some(arguments) = call.child_by_field_name("arguments") else {
                continue;
            };
            if !s[site.end_byte()..arguments.start_byte()].trim().is_empty() {
                continue;
            }
            if owner(&anchors, site, s) != Some(r.from_node_id.as_str()) {
                continue;
            }
            out.insert((r.from_node_id.clone(), r.line, r.column));
        }
        Self(out)
    }
    pub(crate) fn parse(f: &GraphFile, s: &str) -> Self {
        if !matches!(
            f.language.as_str(),
            "typescript" | "javascript" | "tsx" | "jsx"
        ) {
            return Self::default();
        }
        let mut p = Parser::new();
        let Some(tree) = cg_kernel::grammar_for(&f.language)
            .and_then(|g| p.set_language(&g).ok())
            .and_then(|_| p.parse(s, None))
        else {
            return Self::default();
        };
        Self::from_tree(f, s, tree.root_node())
    }
    pub(crate) fn mark(&self, edges: &mut [Edge]) {
        for e in edges {
            if e.kind != "calls"
                || e.provenance != "heuristic"
                || !e.metadata.as_object().is_some_and(|o| o.len() == 1)
                || !matches!(
                    e.metadata["basis"].as_str(),
                    Some("same-file" | "esm-export")
                )
            {
                continue;
            }
            if let (Some(line), Some(col)) = (e.line, e.column) {
                if self.0.contains(&(e.source.clone(), line, col)) {
                    e.metadata["ordinaryDirect"] = serde_json::json!(true);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn exact_bare_site_not_normalized_member_or_missing_owner() {
        let code="function reset(){}\nfunction get(){return {reset}}\nfunction caller(){reset(); get().reset();}\n";
        let f = cg_extract::extract("source.ts", code, "typescript").unwrap();
        let caller = f.nodes.iter().find(|n| n.name == "caller").unwrap();
        let refs: Vec<_> = f
            .references
            .iter()
            .filter(|r| {
                r.from_node_id == caller.id
                    && r.reference_kind == "calls"
                    && r.reference_name == "reset"
            })
            .collect();
        assert!(!refs.is_empty());
        let mut edges: Vec<_> = refs
            .iter()
            .map(|r| Edge {
                source: r.from_node_id.clone(),
                target: "reset".into(),
                kind: "calls".into(),
                line: Some(r.line),
                column: Some(r.column),
                provenance: "heuristic".into(),
                metadata: json!({"basis":"same-file"}),
            })
            .collect();
        let proof = Sites::parse(&f, code);
        proof.mark(&mut edges);
        assert_eq!(
            edges
                .iter()
                .filter(|e| e.metadata["ordinaryDirect"] == true)
                .count(),
            1
        );
        // Force a normalizer-like bare reference at the member site if the raw
        // extractor did not emit that spelling. Exact AST identity still vetoes it.
        let member = code.lines().nth(2).unwrap().rfind("reset").unwrap() as u32;
        let mut other = f.clone();
        other.references.push(cg_core::Reference {
            from_node_id: caller.id.clone(),
            reference_name: "reset".into(),
            reference_kind: "calls".into(),
            line: 3,
            column: member,
            ..Default::default()
        });
        let mut edge = Edge {
            source: caller.id.clone(),
            target: "reset".into(),
            kind: "calls".into(),
            line: Some(3),
            column: Some(member),
            provenance: "heuristic".into(),
            metadata: json!({"basis":"same-file"}),
        };
        Sites::parse(&other, code).mark(std::slice::from_mut(&mut edge));
        assert!(edge.metadata.get("ordinaryDirect").is_none());
    }
}
