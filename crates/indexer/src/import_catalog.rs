//! Operations on explicit inventories, not a filesystem, compiler or classpath.
//! No I/O and no search outside the objects supplied by the caller.
use crate::{
    es_modules::Module,
    project_paths::{language, Paths},
};
use cg_core::Node;
use serde::Serialize;
fn file_path(s: &str) -> bool {
    s.len() <= 1024
        && !s.contains(['\\', '\0', ':'])
        && s.split('/').all(|c| !matches!(c, "" | "." | ".."))
}
/// Return the winning relative import in the plain, manifest-free ECMAScript
/// profile. The input file catalog must be complete for the caller's purpose.
pub fn relative_import(from: &str, spec: &str, lang: &str, files: &[String]) -> Option<String> {
    if !language(lang)
        || !file_path(from)
        || !(spec.starts_with("./") || spec.starts_with("../"))
        || spec.len() > 1024
        || spec.contains(['#', '?', '%', '\\', '\0', ':'])
        || files.len() > 65536
        || !files.iter().all(|f| file_path(f))
    {
        return None;
    }
    Paths::inventory(files.iter().cloned()).module(from, spec)
}
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportMapping {
    pub local_name: String,
    pub specifier: String,
    pub imported_name: Option<String>,
    pub type_only: bool,
}
/// Observed source import declarations, not exported symbols or proof that
/// the declarations are active. A Python file may contain imports in scopes.
pub fn source_imports(from: &str, source: &str, lang: &str) -> anyhow::Result<Vec<ImportMapping>> {
    anyhow::ensure!(
        file_path(from) && source.len() <= 4 * 1024 * 1024,
        "outside source input bounds"
    );
    let file = cg_extract::extract(from, source, lang)?;
    anyhow::ensure!(file.diagnostics.is_empty(), "partial source input");
    if lang == "python" {
        return Ok(crate::resolution::python_mappings(&file));
    }
    let Some(m) = Module::parse(lang, source) else {
        anyhow::bail!("unsupported source import syntax")
    };
    Ok(m.declared_imports()
        .map(|(k, b)| ImportMapping {
            local_name: k.to_owned(),
            specifier: b.module.clone(),
            imported_name: Some(b.name.clone()),
            type_only: b.type_only,
        })
        .collect())
}
fn jvm_ident(s: &str) -> bool {
    let mut b = s.chars();
    b.next().is_some_and(|c| c == '_' || c.is_alphabetic())
        && b.all(|c| c == '_' || c.is_alphanumeric())
}
/// Form the exact top-level JVM declaration lookup key. No wildcards,
/// default-package lookups, nested types, escaped identifiers or arrays.
pub fn jvm_import_key(lang: &str, kind: &str, spelling: &str) -> Option<String> {
    if !matches!(lang, "java" | "kotlin")
        || kind != "imports"
        || spelling.len() > 1024
        || !spelling.split('.').all(jvm_ident)
    {
        return None;
    }
    let (pkg, name) = spelling.rsplit_once('.')?;
    Some(format!("{pkg}::{name}"))
}
pub(crate) fn unique<I: Iterator>(mut i: I) -> Option<I::Item> {
    let first = i.next()?;
    i.next().is_none().then_some(first)
}
/// Candidate from an explicitly supplied catalog of top-level declarations.
/// The caller controls the catalog. No existence, visibility or classpath
/// claim is implied; the graph adds source/SCIP/visibility guards separately.
pub fn jvm_candidate<'a>(
    lang: &str,
    kind: &str,
    spelling: &str,
    nodes: &'a [Node],
) -> Option<&'a Node> {
    if nodes.len() > 65_536 {
        return None;
    }
    let key = jvm_import_key(lang, kind, spelling)?;
    let (_, name) = key.rsplit_once("::")?;
    let n = unique(nodes.iter().filter(|n| n.qualified_name == key))?;
    (n.name == name
        && !n.id.is_empty()
        && matches!(n.language.as_str(), "java" | "kotlin")
        && (matches!(n.kind.as_str(), "class" | "interface" | "enum")
            || (lang == "kotlin"
                && n.language == "kotlin"
                && matches!(n.kind.as_str(), "function" | "type_alias"))))
    .then_some(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn node(q: &str, name: &str, id: &str) -> Node {
        serde_json::from_value(serde_json::json!({"id":id,"kind":"class","name":name,"qualifiedName":q,"filePath":"SeparateName.java","language":"java","startLine":1,"endLine":1})).unwrap()
    }
    #[test]
    fn exact_jvm_catalog_is_not_a_classpath_or_unique_short_name() {
        let q = "org.demo::Model";
        let real = node(q, "Model", "true");
        let other = node("unrelated::Model", "Model", "no");
        let mut rows = vec![other, real.clone()];
        assert_eq!(
            jvm_candidate("kotlin", "imports", "org.demo.Model", &rows)
                .unwrap()
                .id,
            "true"
        );
        for (lang, kind, s) in [
            ("go", "imports", "org.demo.Model"),
            ("java", "calls", "org.demo.Model"),
            ("java", "imports", "org.demo.*"),
            ("java", "imports", "org.demo.Model[]"),
            ("kotlin", "imports", "Model"),
            ("java", "imports", "org..Model"),
            ("java", "imports", "org.demo.3Model"),
        ] {
            assert!(jvm_candidate(lang, kind, s, &rows).is_none());
        }
        let mut top = real.clone();
        top.language = "kotlin".into();
        top.kind = "function".into();
        assert!(jvm_candidate("java", "imports", "org.demo.Model", &[top.clone()]).is_none());
        assert!(jvm_candidate("kotlin", "imports", "org.demo.Model", &[top]).is_some());
        let mut dup = real;
        dup.id = "second".into();
        rows.push(dup);
        assert!(jvm_candidate("kotlin", "imports", "org.demo.Model", &rows).is_none());
    }
    #[test]
    fn relative_inventory_is_ordered_confined_and_source_mappings_preserve_aliases() {
        let files = ["lib/target/index.ts", "lib/target.ts", "outside.ts"].map(String::from);
        assert_eq!(
            relative_import("lib/c.ts", "./target", "typescript", &files).as_deref(),
            Some("lib/target.ts")
        );
        for spec in [
            "../../outside",
            "/outside",
            "target",
            "./target?raw",
            "./target%2fts",
        ] {
            assert!(relative_import("lib/c.ts", spec, "typescript", &files).is_none());
        }
        let rows = source_imports(
            "x.py",
            "import one.two\nimport other.name as alias\nfrom .local import value as item\n",
            "python",
        )
        .unwrap();
        assert!(rows.iter().any(|r| r.local_name == "one"
            && r.specifier == "one.two"
            && r.imported_name.is_none()));
        assert!(rows
            .iter()
            .any(|r| r.local_name == "alias" && r.specifier == "other.name"));
        assert!(rows.iter().any(|r| r.local_name == "item"
            && r.specifier == ".local"
            && r.imported_name.as_deref() == Some("value")));
        assert!(source_imports("../escape.ts", "import 'outside'", "typescript").is_err());
    }
}
