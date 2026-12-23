//! Refuse default Lombok projections when this checkout itself supplies a
//! provider or a configuration file. Never read configuration values and never
//! search above the selected repository root.
use anyhow::Result;
use cap_std::fs::Dir;
use cg_core::{Edge, GraphFile, Node};
use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::Path;

fn modeled(n: &Node) -> bool {
    n.metadata["model"] == "lombok-source-projection"
}

// A namespace node is already a parsed, valid Java identifier path. Its
// first identifier starts at byte zero, and may be followed by CST trivia.
fn provider_namespace(n: &Node) -> bool {
    n.kind == "namespace"
        && n.name.strip_prefix("lombok").is_some_and(|tail| {
            tail.is_empty()
                || tail.starts_with(['.', '/'])
                || tail.chars().next().is_some_and(char::is_whitespace)
        })
}

pub(crate) fn filter(dir: &Dir, files: &mut [GraphFile]) -> Result<BTreeSet<String>> {
    let own_provider = files
        .iter()
        .filter(|f| f.language == "java")
        .any(|f| f.nodes.iter().any(provider_namespace));
    let mut vetoed = BTreeSet::new();
    let mut cache = BTreeMap::new();
    for file in files
        .iter_mut()
        .filter(|f| f.language == "java" && f.nodes.iter().any(modeled))
    {
        let mut blocked = own_provider;
        if !blocked {
            for parent in Path::new(&file.path).ancestors().skip(1) {
                let present = if let Some(value) = cache.get(parent) {
                    *value
                } else {
                    let result = match dir.symlink_metadata(parent.join("lombok.config")) {
                        Ok(_) => true, // Includes symlinks, never follows the config itself.
                        Err(e) if e.kind() == ErrorKind::NotFound => false,
                        Err(e) => return Err(e.into()),
                    };
                    cache.insert(parent.to_path_buf(), result);
                    result
                };
                if present {
                    blocked = true;
                    break;
                }
            }
        }
        if blocked {
            file.nodes.retain(|n| {
                if modeled(n) {
                    vetoed.insert(n.id.clone());
                    false
                } else {
                    true
                }
            });
        }
    }
    if !vetoed.is_empty() {
        for f in files {
            f.references.retain(|r| !vetoed.contains(&r.from_node_id));
            remove_dangling(&mut f.edges, &vetoed);
        }
    }
    Ok(vetoed)
}

pub(crate) fn remove_dangling(edges: &mut Vec<Edge>, absent: &BTreeSet<String>) {
    if !absent.is_empty() {
        edges.retain(|e| !absent.contains(&e.source) && !absent.contains(&e.target));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_default_projections_depend_on_checkout_scope_not_config_values() {
        let temp = tempfile::tempdir().unwrap();
        let dir = Dir::open_ambient_dir(temp.path(), cap_std::ambient_authority()).unwrap();
        dir.create_dir_all("app/model").unwrap();
        let src = "package p; import lombok.Getter; @Getter class Data {int value;}";
        let f = cg_extract::extract("app/model/Data.java", src, "java").unwrap();
        let scoped = |files: &[GraphFile]| {
            let mut work = files.to_vec();
            let ids = filter(&dir, &mut work).unwrap();
            assert!(work
                .iter()
                .flat_map(|f| &f.edges)
                .all(|e| !ids.contains(&e.source) && !ids.contains(&e.target)));
            (ids, work)
        };
        let original = f
            .nodes
            .iter()
            .find(|n| n.name == "getValue" && modeled(n))
            .unwrap();
        assert_eq!(original.metadata["processorVerified"], false);
        assert!(scoped(std::slice::from_ref(&f)).0.is_empty());
        dir.write("app/lombok.config", [0xff, 0xff]).unwrap();
        assert!(scoped(std::slice::from_ref(&f)).0.contains(&original.id));
        dir.remove_file("app/lombok.config").unwrap();
        dir.create_dir("elsewhere").unwrap();
        dir.write("elsewhere/lombok.config", [0xff]).unwrap();
        assert!(scoped(std::slice::from_ref(&f)).0.is_empty());
        let provider = cg_extract::extract(
            "elsewhere/Getter.java",
            "package lombok; public @interface Getter {}",
            "java",
        )
        .unwrap();
        assert!(scoped(&[f.clone(), provider]).0.contains(&original.id));
        assert!(scoped(std::slice::from_ref(&f)).0.is_empty());
        for body in [
            "package p; @interface Getter {} @Getter class X {int value;}",
            "package p; import company.Getter; @Getter class X {int value;}",
            "package p; @audit.Getter class X {int value;}",
            "package p; import lombok.*; @Getter class X {int value;}",
            "package p; import lombok.Getter; @Getter class X extends Parent { int value; }",
            "package p; import lombok.Data; import lombok.Getter; @Data class X { @Getter(AccessLevel.NONE) int value; }",
            "package p; @lombok.experimental.Accessors(fluent=true) @lombok.Getter class X {int value;}",
        ] {
            let g=cg_extract::extract("X.java",body,"java").unwrap();
            assert!(!g.nodes.iter().any(modeled),"{body}");
        }
        let written = cg_extract::extract(
            "X.java",
            "@lombok.Getter class X { private int value; public int getValue() { return value; } }",
            "java",
        )
        .unwrap();
        assert!(written
            .nodes
            .iter()
            .any(|n| n.name == "getValue" && !modeled(n)));
        let historical =
            cg_extract::extract_raw("X.java", "@company.Getter class X {int value;}", "java")
                .unwrap();
        assert!(historical
            .nodes
            .iter()
            .any(|n| n.name == "getValue" && !modeled(n)));
    }
}
