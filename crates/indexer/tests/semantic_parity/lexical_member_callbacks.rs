//! Authored lexical callback and class values: source-only, no runtime dispatch claim.
use super::{put, Snapshot, Store};
use cg_core::{GraphFile, Reference};
use cg_indexer::index;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::path::Path;
use tempfile::tempdir;

struct Site<'a> {
    caller: &'a str,
    caller_kind: &'a str,
    spelling: &'a str,
    line: u32,
    token: &'a str,
    target: Option<(&'a str, &'a str, &'a str, &'a str)>,
}

fn read(st: &mut Store, root: &Path) -> Snapshot {
    index(st, root, "r", &Default::default()).unwrap();
    st.snapshot("r").unwrap().unwrap()
}

fn stable(st: &mut Store, root: &Path) -> Snapshot {
    let current = read(st, root);
    assert_eq!(read(&mut Store::memory().unwrap(), root), current);
    assert!(!index(st, root, "r", &Default::default()).unwrap().published);
    current
}

fn raw_file(st: &Store, path: &str) -> GraphFile {
    st.raw_cache("r")
        .unwrap()
        .into_iter()
        .find(|(_, f)| f.path == path)
        .unwrap()
        .1
}

fn callback_refs(f: &GraphFile) -> Vec<&Reference> {
    f.references
        .iter()
        .filter(|r| r.reference_kind == "function_ref")
        .collect()
}

fn assert_sites(st: &Store, snapshot: &Snapshot, path: &str, body: &str, sites: &[Site<'_>]) {
    let raw = raw_file(st, path);
    let file = snapshot.files.iter().find(|f| f.path == path).unwrap();
    let refs = callback_refs(&raw);
    assert_eq!(refs.len(), sites.len(), "{path}: {refs:?}");
    let values = file
        .edges
        .iter()
        .filter(|e| e.metadata["fnRef"] == true)
        .collect::<Vec<_>>();
    assert_eq!(
        values.len(),
        sites.iter().filter(|s| s.target.is_some()).count()
    );
    for site in sites {
        let caller = file
            .nodes
            .iter()
            .find(|n| {
                n.kind == site.caller_kind
                    && if site.caller_kind == "file" {
                        n.id == format!("file:{path}")
                    } else {
                        n.name == site.caller
                    }
            })
            .unwrap();
        let possible_targets = snapshot
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .filter(|n| n.name == site.token)
            .map(|n| n.id.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        assert!(
            !file.edges.iter().any(|e| e.source == caller.id
                && e.kind == "calls"
                && possible_targets.contains(e.target.as_str())),
            "callback value must not invent a call to a same-name target"
        );
        let source_line = body.lines().nth(site.line as usize - 1).unwrap();
        let col = source_line[..source_line.rfind(site.token).unwrap()]
            .encode_utf16()
            .count() as u32;
        let refs_here = refs
            .iter()
            .copied()
            .filter(|r| r.from_node_id == caller.id && r.reference_name == site.spelling)
            .collect::<Vec<_>>();
        let [r] = refs_here.as_slice() else {
            panic!("missing unique raw site: {} {}", site.caller, site.spelling)
        };
        assert_eq!((r.line, r.column), (site.line, col));
        assert!(r.candidates.is_empty() && r.scip_symbol.is_none());
        let key = format!("{:x}", Sha256::digest(serde_json::to_vec(*r).unwrap()));
        let resolved = values
            .iter()
            .copied()
            .filter(|edge| edge.metadata["refKey"] == key)
            .collect::<Vec<_>>();
        if let Some((target_path, name, target_kind, basis)) = site.target {
            let provider = snapshot
                .files
                .iter()
                .find(|f| f.path == target_path)
                .unwrap();
            let targets = provider
                .nodes
                .iter()
                .filter(|n| n.kind == target_kind && n.name == name)
                .collect::<Vec<_>>();
            let [target] = targets.as_slice() else {
                panic!("target must be unique: {target_path}:{name}")
            };
            let [edge] = resolved.as_slice() else {
                panic!("expected value edge at {path}:{}:{col}", site.line)
            };
            assert_eq!(edge.source, caller.id);
            assert_eq!(edge.target, target.id);
            assert_eq!(
                (
                    edge.kind.as_str(),
                    edge.line,
                    edge.column,
                    edge.provenance.as_str()
                ),
                ("references", Some(site.line), Some(col), "heuristic")
            );
            assert_eq!(
                edge.metadata,
                json!({"basis":basis,"fnRef":true,"refKey":key})
            );
            assert!(
                !file.references.contains(*r),
                "published resolved reference must drain"
            );
            assert!(
                !file
                    .edges
                    .iter()
                    .any(|e| e.source == caller.id && e.target == target.id && e.kind == "calls"),
                "passing the method as a value is not a call"
            );
        } else {
            assert!(resolved.is_empty());
            assert!(
                file.references.contains(*r),
                "unresolved value stays pending"
            );
        }
    }
}

const ENCLOSING: &str = "enclosing-callback-member";
const LEXICAL: &str = "lexical-callback-value";

#[test]
fn lexical_typescript_member_values_use_enclosing_and_inherited_owners() {
    const BASE: &str = "export class FormBase {\n  handleSubmit(): void {}\n}\n";
    const LOGIN: &str = "import { FormBase } from './base';\ntype Bus = { on(event: string, callback: () => void): void };\nexport class LoginForm extends FormBase {\n  wire(bus: Bus): void { bus.on('submit', this.handleSubmit); }\n}\n";
    const PANEL: &str = "type Bus = { on(event: string, callback: () => void): void };\ndeclare function track(value: unknown): void;\nexport class Panel {\n  views: number[] = [];\n  refresh(): void {}\n  wire(bus: Bus): void {\n    bus.on('update', this.refresh);\n    track(this.views);\n  }\n}\n";
    let t = tempdir().unwrap();
    let root = t.path();
    for (p, s) in [
        ("base.ts", BASE),
        ("login.ts", LOGIN),
        ("panel.ts", PANEL),
        (
            "other.ts",
            "export class Unrelated { handleSubmit(): void {} refresh(): void {} }\n",
        ),
    ] {
        put(root, p, s);
    }
    let mut st = Store::memory().unwrap();
    let original = stable(&mut st, root);
    let login_site = |target| Site {
        caller: "wire",
        caller_kind: "method",
        spelling: "this.handleSubmit",
        line: 4,
        token: "handleSubmit",
        target,
    };
    let panel_sites = [
        Site {
            caller: "wire",
            caller_kind: "method",
            spelling: "this.refresh",
            line: 7,
            token: "refresh",
            target: Some(("panel.ts", "refresh", "method", ENCLOSING)),
        },
        Site {
            caller: "wire",
            caller_kind: "method",
            spelling: "this.views",
            line: 8,
            token: "views",
            target: None,
        },
    ];
    assert_sites(
        &st,
        &original,
        "login.ts",
        LOGIN,
        &[login_site(Some((
            "base.ts",
            "handleSubmit",
            "method",
            ENCLOSING,
        )))],
    );
    assert_sites(&st, &original, "panel.ts", PANEL, &panel_sites);
    let original_raw = raw_file(&st, "login.ts");

    // A real override makes the normalized callback ambiguous; do not guess
    // whether it denotes an inherited body or the override.
    let both = LOGIN.replace("\n}\n", "\n  handleSubmit(): void {}\n}\n");
    put(root, "login.ts", &both);
    let ambiguous = stable(&mut st, root);
    assert_sites(&st, &ambiguous, "login.ts", &both, &[login_site(None)]);
    assert_sites(&st, &ambiguous, "panel.ts", PANEL, &panel_sites);

    // Rebind the unchanged source-level method reference to an actual local
    // declaration by removing the imported inheritance, keeping valid source.
    let local = both.replace(" extends FormBase", "");
    put(root, "login.ts", &local);
    let own = stable(&mut st, root);
    assert_sites(
        &st,
        &own,
        "login.ts",
        &local,
        &[login_site(Some((
            "login.ts",
            "handleSubmit",
            "method",
            ENCLOSING,
        )))],
    );
    put(root, "login.ts", LOGIN);
    let restored = stable(&mut st, root);
    assert_eq!(restored, original);
    assert_eq!(raw_file(&st, "login.ts"), original_raw);
}

#[test]
fn lexical_python_class_values_follow_imports_not_methods_or_namesakes() {
    const PROVIDER: &str =
        "class OrgSerializerFull:\n    pass\n\nclass OrgSerializerBrief:\n    pass\n";
    const VIEWS: &str = "from serializers import OrgSerializerFull, OrgSerializerBrief\n\ndef register(cls):\n    pass\n\nclass OrgViewSet:\n    def get_serializer_class(self, full: bool):\n        if full:\n            return OrgSerializerFull\n        return OrgSerializerBrief\n\nSERIALIZER_REGISTRY = {'org': OrgSerializerFull}\nregister(OrgSerializerBrief)\n";
    const SERVICE: &str = "class Svc:\n    def refresh(self):\n        pass\n\ndef wire(cb):\n    pass\n\ndef setup(refresh, unknown_thing):\n    wire(refresh)\n    return unknown_thing\n";
    let t = tempdir().unwrap();
    let root = t.path();
    for (p, s) in [
        ("serializers.py", PROVIDER),
        ("alternate.py", PROVIDER),
        ("views.py", VIEWS),
        ("svc.py", SERVICE),
    ] {
        put(root, p, s);
    }
    let mut st = Store::memory().unwrap();
    let original = stable(&mut st, root);
    let sites = |provider| {
        [
            Site {
                caller: "get_serializer_class",
                caller_kind: "method",
                spelling: "OrgSerializerFull",
                line: 9,
                token: "OrgSerializerFull",
                target: Some((provider, "OrgSerializerFull", "class", LEXICAL)),
            },
            Site {
                caller: "get_serializer_class",
                caller_kind: "method",
                spelling: "OrgSerializerBrief",
                line: 10,
                token: "OrgSerializerBrief",
                target: Some((provider, "OrgSerializerBrief", "class", LEXICAL)),
            },
            Site {
                caller: "views.py",
                caller_kind: "file",
                spelling: "OrgSerializerFull",
                line: 12,
                token: "OrgSerializerFull",
                target: Some((provider, "OrgSerializerFull", "class", LEXICAL)),
            },
            Site {
                caller: "views.py",
                caller_kind: "file",
                spelling: "OrgSerializerBrief",
                line: 13,
                token: "OrgSerializerBrief",
                target: Some((provider, "OrgSerializerBrief", "class", LEXICAL)),
            },
        ]
    };
    let service_sites = [Site {
        caller: "setup",
        caller_kind: "function",
        spelling: "refresh",
        line: 9,
        token: "refresh",
        target: None,
    }];
    assert_sites(&st, &original, "views.py", VIEWS, &sites("serializers.py"));
    assert_sites(&st, &original, "svc.py", SERVICE, &service_sites);
    let raw = raw_file(&st, "views.py");

    // Same literal class names and call sites, different explicit import.
    let moved = VIEWS.replace("from serializers import", "from alternate import");
    put(root, "views.py", &moved);
    let rebound = stable(&mut st, root);
    assert_sites(&st, &rebound, "views.py", &moved, &sites("alternate.py"));
    assert_eq!(
        callback_refs(&raw_file(&st, "views.py")),
        callback_refs(&raw)
    );

    // Remove one class value use without removing its live declaration or
    // changing the other import/consumer sites.
    let fewer = moved.replace("register(OrgSerializerBrief)", "register(None)");
    put(root, "views.py", &fewer);
    let withdrawn = stable(&mut st, root);
    assert_sites(
        &st,
        &withdrawn,
        "views.py",
        &fewer,
        &sites("alternate.py")[..3],
    );
    assert_sites(&st, &withdrawn, "svc.py", SERVICE, &service_sites);
    put(root, "views.py", VIEWS);
    let restored = stable(&mut st, root);
    assert_eq!(restored, original);
    assert_eq!(raw_file(&st, "views.py"), raw);
}
