#!/usr/bin/env python3
"""Authored actual Linux CLI controls, not additional upstream assertions."""
import argparse,hashlib,json,os,subprocess,sys,tempfile
from pathlib import Path
def require(ok,why):
 if not ok:raise RuntimeError(why)
def run(cli):
 if not sys.platform.startswith('linux'):raise ValueError('Linux qualification only')
 with tempfile.TemporaryDirectory() as tmp:
    t=Path(tmp);home=t/'accounts'/'demo';root=home/'src';other=t/'accounts-ordinary';out=t/'outside';db=t/'graph'
    for p in (root,other,out,home/'.ssh'/'nested',t/'relocated'/'sub'):p.mkdir(parents=True,exist_ok=True)
    env={**os.environ,'HOME':str(home)}
    def call(*args,deny=False,repo='app'):
      p=subprocess.run([cli,'--db',db,'--repo',repo,*args],env=env,capture_output=True,timeout=15)
      if deny:
        require(p.returncode and b'home' in p.stderr,'expected checkout refusal');return
      require(p.returncode==0,p.stderr.decode()[-1500:]);return json.loads(p.stdout)
    alias=t/'alias';alias.symlink_to(home/'.ssh',target_is_directory=True)
    (home/'.aws').symlink_to(t/'relocated',target_is_directory=True)
    for p in (home,home.parent,home/'.ssh'/'nested',alias,home/'.aws',t/'relocated'/'sub'):
      require(not call('check-root',p)['allowed'],'expected metadata-only refusal')
      call('index',p,deny=True);require(not db.exists(),'denial created DB')
    for p in ('/','/etc'):require('sensitive' in call('check-root',p)['reason'],'system metadata guard')
    require(all(call('check-root',p)['allowed'] for p in (root,other)),'ordinary checkout blocked')
    (other/'healthy.ts').write_text('export const sibling = 1;\n');call('index',other,repo='sibling')
    (out/'external.ts').write_text('export function outsideOnly(){return "OUTSIDE_PRIVATE_FIXTURE";}\n')
    (root/'linked').symlink_to(out,target_is_directory=True);(root/'cycle').symlink_to(root,target_is_directory=True)
    (root/'broken').symlink_to(t/'not-created')
    source=root/'api.ts';original='export function hello(){return "FIRST_SNAPSHOT";}\n';source.write_text(original)
    (root/'demo').mkdir();(root/'demo'/'Ref.ts').write_text("import {hello} from '../api'; export function use(){return hello();}\n")
    (root/'jvmTest').mkdir();(root/'jvmTest'/'Case.ts').write_text("import {hello} from '../api'; export function check(){return hello();}\n")
    r=call('index',root);rev=r['revision']
    def archived():
      result=call('node','hello','--include-code');require(len(result['nodes'])==1,'one node');return result['nodes'][0]['code']
    require(archived()['available'] is False,'unretained bytes returned')
    files=call('files','--format','flat');require(not files['truncated'] and {x['path'] for x in files['files']}=={'api.ts','demo/Ref.ts','jvmTest/Case.ts'},'unexpected paths')
    require(not call('node','outsideOnly','--include-code')['nodes'],'outside symbol')
    x=call('affected','api.ts')
    require(x['affectedTests']==['jvmTest/Case.ts'] and not x['truncated'],'missing test or demo promoted')
    r=call('sync',root,'--store-source');retained=r['revision']
    source.write_text(original.replace('FIRST_SNAPSHOT','UNPUBLISHED_EDIT'))
    body=archived();require(body['available'] and body['origin']=='indexedSnapshot' and 'FIRST_SNAPSHOT' in body['text'] and 'UNPUBLISHED_EDIT' not in body['text'],'mixed revision/live data')
    require(not call('node','does-not-exist','--include-code')['nodes'],'nonexistent node')
    r=call('sync',root,'--no-store-source');require(archived()['available'] is False,'retention revoke')
    return {'binary_sha256':hashlib.sha256(cli.read_bytes()).hexdigest(),'host':'linux','guarded_fake_home_paths':6,
       'real_system_metadata_checks':2,'attempted_real_system_scans':0,'fixture_files':sorted(x['path'] for x in files['files']),
       'affected_tests':x['affectedTests'],'unretained_revision':rev,'retained_revision':retained,'revoked_revision':r['revision'],
       'retained_origin':body['origin'],'unpublished_marker_absent':True,'revoked_source_unavailable':True}
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--cli',type=Path,required=True);p.add_argument('--out',type=Path,required=True)
 a=p.parse_args();d=run(a.cli.resolve());a.out.write_text(json.dumps(d,indent=2)+'\n');print('actual CLI controls passed')
