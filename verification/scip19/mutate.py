"""Compile one baseline and local mutations against the same locked native dependency fingerprints."""
import hashlib,json,os,shutil,subprocess,sys,tempfile
from pathlib import Path
def sha(f):
    with open(f,'rb')as src:return hashlib.file_digest(src,'sha256').hexdigest()
F=[
 ('accept-first-suffix','suffix.rs','matches.next().is_none().then_some(*v)','Some(*v)','suffix::suffixes_match_complete_literal_components_and_only_unique_paths'),
 ('drop-arrow-anchor','js_names.rs','coords.push(rhs.start_byte());','let _ = rhs;','js_names::tests::expression_receiver_and_argument_vs_invoked_name'),
 ('tagged-template-is-call','js_names.rs',' || n.child_by_field_name("arguments")?.kind() != "arguments"','','js_names::tests::expression_receiver_and_argument_vs_invoked_name'),
 ('ignore-serialized-escaping','inspect.rs','Count(1024 * 1024)','Count(4 * 1024 * 1024)','inspect::tests::malformed_wire_ranges_and_json_escaping_fail_closed'),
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
                assert not e.returncode and '17 passed; 0 failed'in e.stdout
                records.append(dict(baseline='indexer-overlay',tests=17,binary_sha256=sha(exe)))
            print(records[-1],flush=True);exe.unlink()
    return dict(toolchain=subprocess.check_output(['rustc','-V'],text=True).strip(),scope='Four named, compiling diff-based mutations. Not all possible mutations.',source_sha256={p:sha(root/'crates/indexer/src/overlay'/p)for p in sorted({f[1]for f in F})},script_sha256=sha(__file__),records=records)
if __name__=='__main__':
    root,target,out=map(lambda s:Path(s).resolve(),sys.argv[1:]);o=run(root,target);out.write_text(json.dumps(o,indent=2)+'\n');assert all(r.get('state','killed')=='killed'for r in o['records'])
