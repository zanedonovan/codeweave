//! Some upstream walkers visit an identical definition twice (Dart), or emit
//! the same upstream ID for distinct same-line declarations (R). Normalize
//! before storage, but preserve raw-row identities for edge/reference decoding.
use cg_core::Node;
use std::collections::{BTreeMap, BTreeSet, HashSet};
type Position = (u32, u32, u32, u32);
fn span(n: &Node) -> Position {
    (n.start_line, n.start_column, n.end_line, n.end_column)
}
pub(super) struct Identity {
    pub nodes: Vec<Node>,
    ids: Vec<String>,
    ambiguous: BTreeSet<String>,
}
impl Identity {
    pub fn from_rows(mut nodes: Vec<Node>, canonical: bool) -> Self {
        let mut ids: Vec<_> = nodes.iter().map(|n| n.id.clone()).collect();
        let unique = ids.iter().collect::<HashSet<_>>().len() == ids.len();
        if !canonical || unique {
            return Self {
                nodes,
                ids,
                ambiguous: BTreeSet::new(),
            };
        }
        let mut groups: BTreeMap<String, BTreeMap<Position, Vec<usize>>> = BTreeMap::new();
        for (i, n) in nodes.iter().enumerate() {
            groups
                .entry(n.id.clone())
                .or_default()
                .entry(span(n))
                .or_default()
                .push(i);
        }
        let mut keep = HashSet::new();
        let mut ambiguous = BTreeSet::new();
        for (id, positions) in groups {
            let conflict = positions.len() > 1;
            if conflict {
                ambiguous.insert(id.clone());
            }
            for (pos, rows) in positions {
                let preferred = *rows
                    .iter()
                    .max_by_key(|&&i| {
                        (
                            nodes[i].qualified_name.matches("::").count(),
                            nodes[i].qualified_name.len(),
                            &nodes[i].qualified_name,
                        )
                    })
                    .unwrap();
                keep.insert(preferred);
                if rows.len() > 1 {
                    let aliases: BTreeSet<_> = rows
                        .iter()
                        .map(|&i| nodes[i].qualified_name.clone())
                        .filter(|q| q != &nodes[preferred].qualified_name)
                        .collect();
                    if !aliases.is_empty() {
                        nodes[preferred].metadata["alternateQualifiedNames"] =
                            serde_json::json!(aliases);
                    }
                }
                let newid = if conflict {
                    nodes[preferred].metadata["upstreamId"] = serde_json::json!(id);
                    format!("{id}@{}:{}-{}:{}", pos.0, pos.1, pos.2, pos.3)
                } else {
                    id.clone()
                };
                for i in rows {
                    ids[i] = newid.clone();
                }
                nodes[preferred].id = newid;
            }
        }
        let nodes = nodes
            .into_iter()
            .enumerate()
            .filter_map(|(i, n)| keep.contains(&i).then_some(n))
            .collect();
        Self {
            ids,
            nodes,
            ambiguous,
        }
    }
    pub fn row_id(&self, i: u32) -> Option<&str> {
        self.ids.get(i as usize).map(String::as_str)
    }
    pub fn ambiguous(&self, id: &str) -> bool {
        self.ambiguous.contains(id)
    }
}
