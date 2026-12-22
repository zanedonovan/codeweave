//! Test directory context and publication, not just a list of supported filename suffixes.
use cg_core::Store;
use cg_indexer::{index, IndexOptions};
use std::{collections::BTreeSet, fs, path::Path};
use tempfile::tempdir;
const TYPES: &[&str] = &[
    "anim",
    "animator",
    "color",
    "drawable",
    "font",
    "layout",
    "menu",
    "mipmap",
    "navigation",
    "transition",
    "values",
    "xml",
];
fn put(p: &Path, file: &str, s: &str) {
    let p = p.join(file);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap()
}
fn publish(st: &mut Store, p: &Path) -> BTreeSet<String> {
    index(st, p, "app", &IndexOptions::default()).unwrap();
    st.snapshot("app")
        .unwrap()
        .unwrap()
        .files
        .into_iter()
        .map(|f| f.path)
        .collect()
}
#[test]
fn standard_qualified_resource_roots_are_pruned_but_raw_and_lookalikes_are_not() {
    let t = tempdir().unwrap();
    let p = t.path();
    let mut store = Store::memory().unwrap();
    for typ in TYPES {
        for suffix in ["", "-en-rUS", "-b+sr+Latn+RS-v28"] {
            put(
                p,
                &format!("mobile/src/main/res/{typ}{suffix}/nested/asset.xml"),
                "<doc/>",
            );
        }
    }
    let kept = [
        "res/raw/sample.xml",
        "res/layoutEngine/source.ts",
        "res/xml-extra_/retained.xml",
        "res/layout-/retained.xml",
        "res/values--en/retained.xml",
        "src/main/resources/values/sample.xml",
        "misc/drawable/sample.xml",
        "project.gradle/resdata/layout/a.xml",
        "app/src/Foo.java",
    ];
    for path in kept {
        put(
            p,
            path,
            if path.ends_with(".ts") {
                "export const value = 1;"
            } else if path.ends_with(".java") {
                "class Foo {}"
            } else {
                "<doc/>"
            },
        )
    }
    let paths = publish(&mut store, p);
    for path in kept {
        assert!(paths.contains(path), "missing unrelated {path}");
    }
    assert!(
        !paths.iter().any(|p| p.starts_with("mobile/src/main/res/")),
        "unexpected {paths:?}"
    );
}
#[test]
fn restore_a_default_with_ignore_negation_then_revoke_it_and_respect_explicit_exclude() {
    let t = tempdir().unwrap();
    let p = t.path();
    let mut store = Store::memory().unwrap();
    let raw = "app/res/raw/bundle.xml";
    let typed = "app/res/values-es/strings.xml";
    let other = "app/res/values-fr/strings.xml";
    for f in [raw, typed, other] {
        put(p, f, "<resources/>");
    }
    let base = publish(&mut store, p);
    assert_eq!(base, BTreeSet::from([raw.into()]));
    put(p, ".gitignore", "!app/res/values-es/\n");
    let restored = publish(&mut store, p);
    assert!(restored.contains(typed));
    assert!(restored.contains(raw));
    assert!(!restored.contains(other));
    put(
        p,
        "spannercg.json",
        r#"{"include":["app/res/"],"exclude":["app/res/values-es/"]}"#,
    );
    let explicit = publish(&mut store, p);
    assert!(!explicit.contains(typed));
    assert!(!explicit.contains(other));
    assert!(explicit.contains(raw));
    fs::remove_file(p.join("spannercg.json")).unwrap();
    fs::remove_file(p.join(".gitignore")).unwrap();
    assert_eq!(publish(&mut store, p), base);
}
