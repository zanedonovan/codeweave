#!/usr/bin/env python3
"""Compile selected faults in actual CFML binding.rs with the existing pinned native kernel."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile

ROOT=Path(__file__).resolve().parents[2]
SUBJECT=ROOT/'crates/extract/src/templates/coldfusion/binding.rs'
PARENT=ROOT/'crates/extract/src/templates/coldfusion.rs'
HARNESS=r"""
use cg_kernel::ts::{Node as Ast, Parser};
mod subject;
fn hint(source:&str)->Option<String>{
    let mut p=Parser::new();
    p.set_language(&cg_kernel::grammar_for("cfscript").unwrap()).unwrap();
    let t=p.parse(source,None).unwrap();
    let root=t.root_node();
    assert!(!root.has_error(),"{}: {}",source,root.to_sexp());
    let authority=subject::factory_authority(root,source);
    let mut stack=vec![root];
    while let Some(n)=stack.pop(){
        if n.kind()=="call_expression" && n.child_by_field_name("function").is_some_and(|x|text(x,source)=="x.save"){
            return subject::type_for(n,source,None,authority).map(|v|v.candidate());
        }
        let mut c=n.walk();stack.extend(n.named_children(&mut c));
    }
    panic!("no actual member call")
}
#[test]
fn positive(){
    assert_eq!(hint("component {function go(){var x=CreateObject('svc.One');return x.save();}}").as_deref(),Some("cfml-literal-factory:0:svc.One"));
    assert_eq!(hint("component {function go(){var x=CreateObject('component','svc.One');return x.save(1);}}").as_deref(),Some("cfml-literal-factory:1:svc.One"));
}
#[test]
fn reject_shadow(){
    assert!(hint("component {function CREATEOBJECT(){return 1;} function go(){var x=createObject('svc.One');return x.save();}}").is_none());
}
#[test]
fn reject_noncomponent(){
    assert!(hint("component {function go(){var x=createObject('java','svc.One');return x.save();}}").is_none());
}
#[test]
fn reject_unqualified(){
    assert!(hint("component {function go(){var x=createObject('One');return x.save();}}").is_none());
}
"""
FAULTS=[
    ('trust_intrinsic_spelling_despite_shadow','if word.eq_ignore_ascii_case("createObject") && !direct_factory_callee(n, src) {','if false {','reject_shadow'),
    ('accept_noncomponent_factory','2 if literal(args.named_child(0)?, src)?.eq_ignore_ascii_case("component") => {','2 => {','reject_noncomponent'),
    ('accept_unqualified_factory_path',"(path.contains('.') && path_name(path)).then_some(path)","path_name(path).then_some(path)",'reject_unqualified'),
]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(kernel, target):
    """Reuse only existing locked native dependencies. No mutation of shared target."""
    body=SUBJECT.read_text()
    parent=PARENT.read_text()
    helpers=parent[parent.index('fn text<'):parent.index('fn visibility(')]
    dependencies=sorted({x.parent for x in target.rglob('*.rlib')})
    assert kernel.parent in dependencies
    cmd=['rustc','--edition=2021','--test','-C','debuginfo=0','--extern',f'cg_kernel={kernel}']
    for dep in dependencies:
        cmd.extend(['-L',f'dependency={dep}'])
    with tempfile.TemporaryDirectory() as work:
        w=Path(work)
        subject=w/'subject.rs'
        root=w/'main.rs'
        root.write_text(HARNESS+'\n'+helpers)
        executable=w/'test'
        def tests(source):
            subject.write_text(source)
            subprocess.run([*cmd,root,'-o',executable],capture_output=True,check=True,timeout=120)
            return subprocess.run([executable],capture_output=True,text=True,timeout=60)
        b=tests(body)
        assert b.returncode==0 and '4 passed;' in b.stdout, b.stdout+b.stderr
        observations=[]
        for fault,old,new,name in FAULTS:
            assert body.count(old)==1,(fault,'reviewed source changed')
            result=tests(body.replace(old,new))
            killed=re.findall(r'^test (\S+) \.\.\. FAILED$',result.stdout,re.M)
            assert result.returncode!=0 and killed==[name],(fault,result.stdout,result.stderr)
            observations.append(dict(fault=fault,status='killed',killed_by=killed))
    return dict(subject_sha256=sha(SUBJECT),parent_source_sha256=sha(PARENT),
                driver_sha256=sha(Path(__file__)),kernel_rlib_sha256=sha(kernel),
                lock_sha256=sha(ROOT/'Cargo.lock'),rustc=subprocess.check_output(['rustc','--version'],text=True).strip(),
                baseline_tests=4,mutants=observations,
                scope='actual full binding.rs and exact lexical helper source from its parent, native CFScript kernel rlib; no whole-project mutation percentage')


if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__)
    a.add_argument('kernel',type=Path)
    a.add_argument('target',type=Path)
    a.add_argument('output',type=Path)
    p=a.parse_args()
    d=run(p.kernel.resolve(),p.target.resolve())
    p.output.write_text(json.dumps(d,indent=2)+'\n')
    print(f"{len(d['mutants'])} selected compiling CFML guard faults killed")
