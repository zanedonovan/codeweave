"""Whole-body dispatch cohort: assertions against source archives and real Codeweave SQLite rows."""
import hashlib,importlib.util,json,os,re,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
P=H.parent/'portable_bodies/run.py'
Q=H.parent/'quality/phase16_sites.cjs'
sp=importlib.util.spec_from_file_location('portable',P);p=importlib.util.module_from_spec(sp);sp.loader.exec_module(p)
by={'celery-dispatch':[32,114],'laravel-event':[38,161],'mediatr-dispatch':[38,119],'spring-event':[39,121],'sidekiq-dispatch':[37,120],'erlang-behaviour':[49,126,160],'closure-collection':[42,135],'object-registry':[31],'nix-option':[49,85,127,155,195,241]}
S={k+'-synthesizer':v for k,v in by.items()}|{'synthesis-tail-scaling':[33]}
def measure(up,cli):
    cli_sha=p.digest(cli);bodies=p.pinned_tests(up,p.PIN,list(S));rows=[];hashes={}
    for k,ls in S.items():
        name=k+'.test.ts';src=bodies[k];hashes[name]=hashlib.sha256(src).hexdigest()
        rows+=json.loads(subprocess.check_output(['node',Q,up],input=json.dumps(dict(file=name,lines=ls,source=src.decode())).encode()))
    assert len(rows)==23 and sum(r['expect_sites']for r in rows)==80
    support={'cli-core.mjs':H.parent/'portable_bodies/adapter.mjs'}
    kw=dict(pattern='^(?:'+'|'.join(re.escape(r['title'])for r in rows)+')$',expected_count=23,adapter_path=H/'adapter.mjs',alias_names=('../src',),support_modules=support,require_assertions=True)
    with tempfile.TemporaryDirectory()as tmp:
        a=p.lane(Path(tmp),up,cli,False,bodies,**kw);z=p.lane(Path(tmp),up,cli,True,bodies,**kw)
    for r in rows:r.update(reference=a[r['file'],r['title']],rust=z[r['file'],r['title']])
    assert cli_sha==p.digest(cli) and all(r['reference']['status']=='passed'for r in rows)
    # A missing adapter method/field is a transport failure, never an observed graph mismatch.
    for r in rows:
        err=r['rust'].get('failure') or ''
        if err and not err.startswith('AssertionError:'):raise ValueError((r['file'],r['line'],err))
    return dict(upstream=p.PIN,source_sha256=hashes,cli_sha256=cli_sha,cases=rows,transport_sha256={str(x.relative_to(H.parents[1])):p.digest(x)for x in (Q,P,H/'adapter.mjs',Path(__file__).resolve(),*support.values())},scope='23 untouched upstream assertions-bearing test bodies; native TEMP SQL projects the actual scoped graph without rewriting edge kinds, metadata, or identities. Kotlin miniature source pair is not a configured/compiled KMP build.')
if __name__=='__main__':
    up,cli,out=map(lambda a:Path(a).resolve(),sys.argv[1:]);m=measure(up,cli);out.write_text(json.dumps(m,indent=2)+'\n')
    print({k:sum(r[k]['status']=='passed'for r in m['cases'])for k in ['reference','rust']})
    print([(r['file'],r['line'],r['rust'].get('failure','')[:85]) for r in m['cases'] if r['rust']['status']!='passed'])
