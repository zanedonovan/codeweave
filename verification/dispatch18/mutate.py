"""Compile chosen Rust faults in private copies, sharing immutable Cargo dependency artifacts only."""
import hashlib,json,os,shutil,subprocess,sys,tempfile
from pathlib import Path
H=lambda p: hashlib.file_digest(open(p,'rb'),'sha256').hexdigest()
here=Path(__file__).resolve().parent
def run(root,target):
    fp=[(f,json.loads(f.read_text())) for f in target.rglob('test-lib-cg_core.json')]
    [(file,obj)]=[(f,o) for f,o in fp if json.loads(o['features'])==['syntax-hints']]
    args=['rustc','--edition=2021','-Awarnings','--test','-Cstrip=symbols','-Cdebuginfo=0']
    dirs=sorted({p.parent.resolve()for pat in ('*.so','*.dylib','*.rlib','*.a')for p in target.rglob(pat)})
    links=[a for d in dirs for a in ('-Ldependency='+str(d),'-Lnative='+str(d))];deps={}
    for _,name,_,identity in obj['deps']:
        paths=[]
        for f in target.rglob('lib-'+name):
            raw=f.read_text()
            if len(raw)==16 and int.from_bytes(bytes.fromhex(raw),'little')==identity:
                h=f.parent.parent.name if f.parent.name=='fingerprint' else f.parent.name.rsplit('-',1)[-1]
                paths.extend(target.rglob('lib'+name+'-'+h+'.rlib'))
        if len(paths)!=1:raise RuntimeError('missing or ambiguous locked dependency '+name)
        deps[name]=paths[0]
    ext=[a for n,p in sorted(deps.items()) for a in ['--extern',f'{n}={p}']]
    faults=[
      ('do-not-consume-type-parameter','descriptor.rs','s = s.strip_prefix(closer)?;','return None;','descriptor::terminal_descriptor_boundaries'),
      ('accept-unclosed-disambiguator','descriptor.rs','s = s[n..].strip_prefix(").")?;','s = "";','descriptor::terminal_descriptor_boundaries'),
      ('treat-prefix-as-exact','src/dynamic_sites.rs','"literal prefix"\n                }','"literal spelling"\n                }','dynamic_sites::tests::lexical_bindings_and_subtrees_are_not_runtime_dispatch'),
      ('remove-three-hint-cap','src/dynamic_sites.rs','out.len() >= 3','out.len() >= 4','dynamic_sites::tests::labels_dedupe_per_key_and_caps_without_raw_target_claims'),
    ]
    records=[]
    with tempfile.TemporaryDirectory() as d:
        d=Path(d);core=d/'src';shutil.copytree(root/'crates/core/src',core);dfile=d/'descriptor.rs';shutil.copyfile(root/'crates/indexer/src/overlay/descriptor.rs',dfile)
        shutil.copytree(root/'crates/core/tests', d/'tests')
        (d/'test.rs').write_text('mod descriptor;\n')
        for group in ('descriptor','core'):
            selected=[f for f in faults if (f[1]=='descriptor.rs')==(group=='descriptor')]
            baseline='terminal_descriptor_boundaries' if group=='descriptor' else 'dynamic_sites::'
            for fault in [None]+selected:
                bin=d/'probe';dest=None
                if fault:
                    label,src,old,new,name=fault;dest=d/src;raw=dest.read_text()
                    if raw.count(old)!=1:raise RuntimeError('moved anchor: '+label)
                    dest.write_text(raw.replace(old,new))
                cargs=[*args,d/'test.rs'] if group=='descriptor' else [*args,'--cfg','feature="syntax-hints"','--crate-name','cg_core',core/'lib.rs',*ext,*links]
                comp=subprocess.run([*cargs,'-o',bin],capture_output=True,timeout=180)
                if comp.returncode:raise RuntimeError(comp.stderr.decode()[-1500:])
                sz=sum(p.stat().st_size for p in d.rglob('*')if p.is_file());assert sz<250*1024**2
                t=subprocess.run([bin,*([name,'--exact']if fault else [baseline])],capture_output=True,text=True,timeout=60)
                if fault:
                    killed=t.returncode!=0 and f'test {name} ... FAILED' in t.stdout and '0 passed; 1 failed' in t.stdout
                    if t.returncode and not killed:raise RuntimeError(t.stdout[-900:])
                    records.append(dict(name=label,expected_test=name,state='killed' if killed else 'survived',binary_sha256=H(bin)));dest.write_text(raw)
                else:
                    passed=1 if group=='descriptor' else 3;assert not t.returncode and f'{passed} passed; 0 failed' in t.stdout
                    records.append(dict(baseline=group,tests=passed,binary_sha256=H(bin)))
                print(records[-1],flush=True);bin.unlink()
    return dict(toolchain=subprocess.check_output(['rustc','-V'],text=True).strip(),scope='Four selected first-party compiled source mutations, not exhaustive. Actual core library / standalone exact descriptor module on the same negative tests. Separate temporary outputs.',script_sha256=H(__file__),source_sha256={str(p.relative_to(root)):H(p) for p in [root/'crates/core/src/dynamic_sites.rs',root/'crates/indexer/src/overlay/descriptor.rs']},records=records)
if __name__=='__main__':
    root,target,out=map(lambda s:Path(s).resolve(),sys.argv[1:]);data=run(root,target);out.write_text(json.dumps(data,indent=2)+'\n');assert all(r.get('state','killed')=='killed'for r in data['records'])
