//! Real indexed source and ordinary CLI presentation, not authored response rows.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

const SYMBOL: &str = "resolve_ticket";
const MARKER: &str = "TRAVERSAL_RETAINED_BODY_MARKER";
const RUST: &str = "pub fn rust_leaf_a() {}\npub fn rust_leaf_b() {}\npub fn resolve_ticket() {\n  rust_leaf_a();\n  rust_leaf_b();\n}\npub fn rust_entry_a() { resolve_ticket(); }\npub fn rust_entry_b() { resolve_ticket(); }\npub fn rust_top() { rust_entry_a(); }\n";
const TS: &str = "export function ts_leaf_a() {}\nexport function ts_leaf_b() {}\nexport function resolve_ticket() {\n  ts_leaf_a();\n  ts_leaf_b();\n}\nexport function ts_entry_a() { resolve_ticket(); }\nexport function ts_entry_b() { resolve_ticket(); }\nexport function ts_top() { ts_entry_a(); }\n// TRAVERSAL_RETAINED_BODY_MARKER\n";

struct Lane<'a> {
    path: &'a str,
    prefix: &'a str,
    source: &'a str,
}
fn lanes(ts: &str) -> [Lane<'_>; 2] {
    [
        Lane { path: "src/lib.rs", prefix: "rust", source: RUST },
        Lane { path: "web/tickets.ts", prefix: "ts", source: ts },
    ]
}
type Site = (String, String, u32, u32);
fn expected(lane: &Lane<'_>, removed: bool) -> BTreeSet<Site> {
    let name = |suffix| format!("{}_{suffix}", lane.prefix);
    let mut calls = vec![
        (SYMBOL.to_owned(), name("leaf_a"), 4u32),
        (SYMBOL.to_owned(), name("leaf_b"), 5),
        (name("entry_a"), SYMBOL.to_owned(), 7),
        (name("top"), name("entry_a"), 9),
    ];
    if !(removed && lane.prefix == "ts") {
        calls.push((name("entry_b"), SYMBOL.to_owned(), 8));
    }
    calls.into_iter().map(|(from, to, row)| {
        let line = lane.source.lines().nth(row as usize - 1).unwrap();
        let byte = line.rfind(&format!("{to}(")).unwrap();
        (from, to, row, line[..byte].encode_utf16().count() as u32)
    }).collect()
}

fn witness(store: &Store, ts: &str, retain: bool, removed: bool) -> Result<Snapshot> {
    let snapshot = store.snapshot("r")?.unwrap();
    let raw = store.raw_cache("r")?;
    let ids: BTreeMap<_, _> = snapshot.files.iter().flat_map(|f| &f.nodes)
        .map(|n| (n.id.as_str(), n)).collect();
    for lane in lanes(ts) {
        let f = snapshot.files.iter().find(|f| f.path == lane.path).unwrap();
        assert_eq!(f.source.as_deref(), retain.then_some(lane.source));
        assert!(f.diagnostics.is_empty(), "{}: {:?}", lane.path, f.diagnostics);
        let source = raw.iter().map(|(_, f)| f).find(|f| f.path == lane.path).unwrap();
        let wanted = expected(&lane, removed);
        let functions: BTreeMap<_, _> = source.nodes.iter().filter(|n| n.kind == "function")
            .map(|n| (n.id.as_str(), n.name.as_str())).collect();
        let raw_calls: BTreeSet<Site> = source.references.iter()
            .filter(|r| r.reference_kind == "calls" && functions.contains_key(r.from_node_id.as_str()))
            .map(|r| (functions[r.from_node_id.as_str()].to_owned(), r.reference_name.clone(), r.line, r.column))
            .collect();
        assert_eq!(raw_calls, wanted, "raw call sites in {}", lane.path);
        let actual: Vec<Site> = f.edges.iter().filter(|e| e.kind == "calls")
            .map(|e| {
                let from = ids[e.source.as_str()];
                let to = ids[e.target.as_str()];
                assert_eq!(from.file_path, lane.path);
                assert_eq!(to.file_path, lane.path, "cross-homonym binding");
                (from.name.clone(), to.name.clone(), e.line.unwrap(), e.column.unwrap())
            }).collect();
        assert_eq!(actual.len(), wanted.len(), "duplicate or missing published call");
        assert_eq!(actual.into_iter().collect::<BTreeSet<_>>(), wanted);
    }
    let names: Vec<_> = ids.values().filter(|n| n.name == SYMBOL).collect();
    assert_eq!(names.len(), 2);
    assert_ne!(names[0].id, names[1].id);
    assert!(ids.values().any(|n| n.name == "resolve_ticket_decoy"));
    Ok(snapshot)
}

fn actual_query(cwd: &Path, db: &Path, tool: &str, extra: &[&str], args: Value)
    -> Result<(Value, String)>
{
    let before = archive_bytes(db)?;
    let v = ok(selected(cwd, db, "r").args([tool, SYMBOL]).args(extra).arg("--json").output()?)?;
    let reader = Store::open_read_only(db)?;
    assert_eq!(v, reader.query(Some("r"), tool, &args)?);
    let revision = reader.revision("r")?.unwrap();
    assert_eq!(v["revision"], revision);
    drop(reader);
    let output = selected(cwd, db, "r").args([tool, SYMBOL]).args(extra)
        .arg("--markdown").output()?;
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let md = String::from_utf8(output.stdout)?;
    // Traversal output never carries code in either retention mode.
    assert!(md.len() <= 128 * 1024);
    assert!(md.contains("Static indexed evidence; absence is not proof of no runtime dependency."));
    assert!(md.contains("Use JSON for detailed graph metadata."));
    assert!(md.contains(&revision.replace('-', "\\-").replace(':', "\\:")));
    assert!(!md.contains(MARKER) && !md.contains("```"));
    assert_archive_unchanged(db, before)?;
    Ok((v, md))
}

fn read_group(group: &Value, lane: &Lane<'_>, tool: &str, removed: bool, depth: u32) -> BTreeSet<Site> {
    assert_eq!(group["root"]["name"], SYMBOL);
    assert_eq!(group["root"]["filePath"], lane.path);
    let root = &group["root"];
    let mut nodes = BTreeMap::new();
    nodes.insert(root["id"].as_str().unwrap(), root);
    for n in group["nodes"].as_array().unwrap() {
        assert_eq!(n["filePath"], lane.path);
        assert!(nodes.insert(n["id"].as_str().unwrap(), n).is_none());
        let expected_depth = if n["name"] == format!("{}_top", lane.prefix) { 2 } else { 1 };
        assert_eq!(n["depth"], expected_depth);
    }
    let mut sites = BTreeSet::new();
    for e in group["edges"].as_array().unwrap() {
        assert_eq!(e["kind"], "calls");
        assert_eq!(e["from"]["repo"], "r");
        assert_eq!(e["to"]["repo"], "r");
        assert!(e["provenance"].as_str().is_some_and(|s| !s.is_empty()));
        let from = nodes[e["from"]["id"].as_str().unwrap()];
        let to = nodes[e["to"]["id"].as_str().unwrap()];
        assert!(sites.insert((
            from["name"].as_str().unwrap().to_owned(), to["name"].as_str().unwrap().to_owned(),
            e["line"].as_u64().unwrap() as u32, e["column"].as_u64().unwrap() as u32,
        )));
    }
    let wanted: BTreeSet<_> = expected(lane, removed).into_iter().filter(|(from, to, _, _)| {
        if tool == "callees" { from == SYMBOL }
        else { to == SYMBOL || (tool == "impact" && depth == 2 && from == &format!("{}_top", lane.prefix)) }
    }).collect();
    if group["truncated"] == true {
        assert!(!sites.is_empty() && sites.len() < wanted.len() && sites.is_subset(&wanted));
    } else {
        assert_eq!(sites, wanted);
    }
    // A group cannot retain an isolated/foreign row when the edge was omitted.
    let endpoints: BTreeSet<_> = sites.iter().flat_map(|(f, t, _, _)| [f.as_str(), t.as_str()]).collect();
    assert_eq!(nodes.values().map(|n| n["name"].as_str().unwrap()).collect::<BTreeSet<_>>(), endpoints);
    sites
}

fn verify_groups(value: &Value, md: &str, ts: &str, tool: &str, removed: bool, depth: u32) {
    assert_eq!(value["found"], true);
    assert_eq!(value["ambiguous"], true);
    assert_eq!(value["repo"], "r");
    assert_eq!(value["revisions"]["r"], value["revision"]);
    let matches = value["matches"].as_array().unwrap();
    assert_eq!(matches.len(), 2);
    assert_ne!(matches[0]["id"], matches[1]["id"]);
    let groups = value["groups"].as_array().unwrap();
    assert!(!groups.is_empty());
    assert_eq!(md.matches(" (function)** — ").count(), groups.len());
    let partial = value["groupsTruncated"] == true;
    assert!(md.contains(&format!("{}{} distinct definitions displayed separately.",
        if partial { "At least " } else { "" }, groups.len())));
    assert_eq!(md.contains("Bounded result: additional indexed definitions or evidence omitted."),
        value["truncated"] == true);
    let mut offsets = vec![];
    for group in groups {
        assert!(matches.contains(&group["root"]));
        let root = &group["root"];
        let marker = format!("**`{}` (function)** — `{}`:",
            root["qualifiedName"].as_str().unwrap(), root["filePath"].as_str().unwrap());
        offsets.push(md.find(&marker).expect("complete root heading"));
    }
    assert!(offsets.windows(2).all(|p| p[0] < p[1]));
    for (i, group) in groups.iter().enumerate() {
        let path = group["root"]["filePath"].as_str().unwrap();
        let lane = lanes(ts).into_iter().find(|x| x.path == path).unwrap();
        let other = lanes(ts).into_iter().find(|x| x.path != path).unwrap();
        let sites = read_group(group, &lane, tool, removed, depth);
        let section = &md[offsets[i]..offsets.get(i + 1).copied().unwrap_or(md.len())];
        assert!(!section.contains(other.path) && !section.contains("resolve_ticket_decoy"), "{section}");
        let lower = if group["truncated"] == true { "at least " } else { "" };
        let count = group["nodes"].as_array().unwrap().len();
        let statement = if tool == "impact" {
            format!("Indexed static traversal affects {lower}{count} symbols (runtime impact unverified).")
        } else {
            format!("{lower}{count} related indexed symbols (static evidence).")
        };
        assert!(section.contains(&statement), "{section}");
        assert_eq!(section.matches(" → ").count(), sites.len(), "{section}");
        assert_eq!(section.contains("Bounded traversal: additional indexed evidence may be omitted."),
            group["truncated"] == true);
        for (_, _, line, col) in sites {
            let at = format!("@ `{path}`:{line}:{col} (zero-based column)");
            assert_eq!(section.matches(&at).count(), 1, "{section}");
        }
    }
}

fn query_all(cwd: &Path, db: &Path, ts: &str, removed: bool) -> Result<Vec<(Value, String)>> {
    let mut results = vec![];
    for (tool, extra, args, depth) in [
        ("callers", vec![], json!({"symbol":SYMBOL}), 1),
        ("callees", vec![], json!({"symbol":SYMBOL}), 1),
        ("impact", vec!["--depth","2"], json!({"symbol":SYMBOL,"depth":2}), 2),
        ("impact", vec!["--depth","1"], json!({"symbol":SYMBOL,"depth":1}), 1),
    ] {
        let answer = actual_query(cwd, db, tool, &extra, args)?;
        assert_eq!(answer.0["groups"].as_array().unwrap().len(), 2);
        assert_eq!(answer.0["truncated"], false);
        verify_groups(&answer.0, &answer.1, ts, tool, removed, depth);
        results.push(answer);
    }
    Ok(results)
}

#[test]
fn actual_homonym_traversal_markdown_preserves_groups_sites_and_bounds() -> Result<()> {
    let t = tempdir()?;
    let root = t.path().join("repo");
    fs::create_dir_all(root.join("src"))?;
    fs::create_dir_all(root.join("web"))?;
    fs::write(root.join("Cargo.toml"), "[package]\nname='tickets'\nversion='0.1.0'\nedition='2021'\n")?;
    fs::write(root.join("src/lib.rs"), RUST)?;
    fs::write(root.join("web/tickets.ts"), TS)?;
    fs::write(root.join("web/decoy.ts"), "export function resolve_ticket_decoy() {}\n")?;
    let db = t.path().join("graph.sqlite");

    index(t.path(), &db, "r", &root, "index", false)?;
    let bare = witness(&Store::open_read_only(&db)?, TS, false, false)?;
    let ordinary = query_all(t.path(), &db, TS, false)?;
    // Both genuine definitions are retained in matches. The shared budget of
    // one omits an entire group, and two allocates one site to each group.
    for tool in ["callers", "callees"] {
        for limit in [1u32, 2] {
            let count = limit.to_string();
            let (v, md) = actual_query(t.path(), &db, tool, &["--limit", &count],
                json!({"symbol":SYMBOL,"limit":limit}))?;
            assert_eq!(v["matches"].as_array().unwrap().len(), 2);
            assert_eq!(v["groups"].as_array().unwrap().len(), limit as usize);
            assert_eq!(v["groupsTruncated"], limit == 1);
            assert_eq!(v["nodeBudget"], limit);
            assert_eq!(v["truncated"], true);
            for g in v["groups"].as_array().unwrap() {
                assert_eq!(g["nodes"].as_array().unwrap().len(), 1);
                assert_eq!(g["truncated"], true);
            }
            verify_groups(&v, &md, TS, tool, false, 1);
            if limit == 1 {
                let omitted = v["matches"].as_array().unwrap().iter()
                    .find(|m| **m != v["groups"][0]["root"]).unwrap();
                assert!(!md.contains(omitted["filePath"].as_str().unwrap()));
            }
        }
    }
    for tool in ["callers", "callees", "impact"] {
        let (one, md) = actual_query(t.path(), &db, tool, &["--file","web/tickets.ts"],
            json!({"symbol":SYMBOL,"file":"web/tickets.ts"}))?;
        assert_eq!(one["root"]["filePath"], "web/tickets.ts");
        assert!(one.get("groups").is_none());
        assert!(!md.contains("distinct definitions") && !md.contains("src/lib.rs"));
        let (miss, absent) = actual_query(t.path(), &db, tool, &["--file","web/decoy.ts"],
            json!({"symbol":SYMBOL,"file":"web/decoy.ts"}))?;
        assert_eq!(miss["found"], false);
        assert_eq!(miss["matches"], json!([]));
        assert!(miss.get("root").is_none() && miss.get("groups").is_none());
        assert!(absent.contains("No definition matched the selected file; no wider lookup was performed."));
        assert!(!absent.contains("src/lib.rs") && !absent.contains("web/tickets.ts"));
    }

    // Retention changes the archive revision, not the graph or traversal text.
    index(t.path(), &db, "r", &root, "sync", true)?;
    let retained = witness(&Store::open_read_only(&db)?, TS, true, false)?;
    let mut without_source = retained.files.clone();
    for file in &mut without_source { file.source = None; }
    assert_eq!(bare.files, without_source);
    let retained_queries = query_all(t.path(), &db, TS, false)?;
    for ((a, am), (b, bm)) in ordinary.iter().zip(&retained_queries) {
        let revision_a = a["revision"].as_str().unwrap();
        let revision_b = b["revision"].as_str().unwrap();
        let strip = |v: &Value| {
            let mut clone = v.clone();
            clone.as_object_mut().unwrap().remove("revision");
            clone.as_object_mut().unwrap().remove("revisions");
            clone
        };
        assert_eq!(strip(a), strip(b));
        let escaped = |s: &str| s.replace('-', "\\-").replace(':', "\\:");
        assert_eq!(am.replace(&escaped(revision_a), "REVISION"), bm.replace(&escaped(revision_b), "REVISION"));
    }
    // On-disk changes are not silently read by these ordinary traversal queries.
    let edited = TS.replace("ts_entry_b() { resolve_ticket(); }", "ts_entry_b() { /* removed */ }");
    fs::write(root.join("web/tickets.ts"), &edited)?;
    assert_eq!(query_all(t.path(), &db, TS, false)?, retained_queries);
    index(t.path(), &db, "r", &root, "sync", true)?;
    let updated = witness(&Store::open_read_only(&db)?, &edited, true, true)?;
    let changed_queries = query_all(t.path(), &db, &edited, true)?;
    for ((old, _), (new, _)) in retained_queries.iter().zip(&changed_queries) {
        let rust_group = |v: &Value| v["groups"].as_array().unwrap().iter()
            .find(|g| g["root"]["filePath"] == "src/lib.rs").unwrap().clone();
        assert_eq!(rust_group(old), rust_group(new));
    }
    let fresh = t.path().join("fresh.sqlite");
    index(t.path(), &fresh, "r", &root, "index", true)?;
    assert_eq!(witness(&Store::open_read_only(&fresh)?, &edited, true, true)?, updated);
    assert_eq!(query_all(t.path(), &fresh, &edited, true)?, changed_queries);
    fs::write(root.join("web/tickets.ts"), TS)?;
    index(t.path(), &db, "r", &root, "sync", true)?;
    assert_eq!(witness(&Store::open_read_only(&db)?, TS, true, false)?, retained);
    assert_eq!(query_all(t.path(), &db, TS, false)?, retained_queries);
    let noop = index(t.path(), &db, "r", &root, "sync", true)?;
    assert_eq!(noop["published"], false);
    assert_eq!(noop["extracted"], 0);
    assert_eq!(query_all(t.path(), &db, TS, false)?, retained_queries);
    Ok(())
}
