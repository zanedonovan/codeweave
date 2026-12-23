#!/usr/bin/env python3
"""Compile selected faults in the actual data-only manifest parser, using its pinned TS grammar."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import tomllib

ROOT=Path(__file__).resolve().parents[2]
SOURCE=ROOT/'crates/indexer/src/project_paths/ohpm.rs'
TEST=r'''
extern crate self as cg_kernel;
pub fn grammar_for(name:&str)->Option<tree_sitter::Language>{
    (name=="typescript").then(||tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into())
}
mod subject;
#[test] fn positive(){
    assert!(subject::test_manifest("{name:'consumer',main:'entry.ets',dependencies:{data:'file:../data',},extras:[1,true,null,]}").is_some());
}
#[test] fn duplicate_keys(){
    assert!(subject::test_manifest("{name:'consumer',dependencies:{data:'file:../good',data:'file:../decoy'}}").is_none());
}
#[test] fn main_parent(){
    let m=subject::test_manifest("{name:'consumer',main:'../entry.ets'}").unwrap();
    assert!(m.is_none());
}
#[test] fn array_hole(){
    assert!(subject::test_manifest("{name:'consumer',extras:[,true]}").is_none());
}
'''
FAULTS=[
    ('last_duplicate_key_wins','if fields.insert(key.into(), sub).is_some() {\n                    return None;\n                }','fields.insert(key.into(), sub);','duplicate_keys'),
    ('allow_parent_main','path(s, false) && (s.ends_with(".ets") || s.ends_with(".ts"))','path(s, true) && (s.ends_with(".ets") || s.ends_with(".ts"))','main_parent'),
    ('allow_js_array_elision','"," if !wants_value => wants_value = true,','"," => wants_value = true,','array_hole'),
]
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def run(output):
    with tempfile.TemporaryDirectory()as w:
        base=Path(w);src=base/'src';src.mkdir()
        original=SOURCE.read_text()
        # Copy the production parser and manifest fields verbatim. Exclude
        # only unrelated checkout I/O and hard-directory policy helpers.
        body=original[original.index('const MAX_MANIFEST:'):original.index('enum Entry {')]
        a=body.index('fn allowed_dir');b=body.index('#[derive(Default)]\nstruct Manifest',a)
        body=body[:a]+body[b:]
        body='use serde_json::{Map,Value};\nuse std::collections::BTreeMap;\nuse tree_sitter::{Node,Parser};\n'+body
        body+='\npub fn test_manifest(s:&str)->Option<Option<String>>{Manifest::parse(s.as_bytes()).map(|m|m.main)}\n'
        source=src/'subject.rs';source.write_text(body);(src/'lib.rs').write_text(TEST)
        locked=tomllib.loads((ROOT/'Cargo.lock').read_text())
        vs={p['name']:p['version']for p in locked['package'] if p['name']in ['tree-sitter','tree-sitter-typescript','serde_json']}
        (base/'Cargo.toml').write_text('[package]\nname="ohpm-manifest-guard"\nversion="0.0.0"\nedition="2021"\n[workspace]\n[dependencies]\n'+''.join(f'{n}="={v}"\n'for n,v in vs.items()))
        shutil.copyfile(ROOT/'Cargo.lock',base/'Cargo.lock')
        env=dict(os.environ,CARGO_TARGET_DIR=str(base/'target'),CARGO_INCREMENTAL='0',CARGO_PROFILE_DEV_DEBUG='0',CARGO_PROFILE_TEST_DEBUG='0',CARGO_BUILD_JOBS='2')
        def cargo(*args):
            return subprocess.run(['cargo',*args],cwd=base,env=env,capture_output=True,text=True,timeout=240)
        r=cargo('metadata','--offline','--format-version','1');assert r.returncode==0,r.stderr[-1200:]
        def pins(p):
            return {(d['name'],d['version'],d['source'],d['checksum'])for d in tomllib.loads(p.read_text())['package']if 'source'in d}
        assert pins(base/'Cargo.lock')<=pins(ROOT/'Cargo.lock')
        r=cargo('test','--offline','--locked','--lib')
        assert r.returncode==0 and '4 passed;'in r.stdout,r.stdout[-1800:]+r.stderr[-1500:]
        results=[]
        for fault,old,new,name in FAULTS:
            assert body.count(old)==1,(fault,'reviewed exact source anchor changed')
            source.write_text(body.replace(old,new))
            r=cargo('test','--offline','--locked','--lib')
            failed=re.findall(r'^test (\S+) \.\.\. FAILED$',r.stdout,re.M)
            assert r.returncode!=0 and failed==[name],(fault,r.stdout[-1800:],r.stderr[-500:])
            results.append({'fault':fault,'killed_by':failed})
    output.write_text(json.dumps({'source_sha256':sha(SOURCE),'verifier_sha256':sha(Path(__file__)),'baseline_tests':4,'mutants':results,'scope':'actual production data-only parser and manifest fields on the exact locked native TypeScript grammar; checkout filesystem policy and ArkTS event graph not mutated here'},indent=2)+'\n')
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__);a.add_argument('output',type=Path);p=a.parse_args();run(p.output.resolve())
