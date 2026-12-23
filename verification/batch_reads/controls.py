#!/usr/bin/env python3
"""Check local status against real publications and denied/damaged paths."""
import argparse,datetime,hashlib,json,os,subprocess,tempfile,time
from pathlib import Path
def require(ok,why):
 if not ok:raise RuntimeError(why)
def run(cli):
 with tempfile.TemporaryDirectory() as work:
    root=Path(work);db=root/'graph.db';p=root/'checkout';p.mkdir()
    def call(*args,repo=None,deny=False,archive=db):
        v=subprocess.run([cli,'--db',archive,*(['--repo',repo] if repo else []),*args],capture_output=True,timeout=10)
        if deny:require(v.returncode,'expected rejection');return
        require(not v.returncode,v.stderr.decode()[-800:]);return json.loads(v.stdout)
    a=call('status','--json');require(a['initialized'] is False and a['lastIndexed'] is None and a['indexPath']==str(db) and not db.exists(),'missing archive misleading/created')
    version=subprocess.check_output([cli,'--version']).decode().split()[-1];require(a['version']==version,'misidentified CLI')
    call('setup');empty=call('status','--json');require(empty['initialized'] and empty['lastIndexed'] is None,'empty archive')
    (p/'goal.ts').write_text('export const marker=1;\n')
    before=time.time();report=call('index',p,repo='sample');after=time.time()
    s=call('status','--json');require(s['revision']==report['revision'] and s['repo']=='sample' and s['counts']['files']==1,'incorrect snapshot')
    iso=datetime.datetime.fromisoformat(s['lastIndexed']).timestamp();require(iso==s['indexedAtUnix'] and before-1<=iso<=after,'incorrect published timestamp')
    call('status','--json',repo='missing',deny=True)
    (p/'other.ts').write_text('export const another=2;\n');call('index',p,repo='other');call('status','--json',deny=True)
    bad=root/'damaged';bad.write_bytes(b'not a SQLite archive');call('status','--json',archive=bad,deny=True);require(bad.read_bytes()==b'not a SQLite archive','damaged archive altered')
    dangling=root/'dangling';dangling.symlink_to(root/'absent');call('status','--json',archive=dangling,deny=True);require(not (root/'absent').exists(),'status followed/created missing target')
    return dict(binary_sha256=hashlib.sha256(cli.read_bytes()).hexdigest(),version=version,backend=call('archive-info')['backend'],journal=call('archive-info')['journalMode'],
                missing_creates_nothing=True,valid_empty_initialized=True,roundtripped_published_time=True,unknown_and_ambiguous_repo_refused=True,damaged_and_dangling_unchanged=True)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--cli',type=Path,required=True);p.add_argument('--out',type=Path,required=True);a=p.parse_args()
 d=run(a.cli.resolve());a.out.write_text(json.dumps(d,indent=2)+'\n');print('actual CLI status controls passed')
