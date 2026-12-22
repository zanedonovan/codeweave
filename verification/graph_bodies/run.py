#!/usr/bin/env python3
"""Replay every graph.test.ts body unchanged on the original and Rust implementations."""
import argparse,hashlib,importlib.util,json,os,shutil,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
PORTABLE=HERE.parent/'portable_bodies'/'run.py'
m=importlib.util.spec_from_file_location('graph_portable',PORTABLE);base=importlib.util.module_from_spec(m);m.loader.exec_module(base)
def measure(up,exe,probe):
 pinned=base.pinned_tests(up,base.PIN,['graph']);src=pinned['graph'];cases=json.loads(subprocess.check_output(['node',HERE.parent/'file_views'/'sites.cjs',up],input=json.dumps({'graph.test.ts':src.decode()}).encode()));keys={(c['file'],c['title']):c for c in cases}
 if len(cases)!=len(keys) or len(keys)!=32 or sum(c['expect_sites']for c in cases)!=62:raise ValueError('incomplete pinned graph inventory')
 adapter=HERE/'adapter.mjs';support={'old-graph.mjs':HERE.parent/'extended_bodies'/'graph-adapter.mjs','cli-core.mjs':HERE.parent/'portable_bodies'/'adapter.mjs'}
 with tempfile.TemporaryDirectory() as w:
  w=Path(w);cli=w/'codeweave';sdk=w/'sdk';shutil.copy2(exe,cli);shutil.copy2(probe,sdk);os.environ['CODEWEAVE_GRAPH_PROBE']=str(sdk)
  opts=dict(adapter_path=adapter,support_modules=support,expected_count=32,pattern='.',require_assertions=True,alias_names=('../src/graph/traversal','../src/index'))
  ref=base.lane(w,up,cli,False,pinned,**opts);rust=base.lane(w,up,cli,True,pinned,**opts)
  if ref.keys()!=keys.keys() or rust.keys()!=keys.keys() or base.pinned_tests(up,base.PIN,['graph'])!=pinned:raise ValueError('mismatched or skipped graph cases')
  inputs=[Path(__file__),adapter,*support.values(),PORTABLE,HERE.parent/'file_views'/'sites.cjs']
  return {'upstream':base.PIN,'suite_sha256':hashlib.sha256(src).hexdigest(),'cli_sha256':base.digest(cli),'sdk_probe_sha256':base.digest(sdk),'source_sha256':{str(x.relative_to(HERE.parents[1])):base.digest(x)for x in inputs},'scope':'32 unchanged source bodies, 25 actual indexed source projects and 7 source-defined inline fixtures admitted into SQLite via Store::replace. Verification bridge merely adapts arguments/results. Both lanes require a real assertion (14 source bodies can return early). Original synthetic/shape assertions are not semantic coverage.','cases':[{**v,'fixture':'indexed-source' if v['line']<500 else 'inline-original','reference':ref[k],'rust':rust[k]}for k,v in sorted(keys.items(),key=lambda i:i[1]['line'])]}
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('cli',type=Path);p.add_argument('probe',type=Path);p.add_argument('out',type=Path);p.add_argument('--strict',action='store_true');a=p.parse_args()
 r=measure(a.upstream.resolve(),a.cli.resolve(),a.probe.resolve());a.out.write_text(json.dumps(r,indent=2,ensure_ascii=False)+'\n')
 c=r['cases'];good=lambda k:sum(x[k]['status']=='passed' for x in c);print('Reference',good('reference'),'/32; Rust',good('rust'),'/32')
 for x in c:
  if x['rust']['status']!='passed' or x['reference']['status']!='passed': print(x['line'],x['reference'],x['rust'])
 if good('reference')!=32 or a.strict and good('rust')!=32:raise SystemExit(1)
if __name__=='__main__':main()
