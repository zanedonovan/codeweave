use cg_core::{GraphFile, Snapshot, Store};
use cg_indexer::index;
use std::{fs, path::Path};
use tempfile::tempdir;
fn put(d: &Path, p: &str, s: &str) {
    let p = d.join(p);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap()
}
fn links<'a>(s: &'a Snapshot, f: &'a GraphFile) -> Vec<(&'a str, &'a str, &'a str)> {
    f.edges
        .iter()
        .filter(|e| e.metadata["basis"] == "infrastructure-scope")
        .filter_map(|e| {
            s.files
                .iter()
                .flat_map(|f| &f.nodes)
                .find(|n| n.id == e.target)
                .map(|n| {
                    (
                        e.kind.as_str(),
                        n.file_path.as_str(),
                        n.qualified_name.as_str(),
                    )
                })
        })
        .collect()
}
#[test]
fn rooted_iac_namespace_and_static_module_links_have_no_sibling_or_dynamic_fallback() {
    let d = tempdir().unwrap();
    let mut store = Store::memory().unwrap();
    for(p,s) in [("default.nix","let a = import ./safe; b = import <outside>; c = import var; in a\n"),("safe/default.nix","{}"),("outside.nix","{}"),("var.nix","{}"),
 ("net/core.tf","variable \"name\" { type = string }\nlocals { title = var.name }\nmodule \"child\" {\n source = \"./child\"\n label = local.title\n}\noutput \"got\" { value = module.child.message }\n"),
 ("net/child/vars.tf","variable \"label\" { type = string }\noutput \"message\" { value = var.label }\n"),("net/env/dev.tfvars","name = \"ok\"\n"),
 ("other/vars.tf","variable \"label\" { type = string }\noutput \"message\" {value=var.label}\n"),
 ("net/dynamic.tf","module \"unseen\" {\n source = var.src\n label = \"no\"\n}\nmodule \"external\" {\n source = \"registry/thing/aws\"\n label = \"no\"\n}\n")] {put(d.path(),p,s)}
    index(&mut store, d.path(), "iac", &Default::default()).unwrap();
    let s = store.snapshot("iac").unwrap().unwrap();
    let forf = |p| links(&s, s.files.iter().find(|f| f.path == p).unwrap());
    assert_eq!(
        forf("default.nix"),
        vec![("imports", "safe/default.nix", "safe/default.nix")]
    );
    let net = forf("net/core.tf");
    for expect in [
        ("references", "net/core.tf", "var.name"),
        ("references", "net/core.tf", "local.title"),
        ("imports", "net/child/vars.tf", "net/child/vars.tf"),
        ("references", "net/child/vars.tf", "var.label"),
        ("references", "net/child/vars.tf", "output.message"),
        ("references", "net/core.tf", "module.child"),
    ] {
        assert!(net.contains(&expect), "{expect:?}: {net:?}");
    }
    assert_eq!(
        forf("net/env/dev.tfvars"),
        vec![("references", "net/core.tf", "var.name")]
    );
    assert!(forf("net/dynamic.tf").is_empty());
    put(
        d.path(),
        "net/child/dup.tf",
        "variable \"label\" {type=string}\n",
    );
    index(&mut store, d.path(), "iac", &Default::default()).unwrap();
    let s = store.snapshot("iac").unwrap().unwrap();
    let f = s.files.iter().find(|f| f.path == "net/core.tf").unwrap();
    assert!(!links(&s, f).iter().any(|(_, _, q)| *q == "var.label"));
}
