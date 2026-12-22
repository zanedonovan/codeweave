use super::checkout::Checkout;
use sha2::{Digest,Sha256};
use std::{fs,os::unix::fs::symlink};
use tempfile::tempdir;
const CONTENT:&[u8]=b"public fixture code\n";

#[test]
fn changed_bytes_are_rejected_after_open() {
    let tmp=tempdir().unwrap();
    let dir=Checkout::open(tmp.path()).unwrap();
    fs::write(tmp.path().join("a.rs"),CONTENT).unwrap();
    let hash=format!("{:x}",Sha256::digest(CONTENT));
    assert!(dir.read_verified("a.rs",&hash).is_ok());
    fs::write(tmp.path().join("a.rs"),b"private marker here\n").unwrap();
    assert!(dir.read_verified("a.rs",&hash).is_err(),"stale bytes passed integrity verification");
}
#[test]
fn link_to_matching_bytes_is_not_a_file_entitlement() {
    let tmp=tempdir().unwrap();
    let root=tmp.path().join("tree");
    fs::create_dir(&root).unwrap();fs::create_dir(tmp.path().join("sibling")).unwrap();
    fs::write(tmp.path().join("sibling/a.rs"),CONTENT).unwrap();
    symlink(tmp.path().join("sibling"),root.join("dir")).unwrap();
    let dir=Checkout::open(&root).unwrap();
    let hash=format!("{:x}",Sha256::digest(CONTENT));
    assert!(dir.read_verified("dir/a.rs",&hash).is_err(),"accepted path through a symlinked directory");
}
#[test]
fn replacement_is_a_different_checkout() {
    let tmp=tempdir().unwrap();let root=tmp.path().join("tree");
    fs::create_dir(&root).unwrap();let before=Checkout::open(&root).unwrap();
    fs::rename(&root,tmp.path().join("old")).unwrap();
    fs::create_dir(&root).unwrap();let after=Checkout::open(&root).unwrap();
    assert_ne!(before.binding().unwrap(),after.binding().unwrap(),"same path is not a checkout identity");
}
