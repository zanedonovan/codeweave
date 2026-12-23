//! A Shopify JSON template's direct section declarations. JSON validity comes
//! from serde_json; CST is used solely to retain original byte ranges and to
//! reject duplicate keys that decoding into a JSON object would overwrite.
use super::Writer;
use std::collections::BTreeMap;
use tree_sitter::{Node, Parser};

fn single(n: Node<'_>) -> Option<Node<'_>> {
    (n.named_child_count() == 1)
        .then(|| n.named_child(0))
        .flatten()
}
fn object<'t>(n: Node<'t>, src: &str) -> Option<BTreeMap<String, Node<'t>>> {
    let map = single(n).filter(|x| x.kind() == "flow_mapping")?;
    if map.named_child_count() > 2048 {
        return None;
    }
    let mut fields = BTreeMap::new();
    for i in 0..map.named_child_count() {
        let pair = map.named_child(i)?;
        if pair.kind() != "flow_pair" {
            return None;
        }
        let key = pair.child_by_field_name("key")?;
        let k = src.get(key.byte_range())?;
        if k.len() > 1024 {
            return None;
        }
        let key = serde_json::from_str::<String>(k).ok()?;
        if fields
            .insert(key, pair.child_by_field_name("value")?)
            .is_some()
        {
            return None;
        }
    }
    Some(fields)
}
fn relative(s: &str) -> bool {
    !s.is_empty()
        && s.split('/')
            .all(|c| !c.is_empty() && !matches!(c, "." | "..") && !c.contains(['\\', '\0', ':']))
}
/// Resolve a section spelling under this one template's theme, never by
/// walking the filesystem or guessing a closer file from its basename.
pub fn target(template: &str, reference: &str) -> Option<String> {
    if !template.ends_with(".json") || !relative(template) {
        return None;
    }
    let mut matches = template
        .split('/')
        .enumerate()
        .filter(|(_, part)| *part == "templates");
    let (index, _) = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    let name = reference
        .strip_prefix("sections/")?
        .strip_suffix(".liquid")?;
    if !valid_name(name) {
        return None;
    }
    let owner = template
        .split('/')
        .take(index)
        .collect::<Vec<_>>()
        .join("/");
    Some(if owner.is_empty() {
        reference.into()
    } else {
        format!("{owner}/{reference}")
    })
}
fn valid_name(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}
pub(super) fn write(w: &mut Writer<'_>, file: &str) {
    if target(w.path, "sections/test.liquid").is_none()
        || serde_json::from_str::<serde_json::Value>(w.src).is_err()
    {
        return;
    }
    let mut p = Parser::new();
    if p.set_language(&tree_sitter_yaml::LANGUAGE.into()).is_err() {
        return;
    }
    let Some(t) = p.parse(w.src, None) else {
        return;
    };
    let root = t.root_node();
    if root.has_error() {
        return;
    }
    let Some(top) = single(root).and_then(single).and_then(|n| object(n, w.src)) else {
        return;
    };
    let Some(sections) = top.get("sections").and_then(|n| object(*n, w.src)) else {
        return;
    };
    // Dependency graph, not an occurrence index: retain one real source
    // witness per target. JSON object ordering must not choose a later site.
    let mut first_sites = BTreeMap::<&str, usize>::new();
    for entry in sections.values() {
        let Some(v) = object(*entry, w.src).and_then(|fields| fields.get("type").copied()) else {
            continue;
        };
        let Some(raw) = w.src.get(v.byte_range()) else {
            continue;
        };
        let Some(name) = raw
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .filter(|s| valid_name(s))
        else {
            continue;
        };
        let at = v.start_byte() + 1;
        first_sites
            .entry(name)
            .and_modify(|first| *first = (*first).min(at))
            .or_insert(at);
    }
    for (name, at) in first_sites {
        w.reference(file, &format!("sections/{name}.liquid"), "references", at);
    }
}

#[cfg(test)]
mod tests {
    use super::target;

    #[test]
    fn repeated_dependency_retains_the_earliest_source_witness() {
        let source = r#"{"sections":{"z":{"type":"banner"},"a":{"type":"banner"}}}"#;
        let f = crate::extract("templates/index.json", source, "liquid").unwrap();
        assert_eq!(f.references.len(), 1);
        assert_eq!(f.references[0].reference_name, "sections/banner.liquid");
        assert_eq!(
            f.references[0].column as usize,
            source.find("banner").unwrap()
        );
    }

    #[test]
    fn exact_theme_scope_and_slug_only() {
        let r = "sections/layer-1_x.liquid";
        for (src, want) in [
            ("templates/product.json", r),
            (
                "a/theme/templates/customers/test.json",
                "a/theme/sections/layer-1_x.liquid",
            ),
        ] {
            assert_eq!(target(src, r).as_deref(), Some(want));
        }
        for src in [
            "/templates/x.json",
            "../templates/x.json",
            "a/templates/b/templates/x.json",
            "a/Templates/x.json",
            "templates/x.liquid",
            "sections/x.json",
            "a://templates/x.json",
        ] {
            assert_eq!(target(src, r), None);
        }
        for bad in [
            "sections/.liquid",
            "sections/a/b.liquid",
            "sections/../x.liquid",
            "sections/escaped%2Fname.liquid",
            "Sections/x.liquid",
            "sections/名.liquid",
        ] {
            assert_eq!(target("templates/x.json", bad), None);
        }
    }
}
