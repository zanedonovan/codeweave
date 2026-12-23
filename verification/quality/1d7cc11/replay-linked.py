"""Independent terminal replay of already built test executables. Not a new cargo compile/coverage claim."""
import hashlib,json,os,re,shutil,subprocess,sys
from pathlib import Path
d=Path(sys.argv[1]).resolve();s=d/'product';o=d/'replay-linked';assert not o.exists();o.mkdir()
h=lambda p: hashlib.file_digest(open(p,'rb'),'sha256').hexdigest()
raw=(d/'build.jsonl').read_text();data=[json.loads(l)for l in raw.splitlines()if l.startswith('{')]
targets=[x for x in data if x.get('reason')=='compiler-artifact' and x.get('profile',{}).get('test') and x.get('executable')]
assert len(targets)==77 and len({x['executable']for x in targets})==77 and sum(x.get('reason')=='build-finished' and x.get('success') is True for x in data)==1
pattern=r'^test result: (ok|FAILED)\. ([0-9]+) passed; ([0-9]+) failed; ([0-9]+) ignored;'
previous=re.findall(pattern,raw,re.M)
rows=[]
for i,x in enumerate(targets):
 p=Path(x['executable']);manifest=Path(x['manifest_path']);base=manifest.parent;assert base.is_relative_to(s) and p.is_relative_to(d/'cov') and p.is_file()
 n=x['target']['name'];f=o/(str(i)+'-'+n+'.log')
 env=dict(os.environ,LLVM_PROFILE_FILE=os.devnull,CARGO_MANIFEST_DIR=str(base),CARGO_MANIFEST_PATH=str(manifest),CARGO_TARGET_DIR=str(d/'cov'),TMPDIR=str(d/'temp'))
 free=shutil.disk_usage(d).free;assert free>650_000_000,('insufficient headroom',free)
 with f.open('wb')as out:r=subprocess.run([p],cwd=base,env=env,stdout=out,stderr=subprocess.STDOUT,timeout=420)
 text=f.read_text(errors='replace');assert len(z:=re.findall(pattern,text,re.M))==1,(n,r.returncode,text[-500:]);status,ok,no,ign=z[0];assert (r.returncode==0)==(status=='ok')
 claim=[t for t in re.findall(r'^test (\S+) \.\.\. FAILED$',text,re.M)]
 assert len(claim)==int(no) and not re.search('No space left on device|Error: database or disk is full|LLVM Profile Error:',text),(n,claim)
 rows.append(dict(package=base.name,target=n,source=str(manifest.relative_to(s)),executable_sha256=h(p),output_sha256=h(f),exit=r.returncode,passed=int(ok),failed=int(no),ignored=int(ign),failing_tests=claim,free_bytes_before=free))
 (o/'progress.json').write_text(json.dumps(rows,indent=2)+'\n')
 print(n,z[0],flush=True)
assert sum(int(t[1])+int(t[2])+int(t[3])for t in previous)==sum(t['passed']+t['failed']+t['ignored']for t in rows)
report=dict(subject=subprocess.check_output(['git','-C',s,'rev-parse','HEAD'],text=True).strip(),cargo_first_attempt={'suites_including_doctests':len(previous),'passed':sum(int(t[1]) for t in previous),'failed':sum(int(t[2])for t in previous),'ignored':sum(int(t[3])for t in previous),'stdout_sha256':h(d/'build.jsonl'),'stderr_sha256':h(d/'build.log'),'coverage_accepted':False,'reason':'Storage exhausted during fixture and profraw writes; merge refused.'},replay={'native_targets':len(rows),'passed':sum(t['passed']for t in rows),'failed':sum(t['failed'] for t in rows),'ignored':sum(t['ignored']for t in rows),'profiles':'disabled; this is a functional replay of exact linked tests only','failing':[t for t in rows if t['failed']],'tests':rows},scope='Single Linux host. The five doc suites contained zero tests in the original Cargo invocation and were not claimed as new executions by the linked-binary replay. No upstream case counted or accepted coverage.')
(o/'report.json').write_text(json.dumps(report,indent=2)+'\n')
