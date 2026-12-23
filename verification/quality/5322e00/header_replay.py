"""A historical authored refusal became obsolete. Preserve its actual failure and independently test supported behavior."""
import argparse,hashlib,json,os,re,subprocess,sys
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('old_directory',type=Path);p.add_argument('current_directory',type=Path);p.add_argument('out',type=Path);a=p.parse_args()
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
old=a.old_directory.resolve();new=a.current_directory.resolve();script=old/'product/verification/native_dialects/controls.py';assert sha(script)=='06d0a7bcc7c1bd5f11f727d5d18ab75cac77ff48835c1fb7b57b79a8f6af08e2';summaries=[]
for d,name in [(old,'previous'),(new,'candidate')]:
 b=d/'cli';dest=new/'temp'/('old-header-'+name+'.json');env=dict(os.environ)
 if d==old:env['LLVM_PROFILE_FILE']='/dev/null'
 run=subprocess.run([sys.executable,'-B',script,b,dest],env=env,capture_output=True,timeout=140,text=True)
 out={'subject':subprocess.check_output(['git','-C',d/'product','rev-parse','HEAD'],text=True).strip(),'binary_sha256':sha(b),'exit':run.returncode}
 if d==old:
  assert run.returncode==0 and sha(b)==json.loads((new.parent.parent/'rust/verification/quality/14659ce/manifest.json').read_bytes())['binary_sha256']
  out['report']=json.loads(dest.read_bytes())
 else:
  line=script.read_text().splitlines()[47].strip()
  assert run.returncode==1 and ', line 48, in run' in run.stderr and line in run.stderr and run.stderr.rstrip().endswith('AssertionError') and not dest.exists(),run.stderr
  out.update(failed_line=48,failed_assertion=line)
 summaries.append(out)
a.out.write_text(json.dumps({'unchanged_script_sha256':sha(script),'previous':summaries[0],'current':summaries[1],'scope':'Same historical authored test. It required refusal on a compiler-valid C++ header. The unchanged script fails at exactly that requirement on the candidate. A separate controlled positive and missing-declaration negative are recorded in p17-declarations-control.json; not an original-body pass or a general header guarantee.'},indent=2)+'\n')
