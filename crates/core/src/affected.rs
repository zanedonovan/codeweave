//! File-level impact is evidence from the indexed revision, not a coverage proof.
use anyhow::{ensure, Context, Result};
use globset::Glob;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::collections::{BTreeSet, VecDeque};

const PATH_LIMIT: usize = 4096;
const FRONTIER_LIMIT: usize = 2048;
pub(crate) const DEPENDENTS: &str = r#"
SELECT DISTINCT src.path
FROM node target JOIN edge e ON e.repo=target.repo AND e.dst=target.id
JOIN node src ON src.repo=e.repo AND src.id=e.src
WHERE target.repo=?1 AND target.path=?2 AND src.path!=?2 AND e.kind NOT IN ('contains','possible_php_include_source_target')
UNION
SELECT DISTINCT src.path
FROM node target JOIN ref r ON r.scip=target.scip AND r.repo=target.repo
JOIN node src ON src.repo=r.repo AND src.id=r.src
WHERE target.repo=?1 AND target.path=?2 AND src.path!=?2 AND target.scip IS NOT NULL AND r.kind NOT IN ('contains','possible_php_include_source_target')
AND (SELECT count(*) FROM node t WHERE t.scip=target.scip)=1
ORDER BY 1 LIMIT ?3"#;
// Separate uncertain source-navigation evidence from definite file summaries.
pub(crate) const POSSIBLE_PHP_DEPENDENTS: &str = r#"
SELECT DISTINCT src.path
FROM node target JOIN edge e ON e.repo=target.repo AND e.dst=target.id
JOIN node src ON src.repo=e.repo AND src.id=e.src
WHERE target.repo=?1 AND target.path=?2 AND src.path!=?2
AND e.kind='possible_php_include_source_target'
ORDER BY 1 LIMIT ?3"#;


pub(crate) fn test_name(path: &str) -> bool {
    let mut parts = path.split('/').rev();
    let filename = parts.next().unwrap_or_default();
    let (stem, ext) = filename.rsplit_once('.').unwrap_or((filename, ""));
    // Preserve case for camel-case boundaries: latest.kt and manifest.kt are
    // production-shaped, whereas CallTest.kt and FooTestCase.java are not.
    let typed_suffix = matches!(ext, "kt" | "kts" | "java" | "scala" | "swift" | "cs")
        && ["Test", "Tests", "TestCase", "Spec", "Specs"]
            .iter()
            .any(|s| stem.ends_with(s));
    parts.any(|dir| {
        matches!(
            dir.to_ascii_lowercase().as_str(),
            "tests" | "test" | "__tests__" | "e2e" | "spec" | "specs"
        ) || matches!(
            dir,
            "jvmTest" | "commonTest" | "androidTest" | "iosTest" | "integrationTest" | "unitTest"
        )
    }) || typed_suffix
        || {
            let name = filename.to_ascii_lowercase();
            name.contains(".test.")
                || name.contains(".spec.")
                || name.ends_with("_test.go")
                || name.starts_with("test_") && name.ends_with(".py")
                || name.ends_with("_test.py")
        }
}
pub(crate) fn affected(db: &Connection, repo: &str, a: &Value) -> Result<Value> {
    let paths = a
        .get("files")
        .and_then(Value::as_array)
        .context("files must be an array")?;
    ensure!(
        paths.len() <= PATH_LIMIT,
        "at most {PATH_LIMIT} changed files"
    );
    let depth = a
        .get("depth")
        .map(|v| v.as_u64().context("depth must be an integer"))
        .transpose()?
        .unwrap_or(5);
    ensure!(depth <= 10, "depth exceeds 10");
    let filter = a
        .get("filter")
        .map(|v| v.as_str().context("filter must be a glob"))
        .transpose()?
        .map(Glob::new)
        .transpose()?
        .map(|g| g.compile_matcher());
    let is_test = |path: &str| {
        filter
            .as_ref()
            .map_or_else(|| test_name(path), |p| p.is_match(path))
    };
    let mut changed = BTreeSet::new();
    let mut tests = BTreeSet::new();
    let mut missing = BTreeSet::new();
    let mut queue = VecDeque::new();
    let mut visited = BTreeSet::new();
    let mut found = BTreeSet::new();
    let mut truncated = false;
    for v in paths {
        let p = v
            .as_str()
            .context("files must contain strings")?
            .trim()
            .replace('\\', "/");
        let p = p.strip_prefix("./").unwrap_or(&p);
        ensure!(
            !p.is_empty() && p.len() <= 4096 && !p.split('/').any(|s| matches!(s, ".." | "." | "")),
            "invalid relative file path {p:?}"
        );
        if !changed.insert(p.to_owned()) {
            continue;
        }
        let exists: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM file WHERE repo=? AND path=?)",
            params![repo, p],
            |r| r.get(0),
        )?;
        if !exists {
            missing.insert(p.to_string());
        }
        if is_test(p) {
            tests.insert(p.to_owned());
        } else if exists {
            queue.push_back((p.to_owned(), 0));
        }
        visited.insert(p.to_owned());
    }
    let mut st = db.prepare_cached(DEPENDENTS)?;
    while let Some((path, d)) = queue.pop_front() {
        if d >= depth {
            continue;
        }
        // A visited input or an edge traversed from another seed can consume SQL
        // rows without consuming the global discovery budget. Keep a separate
        // lookahead sentinel so omitted SQL rows can never look like completeness.
        let scan_limit = FRONTIER_LIMIT + 1;
        let rows = st.query_map(params![repo, path, scan_limit + 1], |r| {
            r.get::<_, String>(0)
        })?;
        for (index, row) in rows.enumerate() {
            let dep = row?;
            if index == scan_limit {
                truncated = true;
                break;
            }
            if visited.contains(&dep) {
                continue;
            }
            if found.len() >= FRONTIER_LIMIT {
                truncated = true;
                break;
            }
            visited.insert(dep.clone());
            found.insert(dep.clone());
            if is_test(&dep) {
                tests.insert(dep);
            } else {
                queue.push_back((dep, d + 1));
            }
        }
    }
    Ok(
        json!({"changedFiles":changed,"affectedTests":tests,"totalDependentsTraversed":found.len(),"missingFiles":missing,"truncated":truncated,"scope":"static relationships in this repository only; unindexed tests and runtime edges are not known"}),
    )
}

#[cfg(test)]
mod role_tests {
    use super::test_name;
    #[test]
    fn source_set_and_typed_suffix_are_not_incidental_lowercase_or_a_demo_role() {
        for p in [
            "src/jvmTest/kotlin/X.kt",
            "module/src/androidTest/java/X.kt",
            "Sources/SessionTests.swift",
            "CaseTestCase.java",
            "FooSpec.scala",
            "src/__tests__/X.ts",
        ] {
            assert!(test_name(p), "{p}");
        }
        for p in [
            "src/latest/F.kt",
            "src/manifest.kt",
            "src/contestEntry.ts",
            "demo/Example.kt",
            "fixtures/Input.swift",
            "benchmarks/Foo.java",
        ] {
            assert!(!test_name(p), "{p}");
        }
    }
}
