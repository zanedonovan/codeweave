"""Reconcile duplicate LLVM instantiations and compare the unchanged DSL prefix by span."""
from pathlib import Path
import collections,hashlib,json,sys,subprocess
d=Path(sys.argv[1]).resolve();old=d.parent/'3ca6d50'; key='crates/indexer/src/route_candidates/rest/dsl.rs'
repo=d.parent.parent/'rust'
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def source(directory):
 return subprocess.check_output(['git','-C',repo,'show',directory.name+':'+key])
source0,source1=source(old),source(d)
assert source1.startswith(source0) and source1[len(source0):].lstrip().startswith(b'#[cfg(test)]\nmod tests')
suffix_sha=hashlib.sha256(source1[len(source0):]).hexdigest()
assert suffix_sha=='7a2dbf7ff090e2981393462fbaef27683792c3790c581765f25da9104ba0885c'  # RO-inspected test-only suffix on the frozen pair
cutoff=len(source0.splitlines())
def extract(directory):
 p=directory/'full-cov.json'; f,=[r for a in json.loads(p.read_bytes())['data'] for r in a['files'] if r['filename'].endswith('/'+key)]
 rows=collections.defaultdict(lambda:[False,False])
 for rec in f['branches']:
  span=tuple(rec[:4]);assert len(rec)>=6
  for i,val in enumerate(rec[4:6]):rows[span][i]|=val>0
 states={(s,k):v[k] for s,v in rows.items() for k in (0,1)}
 # LLVM emits duplicate physical spans from instrumented lib and test builds.
 # Never invent a denominator: exact OR must reproduce its per-file summary.
 counts=f['summary']['branches'];assert (len(states),sum(states.values()))==(counts['count'],counts['covered'])
 summ=json.loads((directory/'coverage-workspace-and-external.json').read_bytes())['per_file'][key]['branches']
 assert (len(states),sum(states.values()))==(summ['total'],summ['hit'])
 return {k:v for k,v in states.items() if k[0][2]<=cutoff},sha(p)
a,ha=extract(old);b,hb=extract(d);assert a.keys()==b.keys()
data=dict(file=key,unchanged_production_lines=cutoff,test_only_suffix_sha256=suffix_sha,production_bytes_sha256=hashlib.sha256(source0).hexdigest(),
 old_subject=old.name,new_subject=d.name,old_llvm_export_sha256=ha,current_llvm_export_sha256=hb,
 same_production_spans=True,denominator=len(a),previous_hit=sum(a.values()),current_hit=sum(b.values()),
 improved=[[list(s),'true' if k==0 else 'false'] for s,k in sorted(a) if b[s,k] and not a[s,k]],
 lost=[[list(s),'true' if k==0 else 'false'] for s,k in sorted(a) if a[s,k] and not b[s,k]],
 method='The new source is the exact previous production bytes followed only by a cfg(test) module. OR over duplicate LLVM instantiations reproduces both LLVM file summaries before filtering. The prefix retains identical branch spans, including true/false side. Test-only additions outside the prefix are not counted here or reclassified as unchanged in the whole-file comparison.')
(d/'p19-rest-production-branches.json').write_text(json.dumps(data,indent=2)+'\n')
