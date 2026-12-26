//! Authored wire counterfactuals, NOT producer or runtime evidence. Actual
//! official javac relationships are separately exercised by the public driver.
use super::*;
use crate::wire::{Document, Index, Occurrence, Relation, Symbol};
use cg_core::{Snapshot, Store};
use prost::Message;
use std::path::Path;

const STORE: &str = "public interface Store {\n    void list();\n    void list(int page);\n}\n";
const DRIVER: &str = "public class DbStore implements Store {\n    public void list() { }\n    public void list(int page) { }\n}\n";
fn symbol(owner: &str, suffix: &str) -> String {
    format!("scip-java maven . . {owner}#{suffix}")
}
fn pin(d: &mut Document, row: usize, token: &str, symbol: String, relations: Vec<String>) {
    let (col, _) = d
        .text
        .lines()
        .nth(row)
        .unwrap()
        .match_indices(token)
        .next()
        .unwrap();
    d.occurrences.push(Occurrence {
        range: vec![row as i32, col as i32, (col + token.len()) as i32],
        roles: 1,
        symbol: symbol.clone(),
        ..Default::default()
    });
    d.symbols.push(Symbol {
        symbol,
        relations: relations
            .into_iter()
            .map(|symbol| Relation {
                symbol,
                implementation: true,
            })
            .collect(),
    });
}
fn docs(n: usize) -> Docs {
    let names: Vec<_> = (0..n)
        .map(|i| {
            if i == 0 {
                "DbStore".to_owned()
            } else {
                format!("Impl{i}")
            }
        })
        .collect();
    let mut contract = Document {
        path: "Store.java".into(),
        text: STORE.into(),
        encoding: 2,
        ..Default::default()
    };
    pin(&mut contract, 0, "Store", symbol("Store", ""), vec![]);
    for (row, suffix) in [(1, "list()."), (2, "list(+1).")] {
        pin(
            &mut contract,
            row,
            "list",
            symbol("Store", suffix),
            names.iter().map(|o| symbol(o, suffix)).collect(),
        );
    }
    let mut result = Docs::from([(contract.path.clone(), contract)]);
    for name in names {
        let mut d = Document {
            path: format!("{name}.java"),
            text: DRIVER.replace("DbStore", &name),
            encoding: 2,
            ..Default::default()
        };
        pin(
            &mut d,
            0,
            &name,
            symbol(&name, ""),
            vec![symbol("Store", "")],
        );
        for (row, suffix) in [(1, "list()."), (2, "list(+1).")] {
            pin(
                &mut d,
                row,
                "list",
                symbol(&name, suffix),
                vec![symbol("Store", suffix)],
            );
        }
        result.insert(d.path.clone(), d);
    }
    result
}
fn evaluate(d: &Docs, absent: Option<&str>, extra: Option<(&str, &str)>) -> Vec<Edge> {
    let mut files = vec![];
    let mut catalog = Catalog::default();
    let mut admitted = d.clone();
    if let Some(p) = absent {
        admitted.remove(p);
    }
    for (path, doc) in d {
        let mut f = cg_extract::extract(path, &doc.text, "java").unwrap();
        catalog.scan(&f, &doc.text);
        f.source = Some(doc.text.clone());
        files.push(f);
    }
    if let Some((path, src)) = extra {
        let mut f = cg_extract::extract(path, src, "java").unwrap();
        catalog.scan(&f, src);
        f.source = Some(src.into());
        files.push(f);
    }
    let unmarked = files
        .iter()
        .filter(|f| !f.path.starts_with("src/main/java/"))
        .map(|f| f.path.clone())
        .collect();
    let scopes = files
        .iter()
        .filter(|f| f.path.starts_with("src/main/java/"))
        .map(|f| (f.path.clone(), "project-main".into()))
        .collect();
    super::super::apply(&mut files, &admitted, None, 0).unwrap();
    catalog
        .links(&files, &admitted, &scopes, &unmarked)
        .into_values()
        .flatten()
        .collect()
}
#[test]
fn exact_overloads_require_forward_type_and_method_relationships() {
    let raw = docs(1);
    let edges = evaluate(&raw, None, None);
    assert_eq!(edges.len(), 2, "{edges:?}");
    assert!(edges.iter().all(|e| e.metadata["derivedFrom"] == "scip"
        && e.dispatch_semantics() == Some("possible-virtual")
        && e.metadata["runtimeVerified"] == false));
    assert_eq!(
        edges.iter().map(|e| (e.line, e.column)).collect::<Set<_>>(),
        Set::from([(Some(2), Some(9)), (Some(3), Some(9))])
    );
    let mut crossed = raw.clone();
    crossed.get_mut("DbStore.java").unwrap().symbols[1].relations[0].symbol =
        symbol("Store", "list(+1).");
    assert!(
        evaluate(&crossed, None, None).is_empty(),
        "forged cross-overload relation"
    );
    let mut conflicting = raw.clone();
    conflicting.get_mut("DbStore.java").unwrap().symbols[1]
        .relations
        .push(Relation {
            symbol: symbol("Store", "list(+1)."),
            implementation: true,
        });
    assert!(
        evaluate(&conflicting, None, None).is_empty(),
        "correct plus incompatible anchored overload relation must withhold family"
    );
    let mut missing_type = raw.clone();
    missing_type.get_mut("DbStore.java").unwrap().symbols[0]
        .relations
        .clear();
    assert!(
        evaluate(&missing_type, None, None).is_empty(),
        "method relation without type relation"
    );
    let mut reversed = raw.clone();
    reversed.get_mut("DbStore.java").unwrap().symbols[1]
        .relations
        .clear();
    assert!(
        evaluate(&reversed, None, None).is_empty(),
        "reverse-only method relation"
    );
    let mut invalid_fqn = raw.clone();
    let d = invalid_fqn.get_mut("DbStore.java").unwrap();
    for o in &mut d.occurrences {
        o.symbol = o.symbol.replace("DbStore#", "other/DbStore#");
    }
    for o in &mut d.symbols {
        o.symbol = o.symbol.replace("DbStore#", "other/DbStore#");
    }
    assert!(
        evaluate(&invalid_fqn, None, None).is_empty(),
        "coordinate alone not FQN"
    );
    for p in raw.keys() {
        assert!(
            evaluate(&raw, Some(p), None).is_empty(),
            "uncovered endpoint {p}"
        );
    }
}
#[test]
fn complete_candidate_census_no_prefix_or_uncovered_competitor() {
    assert_eq!(evaluate(&docs(32), None, None).len(), 64);
    assert!(
        evaluate(&docs(33), None, None).is_empty(),
        "33 candidates must withhold entire family"
    );
    assert!(
        evaluate(&docs(2), Some("Impl1.java"), None).is_empty(),
        "uncovered candidate cannot be erased"
    );
    let source="public class Other implements Store {\n public void list() {}\n public void list(int p) {}\n}\n";
    assert!(evaluate(&docs(1), None, Some(("Other.java", source))).is_empty());
    let source="class Outer { class Other implements Store { public void list() {} public void list(int p) {} } }";
    assert!(evaluate(&docs(1), None, Some(("Outer.java", source))).is_empty());
    let source="class Outer { Store other = new Store() { public void list() {} public void list(int p) {} }; }";
    assert!(evaluate(&docs(1), None, Some(("Outer.java", source))).is_empty());
}
#[test]
fn ordered_nominal_signature_and_unsupported_method_family_are_not_guesses() {
    let mut raw = docs(1);
    // Exact same source name and compiler identities, forged type relationship
    // does not establish incompatible declared parameter order/type.
    raw.get_mut("DbStore.java").unwrap().text = DRIVER.replace("int page", "long page");
    assert!(
        evaluate(&raw, None, None).is_empty(),
        "different ordered parameter type"
    );
    raw.get_mut("DbStore.java").unwrap().text =
        DRIVER.replace("public void list(int page)", "private void list(int page)");
    assert!(
        evaluate(&raw, None, None).is_empty(),
        "unsupported same-name method in family"
    );
    raw.get_mut("DbStore.java").unwrap().text = DRIVER.replace(
        "public void list(int page)",
        "public void list(int... page)",
    );
    assert!(
        evaluate(&raw, None, None).is_empty(),
        "unsupported varargs family"
    );
}
#[test]
fn marked_package_nominal_order_and_disjoint_namesakes() {
    let mut contract=Document{path:"src/main/java/api/Port.java".into(),text:"package api;\npublic interface Port {\n Data read(int count, Data input);\n int read(Data input, int count);\n}\n".into(),encoding:2,..Default::default()};
    let mut implementation=Document{path:"src/main/java/impl/Driver.java".into(),text:"package impl;\nimport api.Port;\nimport api.Data;\npublic final class Driver implements Port {\n public Data read(int count, Data input) {return input;}\n public int read(Data input, int count) {return count;}\n}\n".into(),encoding:2,..Default::default()};
    let mut nominal = Document {
        path: "src/main/java/api/Data.java".into(),
        text: "package api;\npublic class Data {}\n".into(),
        encoding: 2,
        ..Default::default()
    };
    pin(&mut contract, 1, "Port", symbol("api/Port", ""), vec![]);
    pin(
        &mut implementation,
        3,
        "Driver",
        symbol("impl/Driver", ""),
        vec![symbol("api/Port", "")],
    );
    pin(&mut nominal, 1, "Data", symbol("api/Data", ""), vec![]);
    for (row, suffix) in [(2, "read()."), (3, "read(+1).")] {
        pin(
            &mut contract,
            row,
            "read",
            symbol("api/Port", suffix),
            vec![symbol("impl/Driver", suffix)],
        );
        pin(
            &mut implementation,
            row + 2,
            "read",
            symbol("impl/Driver", suffix),
            vec![symbol("api/Port", suffix)],
        );
    }
    let d = Docs::from([
        (contract.path.clone(), contract),
        (implementation.path.clone(), implementation),
        (nominal.path.clone(), nominal),
    ]);
    assert_eq!(
        evaluate(
            &d,
            None,
            Some((
                "src/main/java/decoy/Data.java",
                "package decoy; public class Data {}"
            ))
        )
        .len(),
        2
    );
    assert!(
        evaluate(
            &d,
            None,
            Some((
                "src/main/java/impl/Data.java",
                "package impl; public class Data {}"
            ))
        )
        .is_empty(),
        "explicit import vs local same-name conservatively ambiguous"
    );
    let mut wrong = d.clone();
    wrong
        .get_mut("src/main/java/impl/Driver.java")
        .unwrap()
        .text = wrong["src/main/java/impl/Driver.java"]
        .text
        .replace("int count, Data input", "long count, Data input");
    assert!(evaluate(&wrong, None, None).is_empty());
}
#[test]
fn complete_overload_family_limit_no_prefix_and_same_line_collision() {
    let make = |count: usize| {
        let mut a = Document {
            path: "Store.java".into(),
            text: "public interface Store {\n".into(),
            encoding: 2,
            ..Default::default()
        };
        let mut b = Document {
            path: "DbStore.java".into(),
            text: "public class DbStore implements Store {\n".into(),
            encoding: 2,
            ..Default::default()
        };
        pin(&mut a, 0, "Store", symbol("Store", ""), vec![]);
        pin(
            &mut b,
            0,
            "DbStore",
            symbol("DbStore", ""),
            vec![symbol("Store", "")],
        );
        for i in 0..count {
            let params = (0..6)
                .map(|p| format!("{} arg{p}", if (i >> p) & 1 == 1 { "int" } else { "long" }))
                .collect::<Vec<_>>()
                .join(", ");
            a.text += &format!(" void list({params});\n");
            b.text += &format!(" public void list({params}) {{}}\n");
            let tail = format!("list(+{i}).");
            pin(
                &mut a,
                i + 1,
                "list",
                symbol("Store", &tail),
                vec![symbol("DbStore", &tail)],
            );
            pin(
                &mut b,
                i + 1,
                "list",
                symbol("DbStore", &tail),
                vec![symbol("Store", &tail)],
            );
        }
        a.text += "}\n";
        b.text += "}\n";
        Docs::from([(a.path.clone(), a), (b.path.clone(), b)])
    };
    assert_eq!(evaluate(&make(32), None, None).len(), 32);
    assert!(
        evaluate(&make(33), None, None).is_empty(),
        "33 declarations must not leave the first 32"
    );
    let mut d = docs(1);
    let b = d.get_mut("DbStore.java").unwrap();
    b.text = b.text.replace(
        "{ }\n    public void list(int page)",
        "{ } public void list(int page)",
    );
    let col = b
        .text
        .lines()
        .nth(1)
        .unwrap()
        .match_indices("list")
        .nth(1)
        .unwrap()
        .0;
    b.occurrences[2].range = vec![1, col as i32, (col + 4) as i32];
    // Raw same-line method identity collision cannot justify a partial family.
    let raw = cg_extract::extract("DbStore.java", &b.text, "java").unwrap();
    let methods = raw
        .nodes
        .iter()
        .filter(|n| n.name == "list" && n.kind == "method")
        .collect::<Vec<_>>();
    let ids = methods.iter().map(|n| n.id.as_str()).collect::<Set<_>>();
    let expected = if methods.len() == 2 && ids.len() == 2 {
        2
    } else {
        0
    };
    assert_eq!(evaluate(&d, None, None).len(), expected);
}
fn write(root: &Path, artifact: &Path, d: &Docs) {
    for (p, doc) in d {
        std::fs::write(root.join(p), &doc.text).unwrap();
    }
    std::fs::write(
        artifact,
        Index {
            docs: d.values().cloned().collect(),
        }
        .encode_to_vec(),
    )
    .unwrap();
}
fn compiler_candidates(s: &Snapshot) -> Vec<Edge> {
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["basis"] == "java:scip-implementation-candidate")
        .cloned()
        .collect()
}
#[test]
fn publication_moved_artifact_retraction_and_fresh_equivalence() {
    let root = tempfile::tempdir().unwrap();
    let art = tempfile::tempdir().unwrap();
    let p = art.path().join("fixture.scip");
    let mut d = docs(1);
    write(root.path(), &p, &d);
    let mut store = Store::memory().unwrap();
    let options = crate::IndexOptions {
        scip: vec![p.clone()],
        ..Default::default()
    };
    let run = |s: &mut Store, opts: &crate::IndexOptions| {
        crate::index(s, root.path(), "fixture", opts).unwrap()
    };
    assert!(run(&mut store, &options).published);
    let old = store.snapshot("fixture").unwrap().unwrap();
    let es = compiler_candidates(&old);
    assert_eq!(es.len(), 2);
    let local = store.read_view().unwrap().local_graph("fixture").unwrap();
    for e in &es {
        assert!(local.edges().iter().any(|g| g.source == e.source
            && g.target == e.target
            && g.kind == "calls"
            && g.semantics.as_deref() == Some("possible-virtual")));
    }
    assert!(!run(&mut store, &options).published);
    let moved = d.get_mut("DbStore.java").unwrap();
    moved.text = format!("// moved\n{}", moved.text);
    for o in &mut moved.occurrences {
        o.range[0] += 1;
    }
    std::fs::write(root.path().join("DbStore.java"), &moved.text).unwrap();
    assert!(crate::index(&mut store, root.path(), "fixture", &options).is_err());
    assert_eq!(store.snapshot("fixture").unwrap().unwrap(), old);
    write(root.path(), &p, &d);
    assert!(run(&mut store, &options).published);
    let warm = store.snapshot("fixture").unwrap().unwrap();
    assert_eq!(compiler_candidates(&warm).len(), 2);
    let mut fresh = Store::memory().unwrap();
    run(&mut fresh, &options);
    assert_eq!(fresh.snapshot("fixture").unwrap().unwrap(), warm);
    let drop = crate::IndexOptions {
        no_scip_guard: true,
        ..Default::default()
    };
    assert!(run(&mut store, &drop).published);
    let dropped = store.snapshot("fixture").unwrap().unwrap();
    assert!(compiler_candidates(&dropped).is_empty());
    assert!(dropped
        .files
        .iter()
        .all(|f| f.nodes.iter().all(|n| n.scip_symbol.is_none())));
    let mut fresh = Store::memory().unwrap();
    run(&mut fresh, &drop);
    assert_eq!(fresh.snapshot("fixture").unwrap().unwrap(), dropped);
}

#[test]
fn ambiguous_compiler_method_evidence_retracts_only_its_complete_family() {
    let root = tempfile::tempdir().unwrap();
    let art = tempfile::tempdir().unwrap();
    let artifact = art.path().join("fixture.scip");
    let mut baseline = docs(2);
    for (owner, line, relations) in [
        (
            "Store",
            "    void size();\n",
            vec![symbol("DbStore", "size()."), symbol("Impl1", "size().")],
        ),
        (
            "DbStore",
            "    public void size() {}\n",
            vec![symbol("Store", "size().")],
        ),
        (
            "Impl1",
            "    public void size() {}\n",
            vec![symbol("Store", "size().")],
        ),
    ] {
        let d = baseline.get_mut(&format!("{owner}.java")).unwrap();
        assert!(d.text.ends_with("}\n"));
        d.text.truncate(d.text.len() - 2);
        d.text.push_str(line);
        d.text.push_str("}\n");
        pin(d, 3, "size", symbol(owner, "size()."), relations);
    }
    let options = crate::IndexOptions {
        scip: vec![artifact.clone()],
        ..Default::default()
    };
    let run = |s: &mut Store| crate::index(s, root.path(), "fixture", &options).unwrap();
    let rows = |s: &Snapshot| {
        let nodes: Map<_, _> = s
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .filter_map(|n| Some((n.id.as_str(), n.scip_symbol.as_deref()?)))
            .collect();
        let mut out = Set::new();
        for e in compiler_candidates(s) {
            assert_eq!(e.kind, "calls");
            assert_eq!(e.provenance, "heuristic");
            assert_eq!(e.dispatch_semantics(), Some("possible-virtual"));
            assert_eq!(e.metadata["derivedFrom"], "scip");
            assert_eq!(e.metadata["runtimeVerified"], false);
            assert!(out.insert((
                nodes[e.source.as_str()].to_owned(),
                nodes[e.target.as_str()].to_owned(),
                e.line,
                e.column
            )));
        }
        out
    };
    let expected: Set<_> = ["DbStore", "Impl1"]
        .into_iter()
        .flat_map(|owner| {
            [("list().", 2), ("list(+1).", 3), ("size().", 4)]
                .into_iter()
                .map(move |(suffix, line)| {
                    (
                        symbol("Store", suffix),
                        symbol(owner, suffix),
                        Some(line),
                        Some(9),
                    )
                })
        })
        .collect();
    let unaffected: Set<_> = expected
        .iter()
        .filter(|r| r.0.ends_with("size()."))
        .cloned()
        .collect();
    assert_eq!(expected.len(), 6);
    assert_eq!(unaffected.len(), 2);
    write(root.path(), &artifact, &baseline);
    let mut store = Store::memory().unwrap();
    assert!(run(&mut store).published);
    let original = store.snapshot("fixture").unwrap().unwrap();
    assert_eq!(rows(&original), expected);
    assert!(!run(&mut store).published);
    for fault in [
        "duplicate-definition",
        "duplicate-info",
        "duplicate-relation",
        "missing-definition-role",
    ] {
        let mut altered = baseline.clone();
        let d = altered.get_mut("Impl1.java").unwrap();
        let method = symbol("Impl1", "list().");
        let o = d
            .occurrences
            .iter()
            .position(|o| o.symbol == method)
            .unwrap();
        let i = d.symbols.iter().position(|i| i.symbol == method).unwrap();
        match fault {
            "duplicate-definition" => d.occurrences.push(d.occurrences[o].clone()),
            "duplicate-info" => {
                let mut duplicate = d.symbols[i].clone();
                duplicate.relations.clear();
                d.symbols.push(duplicate);
            }
            "duplicate-relation" => {
                let duplicate = d.symbols[i].relations[0].clone();
                d.symbols[i].relations.push(duplicate);
            }
            "missing-definition-role" => d.occurrences[o].roles = 0,
            _ => unreachable!(),
        }
        write(root.path(), &artifact, &altered);
        assert!(run(&mut store).published, "{fault}");
        let warm = store.snapshot("fixture").unwrap().unwrap();
        assert_eq!(
            rows(&warm),
            unaffected,
            "{fault}: no partial list family or wrong target"
        );
        let mut fresh = Store::memory().unwrap();
        assert!(run(&mut fresh).published, "{fault}");
        assert_eq!(fresh.snapshot("fixture").unwrap().unwrap(), warm, "{fault}");
        assert!(!run(&mut store).published, "{fault}");
        write(root.path(), &artifact, &baseline);
        assert!(run(&mut store).published, "{fault} restore");
        assert_eq!(
            store.snapshot("fixture").unwrap().unwrap(),
            original,
            "{fault} restore"
        );
        assert!(!run(&mut store).published, "{fault} restored no-op");
    }
}
