"""Verify two unchanged authored process tests on both releases, including both expected nonzero exits."""
import hashlib, json, subprocess, sys
from pathlib import Path
current=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]);previous=current.parent/'5322e00'
source=current/'verifier';old_receipts=source/'verification/quality/5322e00'
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def load(p):return json.loads(p.read_bytes())
def git(p,*args):return subprocess.check_output(['git','-C',p,*args],text=True).strip()
def rc(name):return int((current/(name+'.rc')).read_text())
manifest=load(old_receipts/'manifest.json')
old_binary,current_binary=[sha(d/'cli') for d in (previous,current)]
assert old_binary==manifest['binary_sha256'] and old_binary!=current_binary
assert git(source,'rev-parse',previous.name+'^{commit}')==manifest['product_commit']
names={'p14-pending-controls':('watch_pending/control.py','verifier_sha256','binary_sha256',('old_revision_readable_during_failed_sync','outside_alias_negative_control','new_named_node_after_outside_only_repair'),29,'ready'),
       'p16-watch-controls':('watch_batches/controls.py','control_sha256','cli_sha256',('old_reader_survives_retry','release_retries_without_periodic','unseen_repair_recovers_without_restart','sqlite_busy_retains_prior_graph'),132,'controls')}
reports={}
for name,(path,verhash,binkey,must,line,where) in names.items():
 script=source/'verification'/path; archive=old_receipts/(name+'.json');old=load(archive)
 assert manifest['receipts_sha256'][archive.name]==sha(archive)
 assert sha(script)==old[verhash]==hashlib.sha256(subprocess.check_output(['git','-C',source,'show',manifest['product_commit']+':verification/'+path])).hexdigest()
 priorpath=current/('previous-'+name+'.json');prev=load(priorpath)
 assert rc('previous-'+name)==0 and prev[binkey]==old[binkey]==old_binary and prev[verhash]==sha(script)
 assert all(prev[k] is True and old[k] is True for k in must)
 if name.startswith('p14'):assert prev['original_revision']!=prev['recovered_revision']
 else:assert prev['before_atomic_generation_sha256']!=prev['after_repair_generation_sha256']
 log=current/(name+'.log');msg=log.read_text()
 anchor=script.read_text().splitlines()[line-1].strip()
 assert rc(name)==1 and not (current/(name+'.json')).exists()
 assert f'{path}", line {line}, in {where}' in msg and anchor in msg and 'AssertionError: Error: refusing linked fixed project input' in msg
 assert 'No space left on device' not in msg and 'LLVM Profile Error' not in msg
 reports[name]={'unchanged_script':str(script.relative_to(source)),'unchanged_script_sha256':sha(script),'previous':{'exit':0,'observed':prev,'report_sha256':sha(priorpath),'published_historical_report_sha256':sha(archive)},'current':{'exit':1,'observed_error':'Error: refusing linked fixed project input','at_line':line,'at_statement':anchor,'stdout_stderr_sha256':sha(log),'positive_report_written':False}}
out.write_text(json.dumps({'current_verifier_commit':git(source,'rev-parse','HEAD'),'comparator_sha256':sha(Path(__file__)),'current_test_commit':git(current/'product','rev-parse','HEAD'),'current_binary_sha256':current_binary,'previous_commit':manifest['product_commit'],'previous_binary_sha256':old_binary,'cases':reports,'scope':'Same two native authored process tests and their genuine outcomes. Both fixtures hardlink spannercg.json before startup. This file is no longer an authorized policy input on the candidate. Their outside-only hardlink-repair expectations are not exercised and do not pass; no upstream-body credit. Supported watcher behavior is tested separately.'},indent=2)+'\n')
