use super::*;
use cg_core::{Edge, Node};

const MAP: &str = "<sqlMap namespace='Account'>\r\n<sql id='cols'>c</sql>\r\n<select id='get'>🚀 <include refid='cols'/></select></sqlMap>";
fn refs(snapshot: &Snapshot, path: &str) -> Vec<(String, String, Edge)> {
    let ids: BTreeMap<_, &Node> = snapshot
        .files
        .iter()
        .flat_map(|f| f.nodes.iter().map(|n| (n.id.as_str(), n)))
        .collect();
    snapshot
        .files
        .iter()
        .filter(|f| f.path == path)
        .flat_map(|f| f.edges.iter())
        .filter(|e| e.kind == "references")
        .map(|e| {
            (
                ids[&e.source.as_str()].name.clone(),
                ids[&e.target.as_str()].name.clone(),
                e.clone(),
            )
        })
        .collect()
}
fn local_has(s: &Snapshot, path: &str) -> bool {
    let es = refs(s, path);
    if es.is_empty() {
        return false;
    }
    assert_eq!(es.len(), 1);
    let (a, b, edge) = &es[0];
    assert_eq!((a.as_str(), b.as_str()), ("get", "cols"));
    assert_eq!(edge.metadata["basis"], "ibatis2:include");
    assert_eq!(edge.metadata["runtimeVerified"], false);
    true
}
#[test]
fn legacy_literal_ownership_mode_agreement_and_exact_coordinates_retract_warm() {
    let root = tempfile::tempdir().unwrap();
    let d = root.path();
    // This local source fact does not need an inferred Maven module.
    put(d, "maps/a.xml", MAP);
    let mut warm = Store::memory().unwrap();
    let base = run(&mut warm, d);
    assert!(local_has(&base, "maps/a.xml"));
    let e = &refs(&base, "maps/a.xml")[0].2;
    assert_eq!(
        (e.line, e.column),
        (
            Some(3),
            Some("<select id='get'>🚀 ".encode_utf16().count() as u32)
        )
    );
    assert!(base.files.iter().all(|f| f.source.is_none()));
    let repeated = cg_indexer::index(&mut warm, d, "fixture", &Default::default()).unwrap();
    assert!(!repeated.published);
    for (source, expected) in [
        (
            "<sqlMap namespace='Other'><sql id='cols'>other</sql></sqlMap>",
            false,
        ),
        ("<sqlMap><sql id='cols'>global</sql></sqlMap>", false),
        (
            "<sqlMap namespace='Other'><sql id='Account.cols'>other</sql></sqlMap>",
            false,
        ),
        (
            "<sqlMap namespace='Other'><sql id='${x}'>opaque</sql></sqlMap>",
            false,
        ),
        (
            "<sqlMap namespace='Other'><sql id='cols'>bad</sql><!-- unclosed",
            false,
        ),
        (
            "<sqlMap namespace='Other'><sql id='different'>other</sql></sqlMap>",
            true,
        ),
        (
            "<mapper namespace='Account'><sql id='cols'>modern</sql></mapper>",
            true,
        ),
        (
            "<sqlMapConfig><sqlMap resource='x.xml'/></sqlMapConfig>",
            true,
        ),
        (
            "<mapper namespace='Other'><sql id='x'><![CDATA[<sqlMap>]]></sql></mapper>",
            true,
        ),
    ] {
        put(d, "maps/b.xml", source);
        let got = run(&mut warm, d);
        let fresh = run(&mut Store::memory().unwrap(), d);
        assert_eq!(got, fresh, "{source}");
        assert_eq!(local_has(&got, "maps/a.xml"), expected, "{source}");
    }
    fs::remove_file(d.join("maps/b.xml")).unwrap();
    assert_eq!(run(&mut warm, d), base);
}
#[test]
fn legacy_no_generic_bare_name_escape_and_no_nested_or_wrong_target() {
    let root = tempfile::tempdir().unwrap();
    let d = root.path();
    let mut store = Store::memory().unwrap();
    for (body, present) in [
        (
            "<sqlMap><sql id='cols'>c</sql><select id='get'><include refid='cols'/></select></sqlMap>",
            true,
        ),
        (
            "<sqlMap><select id='get'><include refid='cols'/></select><sql id='cols'>c</sql></sqlMap>",
            false,
        ),
        (
            "<sqlMap><sql id='cols'>c</sql><select id='get'><include refid='cols'/> <bad <></select></sqlMap>",
            false,
        ),
        (
            "<sqlMap><select id='cols'>c</select><select id='get'><include refid='cols'/></select></sqlMap>",
            false,
        ),
        (
            "<sqlMap><sql id='cols'/><select id='get'><include refid='cols'/></select></sqlMap>",
            false,
        ),
        (
            "<sqlMap><sql id='cols'>c</sql><sql id='cols'>duplicate</sql><select id='get'><include refid='cols'/></select></sqlMap>",
            false,
        ),
        (
            "<sqlMap><sql id='cols'>c</sql><select id='get'><dynamic><include refid='cols'/></dynamic></select></sqlMap>",
            false,
        ),
        (
            "<sqlMap><sql id='cols'>c</sql><sql id='get'><include refid='cols'/></sql></sqlMap>",
            false,
        ),
        (
            "<sqlMap><sql id='cols'>c</sql><select id='get'><include refid='cols' extra='bad'/></select></sqlMap>",
            false,
        ),
        (
            "<sqlMap><sql id='cols'>c</sql><select id='get'><!-- <include refid='cols'/> --><![CDATA[<include refid='cols'/>]]></select></sqlMap>",
            false,
        ),
        (
            "<sqlMap namespace='A'><sql id='cols'>c</sql><select id='get'><include refid='&#99;ols'/></select></sqlMap>",
            false,
        ),
    ] {
        put(d, "a.xml", body);
        let snapshot = run(&mut store, d);
        assert_eq!(local_has(&snapshot, "a.xml"), present, "{body}");
        let raw = cg_extract::extract_raw("a.xml", body, "xml").unwrap();
        assert!(
            raw.references
                .iter()
                .all(|r| r.reference_kind == "references")
        );
        let canonical = cg_extract::extract("a.xml", body, "xml").unwrap();
        assert_eq!(raw.references, canonical.references);
    }
    // A dotted legacy ID is a registration identity, not a trailing-name guess.
    put(
        d,
        "a.xml",
        "<sqlMap namespace='A'><sql id='A.cols'>c</sql><select id='get'><include refid='cols'/></select></sqlMap>",
    );
    let es = refs(&run(&mut store, d), "a.xml");
    assert_eq!(es.len(), 1);
    assert_eq!((&es[0].0[..], &es[0].1[..]), ("get", "A.cols"));
}
#[test]
fn modern_xml_authority_retracts_but_preserves_raw_syntax_and_vendor_decoys() {
    let root = tempfile::tempdir().unwrap();
    let d = root.path();
    put(d, "pom.xml", "<project/>");
    let prefix = "<mapper namespace='demo.Ops'><sql id='cols'>c</sql><select id='get'><include refid='cols'/>";
    let source = format!("{prefix} x &lt; 4</select></mapper>");
    put(d, "a.xml", &source);
    let mut warm = Store::memory().unwrap();
    assert_eq!(refs(&run(&mut warm, d), "a.xml").len(), 1);
    for (tail, old_has_reference) in [
        (" <bad <></select>", true),
        (" x &unknown;</select>", true),
        (" <!-- bad -- comment --></select>", true),
        (" x</select id='get'>", true),
        // The raw extractor has never finished the statement when CDATA
        // swallows its closing tag. Preserve that observed .72 behavior too.
        (" <![CDATA[not closed</select>", false),
        (" x</select><?late?>", true),
        (" x</select><select id='other' id='duplicate'/>", true),
    ] {
        let src = format!("{prefix}{tail}</mapper>");
        put(d, "a.xml", &src);
        let got = run(&mut warm, d);
        assert!(refs(&got, "a.xml").is_empty(), "{tail}");
        let raw = cg_extract::extract_raw("a.xml", &src, "xml").unwrap();
        assert_eq!(
            raw.references.len(),
            usize::from(old_has_reference),
            "{tail}"
        );
        assert_eq!(
            raw.nodes
                .iter()
                .any(|n| n.kind == "method" && n.name == "get"),
            old_has_reference,
            "{tail}"
        );
        if let [r] = raw.references.as_slice() {
            assert_eq!(
                (
                    r.reference_name.as_str(),
                    r.reference_kind.as_str(),
                    r.line,
                    r.column
                ),
                ("demo.Ops::cols", "references", 1, 68),
                "{tail}"
            );
        }
        let canonical = cg_extract::extract("a.xml", &src, "xml").unwrap();
        assert_eq!(raw.references, canonical.references, "{tail}");
    }
    put(d, "a.xml", &source);
    assert_eq!(refs(&run(&mut warm, d), "a.xml").len(), 1);
    // A real XML-valid processing instruction is outside our strict source
    // profile; its peer declaration must not disappear from the census.
    put(
        d,
        "peer.xml",
        "<mapper namespace='demo.Ops'><?legal data?><sql id='cols'>peer</sql></mapper>",
    );
    assert!(refs(&run(&mut warm, d), "a.xml").is_empty());
    fs::remove_file(d.join("peer.xml")).unwrap();
    put(
        d,
        "settings.xml",
        "<configuration><mappers><mapper resource='a.xml'/></mappers></configuration>",
    );
    assert_eq!(refs(&run(&mut warm, d), "a.xml").len(), 1);
    put(
        d,
        "peer.xml",
        "<mapper namespace='demo.Ops' <sql id='cols'>bad</sql></mapper>",
    );
    assert!(refs(&run(&mut warm, d), "a.xml").is_empty());
    fs::remove_file(d.join("peer.xml")).unwrap();
    assert_eq!(refs(&run(&mut warm, d), "a.xml").len(), 1);
}
#[test]
fn legacy_compiler_covered_source_and_competing_registrations_abstain() {
    use prost::Message;
    #[derive(Clone, PartialEq, Message)]
    struct Doc {
        #[prost(string, tag = "1")]
        path: String,
        #[prost(string, tag = "5")]
        text: String,
        #[prost(int32, tag = "6")]
        encoding: i32,
    }
    #[derive(Clone, PartialEq, Message)]
    struct Scip {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("repo");
    fs::create_dir(&root).unwrap();
    put(&root, "a.xml", MAP);
    let mut store = Store::memory().unwrap();
    assert!(local_has(&run(&mut store, &root), "a.xml"));
    let scip = tmp.path().join("x.scip");
    for (path, text) in [
        ("a.xml", MAP),
        (
            "b.xml",
            "<sqlMap namespace='Other'><sql id='cols'>other</sql></sqlMap>",
        ),
    ] {
        put(&root, path, text);
        fs::write(
            &scip,
            Scip {
                docs: vec![Doc {
                    path: path.into(),
                    text: text.into(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        let before = store.snapshot("fixture").unwrap().unwrap();
        let attempted = cg_indexer::index(
            &mut store,
            &root,
            "fixture",
            &cg_indexer::IndexOptions {
                scip: vec![scip.clone()],
                ..Default::default()
            },
        );
        if path == "b.xml" {
            // The archive guard must refuse silently dropping coverage of
            // a.xml when the producer set is replaced by b.xml.
            let error = attempted.unwrap_err().to_string();
            assert!(
                error.contains("previously SCIP-covered source files have no matching document"),
                "{error}"
            );
            assert_eq!(store.snapshot("fixture").unwrap().unwrap(), before);
            // Explicitly acknowledge the intended authority transition.
            cg_indexer::index(
                &mut store,
                &root,
                "fixture",
                &cg_indexer::IndexOptions {
                    scip: vec![scip.clone()],
                    no_scip_guard: true,
                    ..Default::default()
                },
            )
            .unwrap();
        } else {
            attempted.unwrap();
        }
        let snapshot = store.snapshot("fixture").unwrap().unwrap();
        assert!(refs(&snapshot, "a.xml").is_empty());
        if path == "b.xml" {
            // Absence must not be vacuous: a.xml has re-entered the native
            // graph, but the covered competitor still vetoes its include.
            let native = snapshot.files.iter().find(|f| f.path == "a.xml").unwrap();
            assert!(
                native
                    .nodes
                    .iter()
                    .any(|n| n.kind == "method" && n.name == "get")
            );
            assert!(
                native
                    .nodes
                    .iter()
                    .any(|n| n.kind == "method" && n.name == "cols")
            );
        }
    }
    fs::remove_file(root.join("b.xml")).unwrap();
    cg_indexer::index(
        &mut store,
        &root,
        "fixture",
        &cg_indexer::IndexOptions {
            no_scip_guard: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(local_has(
        &store.snapshot("fixture").unwrap().unwrap(),
        "a.xml"
    ));
}
