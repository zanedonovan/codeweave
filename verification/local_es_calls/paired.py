"""29 previously run declarations' runtime rows plus the three source-project disambiguation rows."""
import importlib.util,json,hashlib,subprocess,re,shutil,tempfile,sys
from pathlib import Path
from collections import Counter
HERE=Path(__file__).resolve().parent
OLD=HERE.parent/'receiver_bodies'
s=importlib.util.spec_from_file_location('r',OLD/'run.py');r=importlib.util.module_from_spec(s);s.loader.exec_module(r)
b=r.b
def measure(up,cli):
 src=b.portable.pinned_tests(up,b.portable.PIN,['resolution'])
 rows=json.loads(subprocess.check_output(['node',OLD/'sites.cjs',up],input=src['resolution']))
 # Select literal sites by TypeScript AST. Do not select the other five helper-only assertions.
 more=json.loads(subprocess.check_output(['node',HERE.parent/'quality/phase16_sites.cjs',up],input=json.dumps(dict(file='resolution.test.ts',source=src['resolution'].decode(),lines=[1610,1681,1716])).encode()))
 if len(rows)!=29 or [x['line'] for x in more]!=[1610,1681,1716]:raise ValueError('incomplete selection')
 rows.extend(more)
 with tempfile.TemporaryDirectory() as w:
  w=Path(w);exe=w/'codeweave';shutil.copy2(cli,exe)
  kw=dict(pattern='^(?:'+'|'.join(re.escape(t['title']) for t in rows)+')$',expected_count=32,require_assertions=True,adapter_path=OLD/'adapter.mjs',alias_names=b.ALIASES,support_modules={'resolution-base.mjs':r.RES/'adapter.mjs'})
  refs=b.portable.lane(w,up,exe,False,src,**kw);rust=b.portable.lane(w,up,exe,True,src,**kw)
  result=b.bind(rows,refs,rust)
  if b.portable.pinned_tests(up,b.portable.PIN,['resolution'])!=src:raise ValueError('changed original')
  return dict(upstream=b.portable.PIN,source_sha256=hashlib.sha256(src['resolution']).hexdigest(),binary_sha256=b.portable.digest(exe),sources={str(p.relative_to(HERE.parents[1])):b.portable.digest(p) for p in (Path(__file__),OLD/'sites.cjs',OLD/'run.py',OLD/'adapter.mjs',r.RES/'adapter.mjs',r.RES/'run.py',Path(b.portable.__file__),HERE.parent/'quality/phase16_sites.cjs')},declaration_sites=12,new_declaration_sites=3,invocations=32,cases=result)
if __name__=='__main__':
 up,cli,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);d=measure(up,cli);out.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n');print({k:sum(c[k]['status']=='passed' for c in d['cases']) for k in ('reference','rust')});assert all(c['reference']['status']=='passed' for c in d['cases'])
