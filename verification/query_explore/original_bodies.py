#!/usr/bin/env python3
"""Compare 23 complete parser/distance and three spelling tests; measure original renderer separately."""
import argparse,hashlib,importlib.util,json,shutil,subprocess,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
PORTABLE=HERE.parent/'portable_bodies'/'run.py'
spec=importlib.util.spec_from_file_location('portable',PORTABLE); original=importlib.util.module_from_spec(spec);spec.loader.exec_module(original)
FILES=('search-query-parser','explore-output-budget')
PATTERN='^parseQuery |^boundedEditDistance |^normalizeQuerySpelling '
SELECT=HERE.parent/'extended_bodies'/'select.cjs'
GROUPS={'search-query-parser':['parseQuery','boundedEditDistance'],
        'explore-output-budget':['getExploreOutputBudget','spannercg_explore output respects the adaptive budget','normalizeQuerySpelling (Erlang mod:fn/arity)']}
def select(up,pinned):
 payload={f'{name}.test.ts':{'source':pinned[name].decode(),'groups':groups} for name,groups in GROUPS.items()}
 rows=json.loads(subprocess.check_output(['node',SELECT,up],input=json.dumps(payload).encode()))
 out={(r['file'],r['title']):r for r in rows}
 if len(out)!=43 or len(out)!=len(rows): raise ValueError('incomplete original AST declaration census')
 return out

def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('query_probe',type=Path);p.add_argument('output',type=Path);a=p.parse_args()
 up=a.upstream.resolve(); pinned=original.pinned_tests(up,original.PIN,FILES)
 with tempfile.TemporaryDirectory() as work:
  base=Path(work);probe=base/'probe';shutil.copy2(a.query_probe.resolve(),probe)
  ref=original.lane(base,up,probe,False,pinned,pattern='.',expected_count=43,require_assertions=True)
  port=original.lane(base,up,probe,True,pinned,pattern=PATTERN,expected_count=26,adapter_path=HERE/'adapter.mjs',alias_names=('../src/search/query-parser','../src/mcp/tools'),require_assertions=True)
  sites=select(up,pinned)
  selected={k for k in sites if k[1].startswith(('parseQuery ','boundedEditDistance ','normalizeQuerySpelling '))}
  if set(ref)!=set(sites) or set(port)!=selected or original.pinned_tests(up,original.PIN,FILES)!=pinned:raise ValueError("unexpected inputs")
  cases=[{**sites[key],'reference':ref[key],'rust':port.get(key)} for key in sorted(ref)]
  root=HERE.parents[1]
  observed={'upstream':original.PIN,'probe_binary_sha256':original.digest(probe),'total':26,'reference_passed':sum(v['status']=='passed' for k,v in ref.items() if k in selected),'native_passed':sum(v['status']=='passed' for v in port.values()),'source_sha256':{str(x.relative_to(root)):original.digest(x) for x in [HERE/'adapter.mjs',Path(__file__),PORTABLE,SELECT,root/'crates/core/src/query_syntax.rs',root/'crates/core/examples/query_syntax.rs']},'original_test_sha256':{k:hashlib.sha256(v).hexdigest() for k,v in pinned.items()},'scope':'Frozen real UTF-16/parser and explore spelling operations. 17 renderer-specific assertions run only on original; no native passes awarded. See separate six-file public MCP probe.','cases':cases}
  a.output.write_text(json.dumps(observed,ensure_ascii=False,indent=2)+'\n')
  print(f'reference: {sum(v["status"]=="passed" for v in ref.values())}/43; production Rust primitive: {sum(v["status"]=="passed" for v in port.values())}/26')
  if any(v['status']!='passed' for v in [*ref.values(),*port.values()]):raise SystemExit(1)
if __name__=='__main__':main()
