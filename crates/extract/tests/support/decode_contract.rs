// Wire-mutation tests intentionally use genuine emitted rows; there is no
// mock grammar or generated expected-output fallback.
use super::*;
fn graph() -> EmitOut {
    cg_kernel::extract("f.erl", "-module(f).\nf() -> g().\n", "erlang").unwrap()
}
fn set_u32(b: &mut [u8], at: usize, n: u32) {
    b[at..at + 4].copy_from_slice(&n.to_le_bytes());
}
fn slot(raw: &mut EmitOut, bytes: &[u8]) -> [u8; 8] {
    let start = raw.arena.len() as u32;
    raw.arena.extend_from_slice(bytes);
    let n = raw.arena.len() as u32;
    set_u32(&mut raw.meta, 16, n);
    let mut slot = [0; 8];
    set_u32(&mut slot, 0, start);
    set_u32(&mut slot, 4, bytes.len() as u32);
    slot
}
fn decode_one(raw: EmitOut) -> Result<GraphFile> {
    decode(raw, "f.erl", "erlang", true)
}
fn invalid(edit: impl FnOnce(&mut EmitOut), message: &str) {
    let mut raw = graph();
    edit(&mut raw);
    let e = decode_one(raw).expect_err("malformed emitter buffer must fail closed");
    assert!(e.to_string().contains(message), "expected {message:?}: {e}")
}
#[test]
fn rejects_partial_records_and_invalid_wire_version() {
    invalid(
        |r| {
            r.meta.pop();
        },
        "incompatible ABI",
    );
    invalid(|r| r.meta[0] ^= 1, "incompatible ABI");
    invalid(|r| r.arena.push(0), "arena length mismatch");
    invalid(|r| r.arena[0] = 255, "invalid UTF-8 arena");
    invalid(
        |r| {
            r.nodes.pop();
        },
        "row count/length mismatch",
    );
    invalid(
        |r| {
            r.edges.pop();
        },
        "row count/length mismatch",
    );
    invalid(
        |r| {
            r.refs.pop();
        },
        "row count/length mismatch",
    );
    assert!(matches!(
        Row(&[1, 2]).u32(0),
        Err(ExtractError::Contract(_))
    ));
}
#[test]
fn rejects_invalid_kind_ranges_and_non_utf8_aligned_offsets() {
    invalid(|r| r.nodes[0] = 255, "invalid kind");
    invalid(|r| r.nodes[1] = 255, "invalid kind");
    invalid(|r| r.edges[8] = 255, "invalid kind");
    invalid(|r| r.edges[9] = 255, "invalid kind");
    invalid(|r| r.refs[4] = 255, "invalid kind");
    invalid(
        |r| set_u32(&mut r.nodes, 20, NONE),
        "missing required string",
    );
    invalid(
        |r| {
            set_u32(&mut r.nodes, 20, u32::MAX - 1);
            set_u32(&mut r.nodes, 24, 3)
        },
        "arena offset overflow",
    );
    invalid(
        |r| {
            let v = slot(r, "💡".as_bytes());
            r.nodes[20..28].copy_from_slice(&v);
            set_u32(&mut r.nodes, 24, 1)
        },
        "invalid string boundary",
    );
    invalid(|r| set_u32(&mut r.edges, 0, 10000), "invalid node index");
    invalid(|r| set_u32(&mut r.edges, 4, 10000), "invalid node index");
    invalid(|r| set_u32(&mut r.refs, 0, 10000), "invalid node index");
}
#[test]
fn json_is_typed_and_provenance_and_diagnostics_are_retained() {
    invalid(
        |r| {
            let v = slot(r, b"[]");
            r.nodes[84..92].copy_from_slice(&v)
        },
        "node extras not an object",
    );
    invalid(
        |r| {
            let v = slot(r, b"broken");
            r.nodes[84..92].copy_from_slice(&v)
        },
        "expected value",
    );
    invalid(
        |r| {
            let v = slot(r, b"broken");
            r.edges[20..28].copy_from_slice(&v)
        },
        "expected value",
    );
    invalid(
        |r| {
            let v = slot(r, b"{}");
            r.meta[20..28].copy_from_slice(&v)
        },
        "invalid type",
    );
    let mut r = graph();
    let attrs = slot(&mut r, br#"{"flags":["x"]}"#);
    r.nodes[84..92].copy_from_slice(&attrs);
    r.edges[20..28].copy_from_slice(&attrs);
    r.edges[9] = 2;
    let e = slot(&mut r, br#"[{"diagnostic":"useful"}]"#);
    r.meta[20..28].copy_from_slice(&e);
    let g = decode_one(r).unwrap();
    assert_eq!(g.nodes[0].metadata["flags"][0], "x");
    assert_eq!(g.edges[0].metadata["flags"][0], "x");
    assert_eq!(g.edges[0].provenance, "scip");
    assert_eq!(g.diagnostics, [r#"{"diagnostic":"useful"}"#]);
}
fn text_endpoint(raw: &mut EmitOut, indices: usize, text_at: usize, id: &str, reference: bool) {
    let s = slot(raw, id.as_bytes());
    let b = if reference {
        &mut raw.refs
    } else {
        &mut raw.edges
    };
    set_u32(b, indices, NONE);
    b[text_at..text_at + 8].copy_from_slice(&s);
}
#[test]
fn ambiguous_explicit_edge_endpoint_and_reference_get_omitted_but_reported() {
    let orig = decode_one(graph()).unwrap();
    let target = &orig.nodes[2].id;
    for (pos, offset, reference) in [(0, 28, false), (4, 36, false), (0, 32, true)] {
        let mut r = graph();
        let dup = r.nodes[2 * NODE_ROW_SIZE..3 * NODE_ROW_SIZE].to_owned();
        r.nodes.extend_from_slice(&dup);
        set_u32(&mut r.nodes, 3 * NODE_ROW_SIZE + 12, 1);
        set_u32(&mut r.meta, 4, 4);
        text_endpoint(&mut r, pos, offset, target, reference);
        let g = decode_one(r).unwrap();
        assert!(g.diagnostics.iter().any(|d| d.contains(target)));
        assert_eq!(g.nodes.len(), 4);
        assert_eq!(g.edges.len(), orig.edges.len() - usize::from(!reference));
        assert_eq!(
            g.references.len(),
            orig.references.len() - usize::from(reference)
        );
    }
}
#[test]
fn text_endpoint_and_lists_and_row_normalization() {
    let mut r = graph();
    text_endpoint(&mut r, 4, 36, "external:fixture", false);
    text_endpoint(&mut r, 0, 32, "external:caller", true);
    let s = slot(&mut r, b"alpha\0beta");
    r.refs[24..32].copy_from_slice(&s);
    r.nodes[60..68].copy_from_slice(&s);
    r.nodes[68..76].copy_from_slice(&s);
    let first = r.refs[..REF_ROW_SIZE].to_owned();
    r.refs.extend_from_slice(&first);
    set_u32(&mut r.meta, 12, 2);
    let first = r.edges[..EDGE_ROW_SIZE].to_owned();
    r.edges.extend_from_slice(&first);
    set_u32(&mut r.meta, 8, 3);
    let g = decode_one(r).unwrap();
    assert_eq!(g.nodes[0].metadata["decorators"][1], "beta");
    assert_eq!(g.nodes[0].metadata["typeParameters"][0], "alpha");
    assert_eq!(g.edges.len(), 2);
    assert_eq!(g.edges[0].target, "external:fixture");
    assert_eq!(g.references.len(), 1);
    assert_eq!(g.references[0].from_node_id, "external:caller");
    assert_eq!(g.references[0].candidates, ["alpha", "beta"]);
}

#[test]
fn explicit_origin_comes_only_from_the_wire_flag_and_current_file() {
    for (lang, path, source, expected) in [
        (
            "ruby",
            "lib/widget.rb",
            "class Widget\n  include Comparable\n  def touch; ping(); end\nend\n",
            "Comparable",
        ),
        (
            "php",
            "src/W.php",
            "<?php\nclass W {\n  use SoftDeletes;\n  function go(){ ping(); }\n}\n",
            "SoftDeletes",
        ),
    ] {
        let facts = super::super::extract_raw(path, source, lang).unwrap();
        let mixin = facts
            .references
            .iter()
            .find(|r| r.reference_kind == "implements" && r.reference_name == expected)
            .unwrap();
        assert_eq!(mixin.source_file_path.as_deref(), Some(path));
        assert_eq!(serde_json::to_value(mixin).unwrap()["filePath"], path);
        let call = facts
            .references
            .iter()
            .find(|r| r.reference_name == "ping")
            .unwrap();
        assert_eq!(call.source_file_path, None);
        assert!(serde_json::to_value(call)
            .unwrap()
            .get("filePath")
            .is_none());
    }
}

#[test]
fn other_reference_flags_do_not_assign_origin_and_old_json_remains_readable() {
    let mut raw = graph();
    raw.refs[5] = 2;
    let f = decode_one(raw).unwrap();
    assert!(f.references[0].source_file_path.is_none());
    let record = serde_json::to_value(&f.references[0]).unwrap();
    assert!(record.get("filePath").is_none());
    assert_eq!(
        serde_json::from_value::<Reference>(record).unwrap(),
        f.references[0]
    );
}
