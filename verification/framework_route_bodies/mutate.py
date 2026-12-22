#!/usr/bin/env python3
"""Compile four faults against actual source/test bytes using only already-built dependencies."""
import argparse,hashlib,json,shutil,subprocess,tempfile
from pathlib import Path
FAULTS=[
 ('byte-columns','python','s[b - p.column..b].encode_utf16().count() as u32','p.column as u32','explicit_route_fragments_are_bounded_source_sites_not_authenticated_bindings'),
 ('accept-fourth-semver-component','manifest','}) && parts.next().is_none()','})','astro_path_convention_requires_direct_package_and_top_level_endpoint_and_retracts'),
 ('publish-colliding-dynamic-or-index-routes','astro','|| census[&(root, pattern(name))] != 1','|| false','astro_path_convention_requires_direct_package_and_top_level_endpoint_and_retracts'),
 ('accept-default-instead-of-named-http-export','astro','module.exports_own_name(name) &&','module.exports_local_value(name) &&','astro_path_convention_requires_direct_package_and_top_level_endpoint_and_retracts'),
]
def digest(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def dependencies(target, suite="python_frameworks"):
    # Both Cargo layouts: existing parent-qualified fingerprint/ or .fingerprint/<unit>/.
    marks=list(target.rglob(f'test-integration-test-{suite}.json'))
    if len(marks)!=1:raise ValueError(f'run cargo test --locked -p cg-indexer --test {suite} in one fresh debug target first')
    deps={}
    for _,name,_,identity in json.loads(marks[0].read_text())['deps']:
        if name=='cg_indexer':continue # compiled anew for each isolated run
        choices=[]
        for mark in target.rglob('lib-'+name):
            raw=mark.read_text()
            if len(raw)!=16 or int.from_bytes(bytes.fromhex(raw),'little')!=identity:continue
            hashed=mark.parent.parent.name if mark.parent.name=='fingerprint' else mark.parent.name.rsplit('-',1)[-1]
            choices+=list(target.rglob('lib'+name+'-'+hashed+'.rlib'))
        if len(choices)!=1:raise ValueError('missing or ambiguous locked dependency: '+name)
        deps[name]=choices[0].resolve()
    dirs=sorted({p.parent.resolve() for pattern in ['*.rlib','*.so','*.dylib','*.a'] for p in target.rglob(pattern)})
    return deps,[arg for d in dirs for arg in ['-Ldependency='+str(d),'-Lnative='+str(d)]]
def execute(root,target,suite="python_frameworks",faults=FAULTS,count=6,extra_sources=()):
    deps,libs=dependencies(target,suite)
    args=['rustc','--edition=2021','-Awarnings','-Cdebuginfo=0','-Cstrip=symbols','-Ccodegen-units=16']
    ext=lambda sel:[arg for name,path in sorted(sel.items()) for arg in ['--extern',f'{name}={path}']]
    source=root/'crates/indexer';test=source/'tests'/f'{suite}.rs'
    records=[]
    with tempfile.TemporaryDirectory() as td:
        work=Path(td);code=work/'src';shutil.copytree(source/'src',code)
        for f in [None,*faults]:
            if f:
                title,name,before,after,case=f;p=code/'route_candidates'/(name+'.rs');raw=p.read_text()
                if raw.count(before)!=1:raise ValueError('anchor changed '+title)
                p.write_text(raw.replace(before,after))
            lib=work/'libcg_indexer.rlib';bin=work/'probe'
            subprocess.run([*args,'--crate-name','cg_indexer','--crate-type=rlib',code/'lib.rs',*ext({n:p for n,p in deps.items() if n!='tempfile'}),*libs,'-o',lib],check=True,capture_output=True,timeout=240)
            subprocess.run([*args,'--test',test,*ext(dict(deps,cg_indexer=lib)),*libs,'-Ldependency='+str(work),'-o',bin],check=True,capture_output=True,timeout=240)
            size=sum(p.stat().st_size for p in work.rglob('*') if p.is_file())
            if size>250*1024*1024:raise RuntimeError('private output budget exceeded')
            r=subprocess.run([bin,*([case,'--exact'] if f else [])],capture_output=True,text=True,timeout=60)
            if f:
                killed=(r.returncode!=0 and f'test {case} ... FAILED' in r.stdout and '0 passed; 1 failed' in r.stdout)
                if r.returncode and not killed:raise RuntimeError('unexpected non-assertion failure: '+r.stdout[-1400:])
                records.append(dict(name=title,state='killed' if killed else 'survived',expected_test=case,binary_sha256=digest(bin),scratch_bytes=size))
                p.write_text(raw)
            else:
                if r.returncode or f'{count} passed; 0 failed' not in r.stdout:raise RuntimeError('broken baseline '+r.stdout[-1400:])
                baseline=dict(result=f'{count} passed',binary_sha256=digest(bin),scratch_bytes=size)
            print(records[-1]['state']+' '+title if f else f'baseline {count}/{count}',flush=True)
            bin.unlink();lib.unlink()
    return dict(toolchain=subprocess.check_output(['rustc','-V'],text=True).strip(),scope=f'{len(faults)} chosen compiled production mutations under temporary source/output. Dependencies read from the test profile; no edits to shared target, no extrapolated score. Tests and baseline identical.',baseline=baseline,mutations=records,runner_sha256=digest(Path(__file__)),source_sha256={str(x.relative_to(root)):digest(x) for x in sorted([*(source/'src').rglob('*.rs'),test,*extra_sources])},direct_dependencies_sha256={k:digest(v) for k,v in deps.items()})
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',type=Path,required=True);p.add_argument('--target',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
    try:out=execute(a.root.resolve(),a.target.resolve())
    except subprocess.CalledProcessError as e:raise SystemExit(e.stderr.decode()[-1600:])
    a.output.write_text(json.dumps(out,indent=2)+'\n')
    if any(v['state']!='killed' for v in out['mutations']):raise SystemExit(1)
