#!/usr/bin/env python3
"""Compile selected faults in the actual lexical guard with locked TS/JS grammars and real raw graph inputs."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import tempfile
import tomllib

from controls import SCOPE
ROOT=Path(__file__).resolve().parents[2]
LEX=ROOT/'crates/indexer/src/lexical.rs'
GUARD=LEX.parent/'lexical/local_calls.rs'
RUNTIME='''function target(){return 1;}
function classShadow(){class target{}; return target();}
function enumShadow(){enum target {A}; return target();}
namespace Scope {namespace target {export const x=1;} export function moduleShadow(){return target();}}
function typeOnly(){type target=number;return target();}
'''
FAULTS=[
    ('omit-parameter-bindings','self.record(owner, n, None);','/* missing parameter binding */','parameters'),
    ('lose-var-hoist','nearest(n, var), n.child_by_field_name("name")','nearest(n, false), n.child_by_field_name("name")','hoisted'),
    ('omit-noncallable-class-enum-namespace','self.block_value_name(owner, name);','/* missing value binding */','runtime_values'),
]
DRIVER=r'''
extern crate self as cg_core;
extern crate self as cg_kernel;
use serde::Deserialize;
#[derive(Deserialize)] #[serde(rename_all="camelCase")]
pub struct Reference {reference_kind:String,reference_name:String,line:u32,column:u32}
#[derive(Deserialize)] #[serde(rename_all="camelCase")]
pub struct GraphNode {id:String,name:String,kind:String,start_line:u32,start_column:u32}
#[derive(Deserialize)] #[serde(rename_all="camelCase")]
pub struct GraphFile {language:String,references:Vec<Reference>,nodes:Vec<GraphNode>}
pub fn grammar_for(l:&str)->Option<tree_sitter::Language>{
    match l { "typescript"=>Some(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()),
              "tsx"=>Some(tree_sitter_typescript::LANGUAGE_TSX.into()),
              "javascript"|"jsx"=>Some(tree_sitter_javascript::LANGUAGE.into()),
              _=>None }
}
mod resolution { IDENT_BODY }
mod lexical;
fn inspect(src:&str, data:&str, expected:&[(u32,&str,bool)]) {
    let f:GraphFile=serde_json::from_str(data).unwrap();
    let guards=lexical::local_calls::vetoes(&f,src);
    for &(line,name,veto) in expected {
        let i=f.references.iter().position(|r| r.line==line && r.reference_kind=="calls" && r.reference_name==name).expect("actual raw site");
        match guards.get(&i) {
            Some(None) => assert!(veto,"{line}: unexpected veto"),
            Some(Some(id)) => {
                assert!(!veto,"{line}: wrong outer target {id}");
                assert!(f.nodes.iter().any(|n| n.id==*id && n.name==name && n.kind=="function"));
            }
            None => panic!("missing local source guard at {line}"),
        }
    }
}
const SRC:&str=include_str!("../scope.txt"); const FACTS:&str=include_str!("../scope.json");
const RUNTIME:&str=include_str!("../runtime.txt"); const RF:&str=include_str!("../runtime.json");
#[test] fn parameters(){inspect(SRC,FACTS,&[(4,"callback",true),(7,"callback",true),(8,"callback",true)]);}
#[test] fn hoisted(){inspect(SRC,FACTS,&[(10,"callback",true)]);}
#[test] fn runtime_values(){inspect(RUNTIME,RF,&[(2,"target",true),(3,"target",true),(4,"target",true)]);}
#[test] fn positives(){inspect(SRC,FACTS,&[(3,"callback",false),(3,"arrow",false),(12,"callback",false),(13,"callback",false),(14,"onlyHere",false)]);inspect(RUNTIME,RF,&[(5,"target",false)]);}
'''
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def run(cli,out):
    with tempfile.TemporaryDirectory()as w:
        base=Path(w);src=base/'src';src.mkdir();(src/'lexical').mkdir()
        (src/'lexical.rs').write_bytes(LEX.read_bytes());target=src/'lexical/local_calls.rs';original=GUARD.read_text();target.write_text(original)
        ident=re.search(r'pub\(crate\) fn ident\(s: &str\).*?^\}',(LEX.parent/'resolution.rs').read_text(),re.M|re.S)
        assert ident
        (src/'lib.rs').write_text(DRIVER.replace('IDENT_BODY',ident[0]))
        fingerprints={}
        for name,input in [('scope',SCOPE),('runtime',RUNTIME)]:
            p=base/name;p.mkdir();f=p/'input.ts';f.write_text(input)
            db=base/(name+'.db')
            subprocess.run([cli,'--db',db,'--repo','r','index',p,'--json'],check=True,capture_output=True,timeout=60)
            with sqlite3.connect(f'file:{db}?mode=ro',uri=True)as c:
                row,=c.execute('select data from file').fetchall()
            (base/(name+'.txt')).write_text(input);(base/(name+'.json')).write_text(row[0])
            fingerprints[name]=[sha(base/(name+'.txt')),sha(base/(name+'.json'))]
        locked=tomllib.loads((ROOT/'Cargo.lock').read_text())
        versions={r['name']:r['version']for r in locked['package'] if r['name'] in ['tree-sitter','tree-sitter-typescript','tree-sitter-javascript','serde','serde_json']}
        (base/'Cargo.toml').write_text('[package]\nname="local-binding-guard-mutants"\nversion="0.0.0"\nedition="2021"\n[workspace]\n[dependencies]\n'+''.join(f'{n} = {{ version="={v}"'+(', features=["derive"]'if n=='serde'else'')+' }\n'for n,v in versions.items()))
        shutil.copyfile(ROOT/'Cargo.lock',base/'Cargo.lock')
        env=dict(os.environ,CARGO_TARGET_DIR=str(base/'target'),CARGO_BUILD_JOBS='2',CARGO_INCREMENTAL='0',CARGO_PROFILE_DEV_DEBUG='0',CARGO_PROFILE_TEST_DEBUG='0')
        def cargo(*args):
            return subprocess.run(['cargo',*args],cwd=base,env=env,capture_output=True,text=True,timeout=300)
        r=cargo('metadata','--offline','--format-version','1');assert r.returncode==0,r.stderr[-1200:]
        def pins(p):
            return {(d['name'],d['version'],d['source'],d['checksum'])for d in tomllib.loads(p.read_text())['package']if 'source'in d}
        assert pins(base/'Cargo.lock') <= pins(ROOT/'Cargo.lock')
        r=cargo('test','--offline','--locked','--lib');assert r.returncode==0 and '4 passed;'in r.stdout,r.stdout[-1800:]+r.stderr[-1200:]
        result=[]
        for fault,old,new,name in FAULTS:
            assert original.count(old)==1,(fault,'source changed')
            target.write_text(original.replace(old,new))
            r=cargo('test','--offline','--locked','--lib')
            failed=re.findall(r'^test (\S+) \.\.\. FAILED$',r.stdout,re.M)
            assert r.returncode!=0 and failed==[name],(fault,r.stdout[-1600:],r.stderr[-600:])
            result.append({'fault':fault,'killed_by':failed})
    out.write_text(json.dumps({'source_sha256':sha(GUARD),'lexical_sha256':sha(LEX),'verifier_sha256':sha(Path(__file__)),'raw_cli_sha256':sha(cli),'fixtures':fingerprints,'baseline_tests':4,'mutants':result},indent=2)+'\n')
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__);a.add_argument('cli',type=Path);a.add_argument('out',type=Path);p=a.parse_args();run(p.cli.resolve(),p.out.resolve())
