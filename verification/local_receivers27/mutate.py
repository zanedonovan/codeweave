"""Re-use the bounded immutable native compiler harness for three local-receiver faults."""
import argparse, importlib.util, io, json, os, re, subprocess, tarfile, tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
S=importlib.util.spec_from_file_location('lean_provider_harness',H.parent/'providers26/mutate.py')
M=importlib.util.module_from_spec(S);S.loader.exec_module(M)
M.PLAN=[
 ('ruby-ignore-global-mutation-veto','nominal_chains',
  'ruby_dart_local::ruby_visible_mutation_constructor_and_binding_withhold_then_restore',
  'nominal_chains.rs',
  '&& !(self.ruby_opaque && e.metadata["language"] == "ruby")',
  '&& !(false && self.ruby_opaque && e.metadata["language"] == "ruby")'),
 ('dart-ignore-local-receiver-identity','nominal_chains',
  'ruby_dart_local::dart_nullable_dynamic_rebound_or_unproved_constructor_withhold_then_restore',
  'nominal_chains/dart.rs',
  'if receiver != local || types.get(ty)?.get(member)?.as_str() != result',
  'if false && receiver != local || types.get(ty)?.get(member)?.as_str() != result'),
 ('dart-ignore-fresh-constructor-arity','nominal_chains',
  'ruby_dart_local::dart_nullable_dynamic_rebound_or_unproved_constructor_withhold_then_restore',
  'nominal_chains/dart.rs',
  'let (at, params) = args(*ctor, s)?;\n    if !params.is_empty()',
  'let (at, params) = args(*ctor, s)?;\n    if false && !params.is_empty()'),
]
DIAGNOSTIC=[
 ('dart-ignore-return-signature-compatibility','nominal_chains',
  'ruby_dart_local::dart_nullable_dynamic_rebound_or_unproved_constructor_withhold_then_restore',
  'nominal_chains/dart.rs',
  'types.get(ty)?.get(member)?.as_str() != result',
  'types.get(ty)?.get(member)?.as_str() != types.get(ty)?.get(member)?.as_str()'),
]

def check(repo,revision,target,diagnostic=False):
 sha=subprocess.check_output(['git','-C',repo,'rev-parse',revision+'^{commit}'],text=True).strip()
 archive=subprocess.check_output(['git','-C',repo,'archive',sha,'crates/indexer'])
 rows=[]
 with tempfile.TemporaryDirectory(prefix='receiver27-mutants-')as tmp:
  w=Path(tmp);out=w/'out';out.mkdir()
  with tarfile.open(fileobj=io.BytesIO(archive))as t:t.extractall(w,filter='data')
  root=w/'crates/indexer';rlib=out/'libcg_indexer.rlib';binary=out/'subject'
  common=['rustc','--edition=2021','-C','debuginfo=0','-C','strip=symbols','--cap-lints','allow']
  env={**os.environ,'TMPDIR':str(out),'CARGO_MANIFEST_DIR':str(root)}
  for name,suite,testcase,source,before,after in (DIAGNOSTIC if diagnostic else M.PLAN):
   deps,idx,testdeps,base=M.ART.metadata(target,suite)
   path=root/'src'/source;original=path.read_text();assert original.count(before)==1,(name,'source anchor')
   testfile=root/'tests'/(suite+'.rs');testlines=testfile.read_text().splitlines()
   for mutant in (False,True):
    if mutant:path.write_text(original.replace(before,after))
    for flags in [
     ['--crate-type=rlib','--crate-name','cg_indexer','src/lib.rs','-o',rlib,*idx],
     ['--test','tests/'+suite+'.rs','-o',binary,*testdeps(rlib)]
    ]:subprocess.run([*common,*deps,*flags],cwd=root,env=env,check=True)
    r=subprocess.run([binary,testcase,'--exact','--test-threads=1'],cwd=root,env=env,capture_output=True,text=True,timeout=60)
    alloc=sum(p.stat().st_blocks*512 for p in w.rglob('*')if p.is_file())
    assert alloc<=250*1024**2,(name,alloc)
    failed=re.findall(r'^test (\S+) \.\.\. FAILED$',r.stdout,re.M);assertion=None
    if r.returncode==0:
     assert not failed and '1 passed; 0 failed' in r.stdout,(name,r.stdout)
     label='survived' if mutant else 'passed'
    else:
     assert mutant and r.returncode==101 and failed==[testcase],(name,r.stdout[-2400:],r.stderr[-1200:])
     hit=re.search(r'panicked at tests/'+re.escape(suite)+r'\.rs:(\d+):(\d+):',r.stdout)
     assert hit,(name,'no exact integration test panic source',r.stdout)
     line=int(hit[1]);assert 1<=line<=len(testlines)
     # assert!(condition, "{custom}") need not contain the words "assertion failed".
     # Count only a genuine panic at the unchanged integration test's assertion,
     # never a compile failure, unrelated panic, timeout or transport failure.
     assert 'assert' in testlines[line-1],(name,line,testlines[line-1],r.stdout)
     assertion=dict(line=line,column=int(hit[2]),source=testlines[line-1].strip(),stdout=r.stdout[-2400:])
     label='killed_expected_assertion'
    rows.append(dict(name=name,mutation=mutant,suite=suite,test=testcase,result=label,compiled=True,failed=failed,
      binary_sha256=M.ART.digest(binary),dependency_indexer_rlib_sha256=base,measured_private_bytes=alloc,assertion=assertion))
    print(name,label,flush=True)
    rlib.unlink();binary.unlink()
    if mutant:path.write_text(original)
 return dict(subject=sha,verification_sha256=M.ART.digest(Path(__file__)),dependency_locator_sha256=M.ART.digest(M.COMMON),
  scope=('Separate diagnostic return-signature fault, not part of selected score.' if diagnostic else 'Three selected local-receiver guard faults, exact passing unchanged named baselines, compiled faults and actual assertion source or survival.')+' Shared dependencies read-only; measured post-link isolated allocation, not peak linker usage.',rows=rows)

if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('repository',type=Path);p.add_argument('revision');p.add_argument('target',type=Path);p.add_argument('output',type=Path);p.add_argument('--diagnostic-return',action='store_true');a=p.parse_args()
 res=check(a.repository.resolve(),a.revision,a.target.resolve(),a.diagnostic_return)
 a.output.write_text(json.dumps(res,indent=2)+'\n')
