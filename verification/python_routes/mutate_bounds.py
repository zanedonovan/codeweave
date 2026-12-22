#!/usr/bin/env python3
"""Exercise malformed route, repository boundary and compiler overlay cases."""
import importlib.util
from pathlib import Path
f=Path(__file__).resolve().parents[1]/'sidekiq_nix/mutate.py';s=importlib.util.spec_from_file_location('controls',f);m=importlib.util.module_from_spec(s);s.loader.exec_module(m)
FAULTS=[('rust-receiver-parent-crosses-crate','resolution','if first == "super" && (base == crate_root || !base.pop())','if first == "super" && !base.pop()'),('goframe-empty-http-item','goframe','!v.is_empty() && v.bytes().all(|c| c.is_ascii_alphabetic())','v.bytes().all(|c| c.is_ascii_alphabetic())'),('scip-conflicting-kinds-guessed','overlay','if types.get(&rel.symbol).is_some_and(|kinds| kinds.len() > 1)','if false'),('scip-conflicting-definitions-first-wins','overlay','if set.len() == 1 {','if !set.is_empty() {'),('scip-ignore-artifact-staleness','overlay','&& last.content_hash != f.content_hash','&& false')]
if __name__=='__main__':m.main(FAULTS,None,'cg-indexer-bounds-mutation','Five selected repository/type/domain boundary faults, isolated copies and real named failing tests.',lib_tests=True)
