"""Measure whole original mobile syntax and bridge unit bodies, including bodies with no JS call source."""
import hashlib,importlib.util,json,os,re,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
P=H.parent/'portable_bodies/run.py'
Q=H.parent/'quality/phase16_sites.cjs'
sp=importlib.util.spec_from_file_location('portable',P);p=importlib.util.module_from_spec(sp);sp.loader.exec_module(p)
S={'react-native-bridge':[82,90,97,106,113,132,149,168,185,204,225,244,256,272,281],'expo-modules':[17,53,66,76],'fabric-view':[17,42,48]}
if __name__=='__main__':
    up,sdk,cli,out=map(lambda a:Path(a).resolve(),sys.argv[1:])
    shas=p.digest(sdk),p.digest(cli)
    bodies=p.pinned_tests(up,p.PIN,list(S));rows=[];hashes={};os.environ['MOBILE20_SDK']=str(sdk)
    for k,ls in S.items():
        name=k+'.test.ts';src=bodies[k];hashes[name]=hashlib.sha256(src).hexdigest()
        rows+=json.loads(subprocess.check_output(['node',Q,up],input=json.dumps(dict(file=name,lines=ls,source=src.decode())).encode()))
    assert len(rows)==22 and sum(r['expect_sites']for r in rows)==34
    kw=dict(pattern='^(?:'+'|'.join(re.escape(r['title'])for r in rows)+')$',expected_count=22,adapter_path=H/'adapter.mjs',alias_names=tuple('../src/resolution/frameworks/'+n for n in ('fabric','react-native','expo-modules'))+('../src',),require_assertions=True)
    with tempfile.TemporaryDirectory()as tmp:
        a,z=[p.lane(Path(tmp),up,cli,port,bodies,**kw)for port in (False,True)]
    for r in rows:r.update(reference=a[r['file'],r['title']],rust=z[r['file'],r['title']])
    assert shas==(p.digest(sdk),p.digest(cli))
    o=dict(upstream=p.PIN,source_sha256=hashes,cli_sha256=shas[1],sdk_sha256=shas[0],cases=rows,transport_sha256={str(x.relative_to(H.parents[1])):p.digest(x)for x in (Q,P,H/'adapter.mjs',Path(__file__).resolve())},scope='Only project-scoped edges from actual files and explicit call sites are projected. Static syntax detection is distinct from registration. No source body or native graph row is invented from synthetic caller metadata.')
    out.write_text(json.dumps(o,indent=2)+'\n');print({k:[(r['file'],r['line'],r[k].get('failure','')[:90])for r in rows if r[k]['status']!='passed'] for k in ('reference','rust')},flush=True);assert all(r['reference']['status']=='passed'for r in rows)
