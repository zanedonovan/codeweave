#!/usr/bin/env python3
"""Replay selected faults on a frozen indexer using an isolated <=300 MiB build area.
Read-only compatible Cargo 1.100 dependency artifacts are required, not rebuilt.
Compile the actual subject crate + original acceptance tests for each variant.
"""
import argparse,hashlib,json,os,re,subprocess,tempfile
from pathlib import Path
F="java_wiring/dispatch.rs"
FAULTS=[
    ("accept-incompatible-result","if a.returns != b.returns {","if false && a.returns != b.returns {"),
    ("accept-partial-implementation","!candidates.is_empty() && candidates.len() == i.members.len()","!candidates.is_empty()"),
    ("rebind-compiler-owned-class","if covered.contains(p.as_str())","if (false && covered.contains(p.as_str()))"),
]
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',type=Path,required=True);p.add_argument('--read-target',type=Path,required=True)
    p.add_argument('--subject-rlib',type=Path,help='Alternative coherent cargo dev-profile indexer artifact when active test-profile workspace dependencies have moved');p.add_argument('--source-sha',required=True);p.add_argument('--out',type=Path,required=True);a=p.parse_args()
    base=a.read_target.resolve()/'debug/build'; repo=a.root.resolve()
    # Resolve exact library fingerprints of the existing successful test build,
    # including transitive deps. No writes, environment installation or cargo lock.
    heads=list(base.glob('cg-indexer/*/fingerprint/test-integration-test-java_wiring.json'))
    if len(heads)!=1:raise RuntimeError('requires exactly one compiled java_wiring acceptance fingerprint')
    fprints={}
    for path in base.glob('*/*/fingerprint/lib-*'):
        if path.suffix=='':
            fprints.setdefault((path.name[4:],int.from_bytes(bytes.fromhex(path.read_text()),'little')),[]).append(path)
    outs=[str(q) for q in base.glob('*/*/out') if any(q.glob('*.rlib')) or any(q.glob('*.so'))]
    test_json=json.loads(heads[0].read_bytes())
    index_h=next(h for _,n,_,h in test_json['deps'] if n=='cg_indexer')
    if a.subject_rlib:
        subject_rlib=a.subject_rlib.resolve();idx=subject_rlib.parent.parent/'fingerprint/lib-cg_indexer'
        if not subject_rlib.is_relative_to(base):raise ValueError('subject not in permitted cache')
    else:
        (idx,)=fprints[('cg_indexer',index_h)]
        (subject_rlib,)=list((idx.parent.parent/'out').glob('libcg_indexer-*.rlib'))
    # Read rustc's *actual embedded names and crate hashes*. This diagnostic
    # mode only inspects an rlib and does not compile our subject with nightly
    # language extensions. sysroot collisions (notably libc) have no local file.
    metadata=subprocess.check_output(['rustc','-Zls=root',subject_rlib],env=dict(os.environ,RUSTC_BOOTSTRAP='1'),text=True)
    by_name={}
    for n,id in re.findall(r'^\d+ (\w+)-([0-9a-f]{16}) hash',metadata,re.M):
        libs=list(base.glob('*/'+id+'/out/lib'+n+'-'+id+'.rlib')) or list(base.glob('*/'+id+'/out/lib'+n+'-'+id+'.so'))
        if libs:by_name.setdefault(n,[]).extend(libs)
    def externs(fp, replacement=None):
        out=[]
        for _,n,_,h in json.loads(fp.read_bytes())['deps']:
            if n=='build_script_build':continue
            if replacement and n=='cg_indexer':art=[replacement]
            elif len(by_name.get(n,[]))==1:art=by_name[n]
            else:
                entries=fprints.get((n,h),[])
                if len(entries)!=1:raise RuntimeError('missing or ambiguous exact compiled dependency: '+n)
                dn=entries[0].parent.parent/'out';art=list(dn.glob('lib'+n+'-*.rlib')) or list(dn.glob('lib'+n+'-*.so'))
            if len(art)!=1:raise RuntimeError('not a linkable dependency: '+n)
            out+=['--extern',n+'='+str(art[0])]
        return out
    with tempfile.TemporaryDirectory() as w:
        work=Path(w)
        # Extract exact Git tree, restricted to live indexer+fixture inputs.
        proc=subprocess.Popen(['git','-C',repo,'archive',a.source_sha,'crates/indexer'],stdout=subprocess.PIPE)
        subprocess.run(['tar','-x','-C',work],stdin=proc.stdout,check=True)
        if proc.wait():raise RuntimeError('git archive failed')
        index=work/'crates/indexer';out=work/'subject';out.mkdir()
        rlib=out/'libcg_indexer.rlib';test=out/'java_wiring'; ev=dict(os.environ,CARGO_MANIFEST_DIR=str(index),TMPDIR=str(out))
        shared=['rustc','--edition=2021','-C','debuginfo=0','-C','strip=debuginfo','--cap-lints','allow',*('-Ldependency='+q for q in outs)]
        testdeps=externs(heads[0],rlib);deps=externs(idx.with_suffix('.json'))
        path=index/'src'/F;s=path.read_text();seen=[]
        def compile_run():
            for old in [test,rlib]:old.unlink(missing_ok=True)
            subprocess.run([*shared,'--crate-name','cg_indexer','--crate-type=rlib','src/lib.rs','-o',rlib,*deps],check=True,cwd=index,env=ev)
            subprocess.run([*shared,'--test','tests/java_wiring.rs','-o',test,*testdeps],check=True,cwd=index,env=ev)
            r=subprocess.run([test,'--test-threads=1'],cwd=index,env=ev,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=90)
            bad=[v[5:-11].strip() for v in r.stdout.splitlines() if v.startswith('test ') and v.endswith(' ... FAILED')]
            if bool(r.returncode)!=bool(bad):raise RuntimeError(r.stdout[-2000:])
            used=sum(q.stat().st_blocks*512 for q in work.rglob('*') if q.is_file())
            if used>300*1024**2:raise RuntimeError('private artifact budget exceeded')
            seen.append(used);return bad
        if compile_run():raise RuntimeError('baseline not green')
        results=[]
        for name,before,after in FAULTS:
            if s.count(before)!=1:raise RuntimeError('bad mutation anchor: '+name)
            path.write_text(s.replace(before,after))
            failures=compile_run();results.append({'id':name,'state':'killed' if failures else 'survived','failed':failures});print(name,failures,flush=True)
        result={'source':a.source_sha,'file':'crates/indexer/src/'+F,'test':'crates/indexer/tests/java_wiring.rs','subject_file_sha256':hashlib.sha256(s.encode()).hexdigest(),'verification_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),'scope':'Three targeted Java declaration bridge source faults; actual isolated subject and same acceptance tests, prebuilt Rust dependencies read-only; compilation/test crash not counted. Not an exhaustive mutation score.','maximum_measured_private_bytes':max(seen),'baseline':'10/10 passed','results':results}
        a.out.write_text(json.dumps(result,indent=2)+'\n')
        if any(not x['failed'] for x in results):raise SystemExit(1)
if __name__=='__main__':main()
