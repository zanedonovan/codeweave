"""Both lanes run the same pinned source, including every row of each generated test."""
import argparse,hashlib,importlib.util,json,os,re,shutil,subprocess,tempfile
from collections import Counter
from pathlib import Path
HERE=Path(__file__).resolve().parent
RES=HERE.parent/'resolution_bodies'
s=importlib.util.spec_from_file_location('body',RES/'run.py');b=importlib.util.module_from_spec(s);s.loader.exec_module(b)
GROUPS=['Local-variable receiver-type inference (#1108)','Literal receivers and nested-local scope (#1230)','Go field-chain receiver calls (#1276)','Imported singleton instance-method calls (#1292)']
def run(up,cli):
 src=b.portable.pinned_tests(up,b.portable.PIN,['resolution'])
 rows=json.loads(subprocess.check_output(['node',HERE/'sites.cjs',up],input=src['resolution']))
 expected={1970:17,1989:1,2011:1,2074:4,2115:2,2558:1,2610:1,2683:1,2754:1}
 if Counter(r['line']for r in rows)!=expected or len({r['title'] for r in rows})!=29:raise ValueError('incomplete pinned cases')
 with tempfile.TemporaryDirectory() as w:
  w=Path(w);exe=w/'codeweave';shutil.copy2(cli,exe)
  kw=dict(pattern='^Resolution Module (?:'+'|'.join(map(re.escape,GROUPS))+') ',expected_count=29,require_assertions=True,adapter_path=HERE/'adapter.mjs',alias_names=b.ALIASES,support_modules={'resolution-base.mjs':RES/'adapter.mjs'})
  refs=b.portable.lane(w,up,exe,False,src,**kw);rust=b.portable.lane(w,up,exe,True,src,**kw)
  result=b.bind(rows,refs,rust)
  if b.portable.pinned_tests(up,b.portable.PIN,['resolution'])!=src:raise ValueError('input changed')
  return dict(upstream=b.portable.PIN,source_sha256=hashlib.sha256(src['resolution']).hexdigest(),binary_sha256=b.portable.digest(exe),sources={str(p.relative_to(HERE.parents[1])):b.portable.digest(p) for p in (HERE/'sites.cjs',Path(__file__),HERE/'adapter.mjs',RES/'adapter.mjs',RES/'run.py',Path(b.portable.__file__))},groups=GROUPS,declaration_sites=len(expected),invocations=len(result),cases=result)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('cli',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
 r=run(a.upstream.resolve(),a.cli.resolve());a.out.write_text(json.dumps(r,indent=2,ensure_ascii=False)+'\n')
 print([(k,sum(c[k]['status']=='passed' for c in r['cases']))for k in ('reference','rust')]);assert all(c['reference']['status']=='passed' for c in r['cases'])
