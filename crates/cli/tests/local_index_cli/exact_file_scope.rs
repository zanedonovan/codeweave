//! Exact source archive controls prepared for the guarded prior product
//! diagnostic: original #173 Session fixture plus intentional nested paths.
use super::*;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const FIXTURE: &str = include_str!("exact_file_scope.json");
#[derive(Deserialize)]
struct Fixture {
    original_sha256: String,
    files: BTreeMap<String, BTreeMap<String, String>>,
    sha256: BTreeMap<String, BTreeMap<String, String>>,
    queries: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    label: String,
    tool: String,
    args: Value,
    before: Value,
    after: Value,
    repo: String,
    file_view: bool,
}
fn collect_identity(case: &Case, v: &Value) -> Value {
    assert_eq!(v["repo"], case.repo, "{}", case.label);
    assert_eq!(
        v["revisions"][case.repo.as_str()],
        v["revision"],
        "{}",
        case.label
    );
    if case.file_view {
        if let Some(code) = v.get("code") {
            assert_eq!(code["available"], false, "{}", case.label);
        }
        if let Some(file) = v.get("file") {
            return file.clone();
        }
        let mut files = v["files"].as_array().unwrap().clone();
        files.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
        return json!(files);
    }
    let rows = if case.tool == "node" {
        let nodes = v["nodes"].as_array().unwrap();
        for n in nodes {
            assert_eq!(n["code"]["available"], false, "{}", case.label);
        }
        nodes.iter().collect::<Vec<_>>()
    } else if let Some(root) = v.get("root") {
        vec![root]
    } else {
        v["matches"].as_array().unwrap().iter().collect()
    };
    let mut identities = Vec::new();
    for row in rows {
        assert_eq!(row["repo"], case.repo, "{}", case.label);
        identities.push([
            row["filePath"].as_str().unwrap(),
            row["qualifiedName"].as_str().unwrap(),
            row["kind"].as_str().unwrap(),
        ]);
    }
    if case.tool == "node" || identities.len() != 1 {
        assert_eq!(v["ambiguous"], identities.len() > 1, "{}", case.label);
    }
    if case.tool != "node" && identities.is_empty() {
        assert_eq!(v["found"], false, "{}", case.label);
    }
    identities.sort();
    json!(identities)
}
fn expected(case: &Case) -> Value {
    if let Some(rows) = case.after.as_array() {
        let mut rows = rows.clone();
        rows.sort_by(|a, b| a.to_string().cmp(&b.to_string()));
        json!(rows)
    } else {
        case.after.clone()
    }
}
#[test]
fn exact_file_scope_matches_public_queries_across_nested_and_foreign_paths() -> Result<()> {
    let fixture: Fixture = serde_json::from_str(FIXTURE)?;
    assert_eq!(
        fixture.original_sha256,
        "2cd56c2af2a64eb90111b69f2e7fc121946abbb62ad6d10d00b5b4374fb91fbd"
    );
    let t = tempdir()?;
    let db = t.path().join("graph.sqlite");
    let mut revisions = BTreeMap::new();
    for (repo, files) in &fixture.files {
        let root = t.path().join(repo);
        fs::create_dir(&root)?;
        for (name, body) in files {
            assert_eq!(
                format!("{:x}", Sha256::digest(body.as_bytes())),
                fixture.sha256[repo][name]
            );
            let p = root.join(name);
            fs::create_dir_all(p.parent().unwrap())?;
            fs::write(p, body)?;
        }
        let published = index(t.path(), &db, repo, &root, "index", false)?;
        assert_eq!(published["published"], true);
        revisions.insert(repo.clone(), published["revision"].clone());
    }
    assert_eq!(fixture.queries.len(), 39);
    assert_eq!(
        fixture
            .queries
            .iter()
            .filter(|c| c.before != c.after)
            .count(),
        18
    );
    let st = Store::open_read_only(&db)?;
    let held = st.read_view()?;
    for case in &fixture.queries {
        let mut cmd = selected(t.path(), &db, &case.repo);
        cmd.arg("--json").arg(&case.tool);
        if let Some(symbol) = case.args["symbol"].as_str() {
            cmd.arg(symbol);
        }
        if let Some(file) = case.args["file"].as_str() {
            cmd.args(["--file", file]);
        }
        if let Some(line) = case.args["line"].as_u64() {
            cmd.args(["--line", &line.to_string()]);
        }
        if case.args["includeCode"] == true {
            cmd.arg("--include-code");
        }
        let cli = ok(cmd.output()?)?;
        let native = held.query(Some(&case.repo), &case.tool, &case.args)?;
        assert_eq!(cli, native, "{}: CLI/held SDK", case.label);
        assert_eq!(cli["revision"], revisions[&case.repo], "{}", case.label);
        assert_eq!(
            collect_identity(case, &cli),
            expected(case),
            "{}",
            case.label
        );
    }
    drop(held);
    drop(st);
    for repo in fixture.files.keys() {
        let root = t.path().join(repo);
        let noop = index(t.path(), &db, repo, &root, "sync", false)?;
        assert_eq!(noop["published"], false);
        assert_eq!(noop["revision"], revisions[repo]);
    }
    Ok(())
}
