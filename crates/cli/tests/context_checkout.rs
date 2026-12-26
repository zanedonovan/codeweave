//! Explicit local source context; never a source grant to the shared query transports.
#![cfg(unix)]
use cg_core::Store;
use serde_json::Value;
use std::{fs, path::Path, process::{Command, Output}};
use tempfile::tempdir;

const CODE: &str = "export function paymentRoot(): number {\n  /* P186_MATCHED_SOURCE */\n  return 7;\n}\n";
const DRIFT: &str = "export function paymentRoot(): number {\n  /* P186_CHANGED_SOURCE */\n  return 7;\n}\n";
fn command(root: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_codeweave"));
    c.current_dir(root).env_remove("SPANNERCG_DB").env_remove("SPANNERCG_REPO")
        .env("SPANNERCG_NO_UPDATE_CHECK","1")
        .env("SPANNERCG_NO_DAEMON","1").env("SPANNERCG_NO_WATCH","1");
    c
}
fn selected(db: &Path, root: &Path, repo: &str) -> Command {
    let mut c = command(root);
    c.arg("--db").arg(db).args(["--repo", repo]);
    c
}
fn run(db: &Path, root: &Path, repo: &str, args: &[&str]) -> Output {
    selected(db,root,repo).args(args).output().unwrap()
}
fn success(o: Output) -> String {
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}
fn value(o: Output) -> Value {
    serde_json::from_str(&success(o)).unwrap()
}
fn refuse(o: Output) {
    assert!(!o.status.success());
    assert!(o.stdout.is_empty(),"partial source output");
    assert!(!String::from_utf8_lossy(&o.stderr).contains("P186_MATCHED_SOURCE"));
}
fn fixture(root: &Path) {
    fs::create_dir(root).unwrap();
    fs::write(root.join("payment.ts"),CODE).unwrap();
}
fn index(db: &Path, root: &Path, repo: &str, retain: bool) {
    let mut c=selected(db,root,repo);
    c.arg("index");
    if retain { c.arg("--store-source"); }
    success(c.output().unwrap());
}
fn checkout(db: &Path, cwd: &Path, repo: &str, root: &Path, query: &str, more: &[&str]) -> Output {
    selected(db,cwd,repo).args(["--json","context",query,"--checkout-source"])
        .arg(root).args(more).output().unwrap()
}
fn code<'a>(v: &'a Value, node: &str) -> &'a Value {
    &v["nodes"].as_array().unwrap().iter().find(|n| n["name"]==node).expect("indexed target")["code"]
}

#[test]
fn explicit_context_matches_digest_without_retaining_or_changing_default_output() {
    let d=tempdir().unwrap();
    let root=d.path().join("repo"); fixture(&root);
    let db=d.path().join("graph.sqlite");
    index(&db,&root,"scope",false);
    let old=success(run(&db,&root,"scope",&["--json","context","paymentRoot"]));
    let before=Store::open_read_only(&db).unwrap().snapshot("scope").unwrap().unwrap();
    assert!(before.files.iter().all(|f| f.source.is_none()));
    let plain:Value=serde_json::from_str(&old).unwrap();
    assert_eq!(code(&plain,"paymentRoot")["reason"],"source not retained");
    let v=value(checkout(&db,&root,"scope",&root,"paymentRoot",&[]));
    assert_eq!(v["revision"],plain["revision"]);
    assert_eq!(code(&v,"paymentRoot")["origin"],"verifiedCheckout");
    assert_eq!(code(&v,"paymentRoot")["checkoutEvidence"],"matched");
    assert!(code(&v,"paymentRoot")["text"].as_str().unwrap().contains("P186_MATCHED_SOURCE"));
    let md=success(selected(&db,&root,"scope").args(["context","paymentRoot","--checkout-source"]).arg(&root).arg("--markdown").output().unwrap());
    assert!(md.contains("### Code") && md.contains("verified checkout sample") && md.contains("P186_MATCHED_SOURCE"));
    for limit in [ ["--max-code-blocks","0"], ["--max-code-block-size","0"], ["--max-nodes","0"] ] {
        let v=value(checkout(&db,&root,"scope",&root,"paymentRoot",&limit));
        assert!(!v.to_string().contains("P186_MATCHED_SOURCE"));
    }
    let path=root.join("payment.ts");
    assert_eq!(CODE.len(),DRIFT.len());
    let modified=fs::metadata(&path).unwrap().modified().unwrap();
    fs::write(&path,DRIFT).unwrap();
    fs::OpenOptions::new().write(true).open(&path).unwrap().set_times(fs::FileTimes::new().set_modified(modified)).unwrap();
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(),modified);
    let drift=value(checkout(&db,&root,"scope",&root,"paymentRoot",&[]));
    assert_eq!(code(&drift,"paymentRoot")["checkoutEvidence"],"drifted");
    assert_eq!(code(&drift,"paymentRoot")["available"],false);
    assert!(!drift.to_string().contains("P186_CHANGED_SOURCE"));
    fs::remove_file(&path).unwrap();
    let absent=value(checkout(&db,&root,"scope",&root,"paymentRoot",&[]));
    assert_eq!(code(&absent,"paymentRoot")["checkoutEvidence"],"absent");
    fs::write(&path,CODE).unwrap();
    let restored=value(checkout(&db,&root,"scope",&root,"paymentRoot",&[]));
    assert_eq!(restored,v);
    assert_eq!(success(run(&db,&root,"scope",&["--json","context","paymentRoot"])),old);
    let after=Store::open_read_only(&db).unwrap().snapshot("scope").unwrap().unwrap();
    assert_eq!(before,after);
    // Retention remains a separate publication/read profile; no live fallback.
    index(&db,&root,"scope",true);
    let retained=success(run(&db,&root,"scope",&["--json","context","paymentRoot"]));
    let retained_v:Value=serde_json::from_str(&retained).unwrap();
    assert_eq!(code(&retained_v,"paymentRoot")["origin"],"indexedSnapshot");
    fs::write(&path,DRIFT).unwrap();
    let drift=value(checkout(&db,&root,"scope",&root,"paymentRoot",&[]));
    assert_eq!(code(&drift,"paymentRoot")["checkoutEvidence"],"drifted");
    assert!(!drift.to_string().contains("P186_CHANGED_SOURCE"));
    assert_eq!(success(run(&db,&root,"scope",&["--json","context","paymentRoot"])),retained);
}

#[test]
fn explicit_selection_and_unsafe_aliases_never_read_another_checkout() {
    let d=tempdir().unwrap();
    let root=d.path().join("repo"); fixture(&root);
    let other=d.path().join("other"); fixture(&other);
    let db=d.path().join("graph.sqlite");
    index(&db,&root,"scope",false);
    index(&db,&other,"other",false);
    refuse(checkout(&db,&root,"scope",&other,"paymentRoot",&[]));
    refuse(checkout(&db,&root,"other",&root,"paymentRoot",&[]));
    refuse(command(&root).arg("--db").arg(&db).args(["context","paymentRoot","--checkout-source"]).arg(&root).output().unwrap());
    refuse(command(&root).env("SPANNERCG_DB",&db).env("SPANNERCG_REPO","scope").args(["context","paymentRoot","--checkout-source"]).arg(&root).output().unwrap());
    refuse(checkout(&db,&root,"scope",&root,"paymentRoot",&["--no-code"]));
    let path=root.join("payment.ts");
    let link=d.path().join("hard.rs");
    fs::hard_link(&path,&link).unwrap();
    refuse(checkout(&db,&root,"scope",&root,"paymentRoot",&[]));
    // Zero requested blocks must not even attempt the linked file.
    let no=value(checkout(&db,&root,"scope",&root,"paymentRoot",&["--max-code-blocks","0"]));
    assert!(!no.to_string().contains("P186_MATCHED_SOURCE"));
    fs::remove_file(link).unwrap();
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(other.join("payment.ts"),&path).unwrap();
    refuse(checkout(&db,&root,"scope",&root,"paymentRoot",&[]));
    fs::remove_file(&path).unwrap();
    fs::write(&path,CODE).unwrap();
    assert_eq!(code(&value(checkout(&db,&root,"scope",&root,"paymentRoot",&[])),"paymentRoot")["origin"],"verifiedCheckout");
}

#[test]
fn protected_paths_and_context_file_budget_do_not_admit_source() {
    let d=tempdir().unwrap();
    let root=d.path().join("repo"); fixture(&root);
    fs::write(root.join("application.yaml"),"guardedSetting: P186_PRIVATE_CONFIGURATION\n").unwrap();
    fs::write(root.join("large.ts"),"import { paymentRoot } from './payment';\nexport function oversizedPayload() { return paymentRoot(); }\n").unwrap();
    let db=d.path().join("graph.sqlite");
    index(&db,&root,"scope",false);
    // The configuration remains indexed, but even a symlink to its same old
    // contents must not be opened by this request.
    let config=root.join("application.yaml");
    fs::rename(&config,d.path().join("external.yaml")).unwrap();
    std::os::unix::fs::symlink(d.path().join("external.yaml"),&config).unwrap();
    let v=value(checkout(&db,&root,"scope",&root,"guardedSetting",&[]));
    assert_eq!(code(&v,"guardedSetting")["reason"],"configuration values withheld");
    assert!(!v.to_string().contains("P186_PRIVATE_CONFIGURATION"));
    // First publish a small admitted file. Growing it after publication must
    // disposition only its source block, even beyond the generic 4 MiB limit.
    let large=root.join("large.ts");
    let small=value(checkout(&db,&root,"scope",&root,"oversizedPayload",&[]));
    assert_eq!(code(&small,"oversizedPayload")["origin"],"verifiedCheckout");
    for bytes in [256*1024+1,4*1024*1024+1] {
        let file=fs::OpenOptions::new().write(true).open(&large).unwrap();
        file.set_len(bytes).unwrap();
        drop(file);
        let big=value(checkout(&db,&root,"scope",&root,"oversizedPayload",&[]));
        assert_eq!(big["revision"],small["revision"]);
        assert_eq!(code(&big,"oversizedPayload")["reason"],"checkout file exceeds context source limit");
        assert_eq!(code(&big,"oversizedPayload")["available"],false);
        assert!(code(&big,"oversizedPayload")["text"].is_null());
        assert_eq!(code(&big,"paymentRoot")["origin"],"verifiedCheckout");
        assert!(code(&big,"paymentRoot")["text"].as_str().unwrap().contains("P186_MATCHED_SOURCE"));
    }
}
