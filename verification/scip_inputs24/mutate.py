"""Compile one baseline and local mutations against the same locked native dependency fingerprints."""
import hashlib,json,os,shutil,subprocess,sys,tempfile
from pathlib import Path
def sha(f):
    with open(f,'rb')as src:return hashlib.file_digest(src,'sha256').hexdigest()
F=[
 ('accept-an-empty-only-additional-directory','inputs.rs','ensure!(nonempty,','ensure!(nonempty || r.files.values().any(|e| e.stamp.len > 0),','inputs::tests::each_explicit_operand_requires_data_and_discovery_is_not_decode'),
 ('trust-stale-discovery-after-decode','inputs.rs','        self.recheck()','        Ok(())','inputs::tests::a_changed_name_or_zero_length_link_never_proves_stability'),
 ('collapse-version-before-header-report','header.rs','        version,','        version: ".",','header::tests::diagnostic_groups_preserve_wire_spelling_while_versioned_symbols_are_distinct'),
]
def run(root,target):
    fp=[json.loads(f.read_text())for f in target.rglob('test-lib-cg_indexer.json')]
    [obj]=[f for f in fp if json.loads(f['features'])==[]]
    dirs=sorted({p.parent.resolve()for pat in ('*.so','*.dylib','*.rlib','*.a')for p in target.rglob(pat)})
    links=[a for d in dirs for a in ('-Ldependency='+str(d),'-Lnative='+str(d))];deps={}
    for _,name,_,identity in obj['deps']:
        paths=set()
        for f in target.rglob('lib-'+name):
            raw=f.read_text()
            if len(raw)==16 and int.from_bytes(bytes.fromhex(raw),'little')==identity:
                h=f.parent.parent.name if f.parent.name=='fingerprint' else f.parent.name.rsplit('-',1)[-1]
                paths.update(target.rglob('lib'+name+'-'+h+'.rlib'))
        if len(paths)!=1:raise RuntimeError('missing or ambiguous locked dependency '+name)
        deps[name]=paths.pop()
    ext=[a for n,p in sorted(deps.items()) for a in ['--extern',f'{n}={p}']]
    records=[]
    with tempfile.TemporaryDirectory()as tmp:
        tmp=Path(tmp);src=tmp/'src';shutil.copytree(root/'crates/indexer/src',src);exe=tmp/'indexer-tests'
        for f in [None]+F:
            if f:
                title,p,old,new,name=f;dest=src/'overlay'/p;text=dest.read_text()
                if text.count(old)!=1:raise ValueError('mutation source moved: '+title)
                dest.write_text(text.replace(old,new))
            c=subprocess.run(['rustc','--crate-name','cg_indexer','--edition=2021','-Awarnings','--test','-Cstrip=symbols','-Cdebuginfo=0',src/'lib.rs',*ext,*links,'-o',exe],capture_output=True,timeout=240)
            if c.returncode:raise RuntimeError(c.stderr.decode()[-1500:])
            assert sum(p.stat().st_size for p in tmp.rglob('*')if p.is_file())<250*1024**2
            test='overlay::'+(name if f else '')
            e=subprocess.run([exe,test,*(['--exact']if f else [])],capture_output=True,text=True,timeout=60)
            if f:
                killed=e.returncode!=0 and f'test {test} ... FAILED'in e.stdout and '0 passed; 1 failed'in e.stdout
                if e.returncode and not killed:raise RuntimeError(e.stdout[-900:])
                records.append(dict(name=title,test=test,state='killed'if killed else'survived',binary_sha256=sha(exe)));dest.write_text(text)
            else:
                assert not e.returncode and '22 passed; 0 failed'in e.stdout
                records.append(dict(baseline='indexer-overlay',tests=22,binary_sha256=sha(exe)))
            print(records[-1],flush=True);exe.unlink()
    return dict(toolchain=subprocess.check_output(['rustc','-V'],text=True).strip(),scope='Three named, compiling diff-based mutations. Not all possible mutations.',source_sha256={p:sha(root/'crates/indexer/src/overlay'/p)for p in sorted({f[1]for f in F})},script_sha256=sha(__file__),records=records)
if __name__=='__main__':
    root,target,out=map(lambda s:Path(s).resolve(),sys.argv[1:]);o=run(root,target);out.write_text(json.dumps(o,indent=2)+'\n');assert all(r.get('state','killed')=='killed'for r in o['records'])
