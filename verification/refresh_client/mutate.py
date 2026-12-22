"""Compile one frozen refresh module, its real support functions, and three bounded guard faults."""
import argparse,hashlib,os,json,subprocess,tempfile,tomllib
from pathlib import Path
assertions="""
#[cfg(test)] mod ownership_control { use super::*;
#[test] fn extra_fields_or_wrong_args_never_authorize_json_refresh(){
    let x = r#"{"mcpServers":{"codeweave":{"command":"/old","args":["--db","wanted"],"env":{"private":"harmless"}}}}"#;
    assert!(plan(x,Client::Pi,"/old","/new",&["--db".to_owned(),"wanted".to_owned()]).is_err());
    let x = r#"{"mcpServers":{"codeweave":{"command":"/old","args":["--db","OTHER"]}}}"#;
    assert!(plan(x,Client::Antigravity,"/old","/new",&["--db".to_owned(),"wanted".to_owned()]).is_err());
    let x = r#"{"mcpServers":{"codeweave":{"command":"/old","args":["--db","wanted"]}}}"#;
    assert!(matches!(plan(x,Client::Pi,"/old","/new",&["--db".to_owned(),"wanted".to_owned()]).unwrap(), Plan::Change(_)));
}}
"""
faults=[('replace-foreign-same-name','refresh.rs','value == json!({"command":old,"args":args})','value["command"] == old','ownership_control::extra_fields_or_wrong_args_never_authorize_json_refresh'),
        ('same-bytes-new-inode','refresh/unix.rs','a.ino == b.ino','true','unix::tests::refuses_replaced_inode_even_if_identical_bytes'),
        ('accept-special-mode','refresh/unix.rs','md.mode() & 0o7000 == 0','true','unix::tests::rejects_special_mode_and_does_not_create_lock_on_noop')]
def run(root,revision):
    git=lambda *a:subprocess.check_output(['git','-C',root,*a])
    rev=git('rev-parse',revision+'^{commit}').decode().strip()
    read=lambda p:git('show',rev+':'+p).decode()
    base='crates/cli/src/lifecycle/config';sources={f:read(base+'/'+f) for f in ('refresh.rs','refresh/unix.rs','managed_toml.rs','discovery.rs')}
    orig=read(base+'.rs');d=sources.pop('discovery.rs')
    # Helpers below are exact slices of the same original module, not stand-ins.
    sources['discovery.rs']='use anyhow::{bail,ensure,Context,Result};use std::path::Path;\n'+d[d.index('#[cfg(unix)]\npub(super) fn confined_directory'):d.index('// Relative paths here')]
    sources['root.rs']='''use anyhow::{ensure,Context,Result};use serde::{de::{Deserialize,Deserializer,MapAccess,Visitor}};use serde_json::value::RawValue;
use std::{fmt,collections::BTreeMap,io::Read,fs::Permissions,path::Path};
mod managed_toml;mod discovery;mod refresh;
'''+orig[orig.index('type RawMap'):orig.index('fn asraw')]+orig[orig.index('const MANAGED_TABLE:'):orig.index('fn toml_edit(')]+orig[orig.index('fn read_regular('):orig.index('pub(super) fn edit(')]
    locked=tomllib.loads(read('Cargo.lock'))['package']
    deps=['anyhow','serde','serde_json','rustix','libc','clap','tempfile','toml_edit']
    features={'serde':['derive'],'serde_json':['raw_value'],'clap':['derive'],'rustix':['fs']}
    dep={}
    for k in deps:
        dep[k]=next(q['version'] for q in locked if q['name']==k and (k!='rustix' or q['version'].startswith('1.')))
    results=[]
    with tempfile.TemporaryDirectory() as w:
        tmp=Path(w);src=tmp/'src/lifecycle';(src/'config/refresh').mkdir(parents=True)
        for f,v in sources.items():
            dest=src/('config.rs' if f=='root.rs' else 'config/'+f);dest.write_text(v+(assertions if f=='refresh.rs' else ''))
        (src.parent/'lib.rs').write_text('#![allow(dead_code)]\nmod lifecycle;');(src/'mod.rs').write_text('mod config;')
        manifest='[package]\nname="codeweave-local-refresh-guard"\nversion="0.0.0"\nedition="2021"\n[dependencies]\n'
        for k in deps:
            manifest+=k+'={version="='+dep[k]+'"'+(', features='+json.dumps(features[k]) if k in features else '')+'}\n'
        (tmp/'Cargo.toml').write_text(manifest)
        env=dict(os.environ,CARGO_TARGET_DIR=str(tmp/'build'),CARGO_BUILD_JOBS='2',CARGO_PROFILE_DEV_DEBUG='0',CARGO_PROFILE_TEST_DEBUG='0',CARGO_NET_OFFLINE='true',CARGO_INCREMENTAL='0')
        def do(*cmd):
            return subprocess.run(['cargo',*cmd],cwd=tmp,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=300)
        if do('generate-lockfile','--offline').returncode:raise ValueError('locked source dependencies unavailable')
        ctrl=do('test','--offline','--locked','--lib')
        if ctrl.returncode or '4 passed' not in ctrl.stdout:raise RuntimeError('invalid baseline: '+ctrl.stdout[-1000:])
        for label,f,old,new,name in faults:
            p=src/'config'/f;good=p.read_text()
            if good.count(old)!=1:raise ValueError('mutation site changed '+label)
            p.write_text(good.replace(old,new));full='lifecycle::config::refresh::'+name
            try:r=do('test','--offline','--locked','--lib',full,'--','--exact')
            finally:p.write_text(good)
            if r.returncode and ('test '+full+' ... FAILED') in r.stdout and 'panicked at' in r.stdout and '0 passed; 1 failed' in r.stdout:state='killed'
            elif not r.returncode and '1 passed' in r.stdout:state='survived'
            else:raise RuntimeError('unviable '+label+': '+r.stdout[-950:])
            results.append(dict(fault=label,outcome=state,actual_test=full));print(label,state,flush=True)
    return dict(revision=rev,scope='Production refresh module, Unix path+inode/policy and actual shared helper sources compiled in an isolated crate; not whole-product mutation coverage.',baseline='4 passed',runner_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),source_sha256={k:hashlib.sha256(v.encode()).hexdigest() for k,v in sources.items()},results=results)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('repository',type=Path);p.add_argument('revision');p.add_argument('out',type=Path)
    a=p.parse_args();d=run(a.repository.resolve(),a.revision);a.out.write_text(json.dumps(d,indent=2)+'\n')
    if not all(r['outcome']=='killed' for r in d['results']):raise SystemExit(1)
