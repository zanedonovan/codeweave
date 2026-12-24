"""Rejoin the actual historical RN raw profiles without rerunning or inventing a body."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys

H=Path(__file__).resolve().parent
PIN='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
FILE='react-native-bridge.test.ts'
LINES={'p20-mobile':[82,90,97,106,113,132,149,168,185,204,225,244,256,272,281],
       'p22-framework':[313]}

def sha(p):
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()

def measure(up,prior,mobile,framework):
    source=subprocess.check_output(['git','-C',up,'show',f'{PIN}:__tests__/{FILE}'])
    prev_manifest=json.loads((prior/'manifest.json').read_bytes())
    all_rows=[]; reports={}; native_sha=None
    for name,current in [('p20-mobile',mobile),('p22-framework',framework)]:
        previous=prior/(name+'.json');old=json.loads(previous.read_bytes());new=json.loads(current.read_bytes())
        assert prev_manifest['receipts_sha256'][previous.name]==sha(previous) and old['cli_sha256']==prev_manifest['binary_sha256']
        assert old['upstream']==new['upstream']==PIN and old['source_sha256']==new['source_sha256']
        assert new['source_sha256'][FILE]==hashlib.sha256(source).hexdigest()
        assert old['transport_sha256']==new['transport_sha256']
        for path,digest in new['transport_sha256'].items():
            assert sha(H.parents[1]/path)==digest,(name,'support digest')
        if native_sha is None:native_sha=new['cli_sha256']
        assert native_sha==new['cli_sha256']
        selected=json.loads(subprocess.check_output(['node',H.parent/'quality/phase16_sites.cjs',up],
                    input=json.dumps(dict(file=FILE,source=source.decode(),lines=LINES[name])).encode()))
        def key(c):return c['file'],c['line'],c['title'],c['expect_sites'],c.get('parameter_id'),c.get('condition')
        domain={key(v):v for v in selected}
        def observations(d):
            out={}
            for c in d['cases']:
                if c['file']!=FILE or c['line']not in LINES[name]:continue
                k=key(c);assert k in domain and k not in out
                assert c['reference']['status']=='passed'
                assert c['rust']['status'] in ('passed','failed')
                if c['rust']['status']=='failed':
                    assert c['rust']['failure'].startswith('AssertionError:'),(name,c['line'],'infrastructure failure cannot be raw proof')
                out[k]=c
            assert out.keys()==domain.keys()
            return out
        a,b=observations(old),observations(new)
        for k,r in b.items():
            all_rows.append(dict(**r,prior_rust=a[k]['rust'],historical_profile=name))
        reports[name]={'prior_sha256':sha(previous),'current_sha256':sha(current),'sdk_sha256':new['sdk_sha256'],'prior_sdk_sha256':old['sdk_sha256']}
    assert len({(r['file'],r['line'])for r in all_rows})==16 and sum(r['expect_sites']for r in all_rows)==19
    before=sum(r['prior_rust']['status']=='passed' for r in all_rows)
    after=sum(r['rust']['status']=='passed' for r in all_rows)
    assert before==7
    return dict(upstream=PIN,source_sha256=hashlib.sha256(source).hexdigest(),prior_cli_sha256=prev_manifest['binary_sha256'],
                cli_sha256=native_sha,driver_sha256=sha(__file__),new_declaration_sites=0,
                reports=reports,declaration_sites=16,static_expect_sites=19,
                previous_raw_pass=before,current_raw_pass=after,
                gains=[r['line']for r in all_rows if r['prior_rust']['status']!='passed' and r['rust']['status']=='passed'],
                losses=[r['line']for r in all_rows if r['prior_rust']['status']=='passed' and r['rust']['status']!='passed'],
                cases=all_rows)

if __name__=='__main__':
    up,prior,mobile,framework,out=map(lambda p:Path(p).resolve(),sys.argv[1:])
    d=measure(up,prior,mobile,framework);out.write_text(json.dumps(d,indent=2)+'\n')
    print(d['previous_raw_pass'],d['current_raw_pass'],d['gains'],d['losses'])
