//! Static source dependencies in files where a compiler owns all symbolic resolution.
//! This is an indexed-file relation, not the runtime loader or a SCIP call.
use super::*;
use crate::factory_sites::{children, text};
use cg_core::Edge;
use cg_kernel::ts::Node as Ast;
pub(super) struct Site {
    spec: String,
    line: u32,
    col: u32,
    type_only: bool,
}
pub(super) fn sites(root: Ast<'_>, src: &str) -> Vec<Site> {
    children(root)
        .filter(|n| n.kind() == "import_statement")
        .filter_map(|n| {
            let s = n.child_by_field_name("source")?;
            if s.kind() != "string" {
                return None;
            }
            let mut it = children(s);
            let lit = it.next()?;
            if lit.kind() != "string_fragment" || it.next().is_some() {
                return None;
            }
            let spec = text(lit, src);
            if !(spec.starts_with("./") || spec.starts_with("../"))
                || spec.len() > 4096
                || spec
                    .chars()
                    .any(|c| c.is_control() || matches!(c, '\\' | '?' | '#' | ':' | '%' | '\0'))
            {
                return None;
            }
            let p = s.start_position();
            let col = src[s.start_byte() - p.column..s.start_byte()]
                .encode_utf16()
                .count() as u32
                + 1;
            Some(Site {
                spec: spec.into(),
                line: p.row as u32 + 1,
                col,
                type_only: (0..n.child_count())
                    .filter_map(|i| n.child(i))
                    .any(|x| x.kind() == "type"),
            })
        })
        .collect()
}
const TAG: &str = "covered-static-esm-import";
pub(super) struct Ids(BTreeMap<String, Option<String>>);
impl Ids {
    pub fn new(files: &[GraphFile]) -> Self {
        let mut map = BTreeMap::new();
        for f in files.iter().filter(|f| {
            f.path.rsplit_once('.').is_some_and(|(_, e)| {
                matches!(
                    e,
                    "ts" | "tsx" | "js" | "jsx" | "mts" | "cts" | "mjs" | "cjs"
                )
            })
        }) {
            let mut rows = f
                .nodes
                .iter()
                .filter(|n| n.kind == "file" && n.file_path == f.path);
            let id = rows
                .next()
                .filter(|_| {
                    rows.next().is_none()
                        && matches!(
                            f.language.as_str(),
                            "javascript" | "jsx" | "typescript" | "tsx"
                        )
                })
                .map(|n| n.id.clone());
            // A present but unsupported/ambiguous file remains a competing path.
            map.entry(f.path.clone())
                .and_modify(|v| *v = None)
                .or_insert(id);
        }
        Self(map)
    }
    fn target(&self, from: &str, spec: &str) -> Option<&String> {
        let mut parts: Vec<&str> = from.split('/').collect();
        parts.pop()?;
        let mut prefix = true;
        for s in spec.split('/') {
            match s {
                "." if prefix => (),
                ".." if prefix => {
                    parts.pop()?;
                }
                "" | "." | ".." => return None,
                _ => {
                    parts.push(s);
                    prefix = false;
                }
            }
        }
        if prefix {
            return None;
        }
        let path = parts.join("/");
        let fname = *parts.last()?;
        let mut opts = Vec::new();
        if let Some((_, ext)) = fname.rsplit_once('.') {
            let from = path.rsplit_once('.')?.0;
            let exts: &[&str] = match ext {
                "js" => &["ts", "tsx", "js", "jsx", "d.ts"],
                "jsx" => &["tsx", "jsx", "d.ts"],
                "mjs" => &["mts", "mjs", "d.mts"],
                "cjs" => &["cts", "cjs", "d.cts"],
                "ts" | "tsx" | "mts" | "cts" => std::slice::from_ref(&ext),
                _ => return None,
            };
            opts.extend(exts.iter().map(|e| format!("{from}.{e}")));
        } else {
            for ext in ["ts", "tsx", "js", "jsx", "d.ts"] {
                opts.extend([format!("{path}.{ext}"), format!("{path}/index.{ext}")]);
            }
        }
        let mut matches = opts.iter().filter_map(|p| self.0.get(p));
        let one = matches.next()?;
        matches.next().is_none().then_some(one.as_ref()).flatten()
    }
    pub fn append(&self, f: &mut GraphFile, sites: &[Site]) {
        f.edges.retain(|e| e.metadata["synthesizedBy"] != TAG);
        let Some(Some(owner)) = self.0.get(&f.path) else {
            return;
        };
        for s in sites {
            let Some(dest) = self.target(&f.path, &s.spec) else {
                continue;
            };
            if dest == owner {
                continue;
            }
            f.edges.push(Edge {
                source: owner.clone(),
                target: dest.clone(),
                kind: "imports".into(),
                line: Some(s.line),
                column: Some(s.col),
                provenance: "syntax".into(),
                metadata: json!({"synthesizedBy": TAG, "evidence": "unique-indexed-relative-path",
                    "typeOnlyClause":s.type_only, "runtimeLoadVerified":false}),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn file(p: &str) -> GraphFile {
        GraphFile {
            path: p.into(),
            language: "typescript".into(),
            nodes: vec![cg_core::Node {
                id: p.into(),
                kind: "file".into(),
                file_path: p.into(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }
    #[test]
    fn exact_source_coordinates_static_only_and_ambiguous_destinations() {
        let mut g = file("app/main.ts");
        let ids = Ids::new(&[
            g.clone(),
            file("app/types.ts"),
            file("app/poly.js"),
            file("pkg/one.ts"),
            file("app/both.ts"),
            file("app/both.js"),
            file("app/dir/index.ts"),
            file("app/dir.ts"),
            file("app/ext.d.ts"),
            file("app/ext.ts"),
        ]);
        let src="/* 🌤 */ import type {T} from './types.js';\nimport './poly.js';\nimport {one} from '../pkg/one';\nimport './both.js';\nimport './dir';\nimport './ext';\nconst q = import('./types.js');\nrequire('./types.js');\nexport {one} from '../pkg/one';\nimport 'vendor';\nimport '../../external';\nimport './main.ts';\n";
        let tree = crate::factory_sites::tree("typescript", src).unwrap();
        let s = sites(tree.root_node(), src);
        ids.append(&mut g, &s);
        let es: Vec<_> = g
            .edges
            .iter()
            .map(|e| {
                (
                    e.target.as_str(),
                    e.line,
                    e.column,
                    e.metadata["typeOnlyClause"].as_bool(),
                    e.provenance.as_str(),
                )
            })
            .collect();
        let col = src
            .lines()
            .next()
            .unwrap()
            .split_once("./")
            .unwrap()
            .0
            .encode_utf16()
            .count() as u32;
        assert_eq!(
            es,
            [
                ("app/types.ts", Some(1), Some(col), Some(true), "syntax"),
                ("app/poly.js", Some(2), Some(8), Some(false), "syntax"),
                ("pkg/one.ts", Some(3), Some(19), Some(false), "syntax")
            ]
        );
        let original = g.edges.clone();
        ids.append(&mut g, &s);
        assert_eq!(original, g.edges);
        ids.append(&mut g, &[]);
        assert!(g.edges.is_empty());
    }
    #[test]
    fn unsupported_paths_and_nonunique_ids_abstain() {
        let mut dup = file("src/a.ts");
        dup.nodes.push(dup.nodes[0].clone());
        let ids = Ids::new(&[
            file("src/use.ts"),
            dup,
            file("src/a.js"),
            file("src/k.mts"),
            file("src/z.d.cts"),
            file("src/b.jsx"),
            file("src/m/n.tsx"),
            file("src/sub/index.ts"),
        ]);
        for (spec, want) in [
            ("./k.mjs", Some("src/k.mts")),
            ("./z.cjs", Some("src/z.d.cts")),
            ("./b.jsx", Some("src/b.jsx")),
            ("./m/n.tsx", Some("src/m/n.tsx")),
            ("./sub", Some("src/sub/index.ts")),
            ("./a", None),
            ("./a.ts", None),
            ("./m/../sub", None),
            ("./", None),
            ("../..", None),
            ("./x.json", None),
            ("./m//n", None),
        ] {
            assert_eq!(
                ids.target("src/use.ts", spec).map(String::as_str),
                want,
                "{spec}"
            );
        }
    }
}
