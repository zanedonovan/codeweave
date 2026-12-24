"""Re-use the bounded immutable native compiler harness for four Kotlin legacy guards."""
import argparse, importlib.util, io, json, os, re, subprocess, tarfile, tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
S=importlib.util.spec_from_file_location('lean_provider_harness',H.parent/'providers26/mutate.py')
M=importlib.util.module_from_spec(S);S.loader.exec_module(M)
M.PLAN=[
 ('ignore-reflected-jvm-alias','native_mobile',
  'kotlin_legacy_exports::reflected_export_names_duplicate_manifest_and_unsupported_registration_abstain',
  'native_mobile/kotlin_legacy.rs',
  'Ok(Some(alias)) if source_name != Some(alias.as_str()) => {',
  'Ok(Some(alias)) if false && source_name != Some(alias.as_str()) => {'),
 ('ignore-duplicate-manifest-keys','native_mobile',
  'kotlin_legacy_exports::reflected_export_names_duplicate_manifest_and_unsupported_registration_abstain',
  'native_mobile/kotlin_legacy.rs',
  'if !cx.kotlin_074','if !cx.forward_074'),
 ('ignore-provider-class-identity-census','native_mobile',
  'kotlin_legacy_exports::reflected_export_names_duplicate_manifest_and_unsupported_registration_abstain',
  'native_mobile/kotlin_legacy.rs',
  'if self.types.get(&(root, *provider_fqn)) != Some(&1)',
  'if false && self.types.get(&(root, *provider_fqn)) != Some(&1)'),
 ('ignore-unsupported-kotlin-factory-census','native_mobile',
  'kotlin_legacy_exports::reflected_export_names_duplicate_manifest_and_unsupported_registration_abstain',
  'native_mobile.rs',
  'u.kotlin_opaque |= kotlin_legacy::uncertain_kotlin_provider(s);',
  'u.kotlin_opaque |= false && kotlin_legacy::uncertain_kotlin_provider(s);'),
]

def check(repo,revision,target,focused_log):
 log=focused_log.read_text()
 found=re.findall(r'Running tests/native_mobile\.rs \(target/debug/build/cg-indexer/([0-9a-f]{16})/out/native_mobile-\1\)',log)
 assert len(found)==1 and 'kotlin_legacy_exports::reflected_export_names_duplicate_manifest_and_unsupported_registration_abstain ... ok' in log
 assert '11 passed; 0 failed' in log and '7 passed; 0 failed' in log
 chosen=target/'debug/build/cg-indexer'/found[0]/'fingerprint/test-integration-test-native_mobile.json'
 assert chosen.is_file()
 chosen_sha=M.ART.digest(chosen)
 initial_candidates=sorted(target.glob('debug/build/cg-indexer/*/fingerprint/test-integration-test-native_mobile.json'))
 assert chosen in initial_candidates
 # This test was genuinely rebuilt after authority changes; choose only the
 # exact terminal log executable's fingerprint, not newest/arbitrary file.
 old_single=M.ART.single
 def exact_single(values):
  seq=list(values)
  if seq and all(p.name=='test-integration-test-native_mobile.json' for p in seq):
   assert chosen in seq
   return chosen
  return old_single(seq)
 M.ART.single=exact_single

 sha=subprocess.check_output(['git','-C',repo,'rev-parse',revision+'^{commit}'],text=True).strip()
 archive=subprocess.check_output(['git','-C',repo,'archive',sha,'crates/indexer','verification/kotlin_rn28/fixture'])
 rows=[]
 with tempfile.TemporaryDirectory(prefix='rn28-mutants-')as tmp:
  w=Path(tmp);out=w/'out';out.mkdir()
  with tarfile.open(fileobj=io.BytesIO(archive))as t:t.extractall(w,filter='data')
  root=w/'crates/indexer';rlib=out/'libcg_indexer.rlib';binary=out/'subject'
  common=['rustc','--edition=2021','-C','debuginfo=0','-C','strip=symbols','--cap-lints','allow']
  env={**os.environ,'TMPDIR':str(out),'CARGO_MANIFEST_DIR':str(root)}
  for name,suite,testcase,source,before,after in M.PLAN:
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
    assert alloc<=300*1024**2,(name,alloc)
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
  exact_focused_log_sha256=M.ART.digest(focused_log),selected_test_fingerprint_sha256=chosen_sha,rejected_ambiguous_test_fingerprints_sha256=[M.ART.digest(p) for p in initial_candidates],scope='Four selected Kotlin legacy source guards, exact passing unchanged named baselines, compiled faults and actual assertion source or survival. Shared dependencies read-only; measured post-link isolated allocation only.',rows=rows)

if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('repository',type=Path);p.add_argument('revision');p.add_argument('target',type=Path);p.add_argument('output',type=Path);p.add_argument('--focused-log',required=True,type=Path);a=p.parse_args()
 res=check(a.repository.resolve(),a.revision,a.target.resolve(),a.focused_log.resolve())
 a.output.write_text(json.dumps(res,indent=2)+'\n')
