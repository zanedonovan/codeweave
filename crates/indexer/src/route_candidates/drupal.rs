//! Drupal syntax indicators are not classpath declarations, deployment or resolved hooks.
use super::{metadata, Candidates, MAX_SITES};
use crate::factory_sites::{atom, children, text, tree};
use anyhow::{ensure, Result};
use cg_core::Reference;
use serde_json::Value;
pub fn detects(manifest: Option<&str>, paths: &[String]) -> bool {
    if let Some(v) = manifest
        .filter(|m| m.len() <= 1024 * 1024)
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
    {
        if v["name"].as_str().is_some_and(|s| s.starts_with("drupal/"))
            || v["type"].as_str().is_some_and(|s| s.starts_with("drupal-"))
            || ["require", "require-dev"]
                .iter()
                .filter_map(|k| v[*k].as_object())
                .any(|m| m.keys().any(|k| k.starts_with("drupal/")))
        {
            return true;
        }
    }
    if paths.len() > 10000 {
        return false;
    }
    let indicators: std::collections::BTreeSet<_> = paths
        .iter()
        .filter_map(|p| p.strip_suffix(".info.yml"))
        .collect();
    paths.iter().any(|p| {
        [".routing.yml", ".module", ".install", ".theme"]
            .iter()
            .any(|ext| p.strip_suffix(ext).is_some_and(|s| indicators.contains(s)))
    })
}
pub fn claims(name: &str) -> bool {
    name.len() <= 1024
        && (name.strip_prefix("hook_").is_some_and(identifier) || handler(name).is_some())
}
pub(crate) fn identifier(s: &str) -> bool {
    let mut b = s.bytes();
    b.next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && b.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
pub(crate) fn handler(name: &str) -> Option<(&str, Option<&str>)> {
    let s = name.strip_prefix("\\Drupal\\")?;
    let (path, method) = if let Some((p, m)) = s.split_once(':') {
        let m = m.strip_prefix(':').unwrap_or(m);
        if !identifier(m) {
            return None;
        }
        (p, Some(m))
    } else {
        (s, None)
    };
    (path.len() <= 512 && path.contains('\\') && path.split('\\').all(identifier))
        .then_some((path, method))
}
pub(super) fn inspect(path: &str, src: &str, result: &mut Candidates) -> Result<()> {
    if path.ends_with(".routing.yml") {
        let g = cg_extract::extract(path, src, "yaml")?;
        for mut n in g.nodes.into_iter().filter(|n| n.kind == "route") {
            n.metadata = metadata("drupal");
            result.nodes.push(n)
        }
        result.references = g.references;
    } else if [".module", ".theme", ".install", ".inc"]
        .iter()
        .any(|e| path.ends_with(e))
    {
        let Some(t) = tree("php", src) else {
            return Ok(());
        };
        let prefix = path
            .rsplit('/')
            .next()
            .unwrap_or(path)
            .rsplit_once('.')
            .map(|x| format!("{}_", x.0))
            .unwrap_or_default();
        for n in children(t.root_node()).filter(|n| n.kind() == "function_definition") {
            let Some(name) = atom(n, "name", src) else {
                continue;
            };
            let doc = n
                .prev_named_sibling()
                .filter(|c| {
                    c.kind() == "comment" && src[c.end_byte()..n.start_byte()].trim().is_empty()
                })
                .map(|c| text(c, src))
                .filter(|s| s.starts_with("/**"))
                .and_then(|s| s.split_once("Implements hook_"))
                .and_then(|x| x.1.split_once("()"))
                .map(|x| x.0)
                .filter(|s| identifier(s));
            if let Some(h) = doc.or_else(|| name.strip_prefix(&prefix).filter(|s| identifier(s))) {
                let line = n.start_position().row as u32 + 1;
                result.references.push(Reference {
                    from_node_id: cg_kernel::node_id(path, "function", name, line),
                    reference_name: format!("hook_{h}"),
                    reference_kind: "references".into(),
                    line,
                    column: src[n.start_byte() - n.start_position().column..n.start_byte()]
                        .encode_utf16()
                        .count() as u32,
                    ..Default::default()
                });
            }
        }
    }
    ensure!(
        result.nodes.len() <= MAX_SITES && result.references.len() <= MAX_SITES,
        "too many Drupal candidates"
    );
    Ok(())
}
