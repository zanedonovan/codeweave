"""One actual fresh upstream build, not a stale ignored dist directory.

This receipt is scoped to the same candidate workflow attempt. It binds the
same tracked source and installed runtime before/after npm, and all built files.
Only the project-config runtime cohort consumes it; no release authorization.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import tempfile
import fresh_runtime_matrix as F

Q=F.Q
HERE=Path(__file__).resolve().parent
UP_TREE='fdcb81f8ca64be3b9e577abf024668aaa565762b'
SOURCE_SHA='5d83ff97b7d4df16ee283c29634e02d62bd163198f6744f5191dbb251bcc4d85'
DIST_SHA='05f3f6812e560eb3e78e64942ad4dc0e42c21145f16b167bb438fcef02610404'
LAUNCHER_SHA='00ba27da093ec1714182f3378382be3aafc58915104e3bf82ae5db083e69b188'
NPM_CLI_SHA='8e5f6f3429f8cdbe693cdc29904e9d5a7b127a494bd15c804bd54c7403bfcbe7'
NPM_PACKAGE_SHA='9ccd580b2dd8477093477f3be0dd5e326b3bd9b6c612463a53aed756a504d375'
DRIVERS=('quality/reference_build.py','quality/fresh_runtime_matrix.py','quality/coverage.py')


def source_inventory(up):
    Q.clean_revision(up,Q.PIN)
    Q.need(Q.git(up,'rev-parse','HEAD^{tree}').decode()==UP_TREE,'wrong upstream tree')
    files={}
    for record in Q.git(up,'ls-tree','-r','--full-tree','-z','HEAD').split(b'\0'):
        if not record:continue
        meta,path=record.split(b'\t',1);mode,kind,oid=meta.decode().split();rel=path.decode();p=up/rel
        Q.need(kind=='blob' and mode in ('100644','100755') and p.is_file() and not p.is_symlink() and p.resolve()==p and p.stat().st_nlink==1,'unsafe tracked upstream member')
        Q.need(bool(p.stat().st_mode & stat.S_IXUSR)==(mode=='100755'),'changed upstream executable bit')
        raw=p.read_bytes();git_blob=hashlib.sha1(b'blob '+str(len(raw)).encode()+b'\0'+raw).hexdigest()
        Q.need(git_blob==oid,'upstream tracked byte drift')
        files[rel]={'git_blob':oid,'bytes':len(raw),'sha256':Q.sha(raw)}
    Q.need(len(files)==652 and Q.sha(F.canonical(files))==SOURCE_SHA,'changed entire upstream source manifest')
    # git diff alone misses ignored inputs consumed by tsc. Inspect source tree
    # independently, including ignored entries, without following symlinks.
    for name in ('src','__tests__'):
        root=up/name;Q.need(root.is_dir() and not root.is_symlink(),'unsafe build input directory')
        found=set()
        for p in root.rglob('*'):
            Q.need(not p.is_symlink(),'symlink in upstream build input')
            if p.is_dir():continue
            Q.need(p.is_file() and stat.S_ISREG(p.lstat().st_mode),'nonregular upstream build input')
            found.add(p.relative_to(up).as_posix())
        Q.need(found=={f for f in files if f.startswith(name+'/')},'untracked or missing upstream build input')
    # npm may otherwise discover project-local configuration absent from the source pin.
    Q.need(not (up/'.npmrc').exists() and not (up/'.npmrc').is_symlink(),'unexpected upstream npm config')
    return files


def regular_tree(root):
    Q.need(root.is_dir() and not root.is_symlink(),'missing or linked regular tree')
    files={};dirs=set()
    for p in sorted(root.rglob('*')):
        Q.need(not p.is_symlink(),'linked tree member')
        if p.is_dir():dirs.add(p.relative_to(root).as_posix());continue
        st=p.lstat();Q.need(stat.S_ISREG(st.st_mode) and st.st_nlink==1,'nonregular or linked tree member')
        files[p.relative_to(root).as_posix()]={'bytes':st.st_size,'sha256':Q.digest(p),'mode':stat.S_IMODE(st.st_mode)}
    Q.need(dirs=={parent.as_posix() for f in files for parent in Path(f).parents if parent!=Path('.')},'unexpected empty or unrecorded tree directory')
    return files


def dist_inventory(up):
    files=regular_tree(up/'dist')
    Q.need(len(files)==896 and Q.sha(F.canonical(files))==DIST_SHA and files['bin/codegraph.js']['sha256']==LAUNCHER_SHA and files['bin/codegraph.js']['mode']==0o755,'unreviewed complete dist bytes/modes')
    return files


def tool_info(node):
    Q.need(Q.digest(node)==F.NODE_SHA,'wrong reference Node')
    npm_link=node.parent/'npm';npm=npm_link.resolve(strict=True)
    Q.need(npm==node.parent.parent/'lib/node_modules/npm/bin/npm-cli.js' and Q.digest(npm)==NPM_CLI_SHA,'wrong npm executable')
    files=regular_tree(npm.parent.parent)
    Q.need(len(files)==1927 and Q.sha(F.canonical(files))==NPM_PACKAGE_SHA,'unreviewed complete npm installation')
    return npm


def stamp_valid(stamp):
    Q.need(set(stamp)=={'repository','commit','upstream','run_id','run_attempt'} and stamp['repository']=='zanedonovan/codeweave' and stamp['upstream']==Q.PIN and re.fullmatch(r'[0-9a-f]{40}',stamp['commit']) and all(re.fullmatch(r'[1-9][0-9]*',stamp[x]) for x in ('run_id','run_attempt')),'invalid build candidate stamp')
    Q.clean_revision(Q.ROOT,stamp['commit'])
    return {f:F.checked_blob(Q.ROOT,'verification/'+f,stamp['commit']) for f in DRIVERS}


def inputs(up,node,stamp):
    npm=tool_info(node);drivers=stamp_valid(stamp)
    return dict(upstream=[Q.PIN,UP_TREE],source_files=source_inventory(up),dependencies=F.dependency_inventory(up/'node_modules'),node_sha256=F.NODE_SHA,npm_cli_sha256=NPM_CLI_SHA,npm_package_sha256=NPM_PACKAGE_SHA,npm_path=str(npm),drivers=drivers)


def build_env(node,work):
    home=work/'home';temp=work/'temp'
    return {'HOME':str(home),'TMPDIR':str(temp),'PATH':str(node.parent)+':/usr/bin:/bin','LANG':'C.UTF-8','LC_ALL':'C.UTF-8','TZ':'UTC',
            'npm_config_offline':'true','npm_config_audit':'false','npm_config_fund':'false','npm_config_update_notifier':'false',
            'npm_config_userconfig':str(home/'user.npmrc'),'npm_config_globalconfig':str(home/'global.npmrc'),
            'DO_NOT_TRACK':'1','SPANNERCG_NO_UPDATE_CHECK':'1'}


def validate(receipt,up,node,stamp):
    Q.need(receipt is not None and receipt['status']=='complete' and receipt['stamp']==stamp and receipt['initial_dist_absent'] is True,'missing or stale reference build')
    Q.need(receipt['cwd']==str(up),'wrong upstream build cwd')
    current=inputs(up,node,stamp)
    Q.need(receipt['input_before']==receipt['input_after']==current,'reference build inputs drifted')
    Q.need(receipt['argv']==[str(node),current['npm_path'],'run','build'],'wrong actual reference build command')
    home=Path(receipt['environment']['HOME']);Q.need(home.is_absolute() and home.name=='home' and '..' not in home.parts and receipt['environment']==build_env(node,home.parent),'wrong actual reference build environment')
    result=receipt['ownership'];Q.need(result['actual_rc']==0 and result['ownership_verified'] is True and result['timed_out'] is False and result['owned_drain'] is True and result['adopted']==[],'reference build not owner-qualified')
    leader=result['leader_identity'];Q.need(set(leader)=={'pid','start_ticks','parent_pid'} and all(type(v) is int and v>0 for v in leader.values()) and leader['pid']!=leader['parent_pid'],'invalid actual build leader identity')
    Q.need(set(receipt['raw'])=={'stdout','stderr'},'incomplete build logs')
    for raw in receipt['raw'].values():F.unblob(raw)
    Q.need(receipt['dist_files']==dist_inventory(up),'reference dist changed after build')
    return Q.sha(F.canonical(receipt))


def measure(up,stamp,work):
    """Existing one upstream build; output retained outside the checkout."""
    receipt={'status':'rejected','stamp':stamp,'cwd':str(up),'raw':{}}
    out,err=work/'build.stdout',work/'build.stderr'
    try:
        node=Path(shutil.which('node')).resolve(strict=True)
        owned=F.load('reference_build_guard',HERE/'coverage.py');owned.enter_subreaper()
        Q.need(not (up/'dist').exists() and not (up/'dist').is_symlink(),'dist already exists before build')
        receipt['initial_dist_absent']=True;receipt['input_before']=inputs(up,node,stamp)
        argv=[str(node),receipt['input_before']['npm_path'],'run','build'];receipt['argv']=argv
        home=work/'home';temp=work/'temp';home.mkdir();temp.mkdir()
        env=build_env(node,work);receipt['environment']=env
        receipt['ownership']=owned.bounded_control(argv,up,env,out,err,420)
        receipt['input_after']=inputs(up,node,stamp);receipt['dist_files']=dist_inventory(up)
        owned.require_childless()
        receipt['status']='complete'
    except (ValueError,TypeError,KeyError,OSError,RuntimeError,subprocess.SubprocessError) as error:
        receipt['error']=str(error)
    finally:
        for name,path in [('stdout',out),('stderr',err)]:
            if path.is_file():
                try:receipt['raw'][name]=F.blob(path)
                except (ValueError,OSError) as error:receipt['error']=str(error);receipt['status']='rejected'
    if receipt['status']=='complete':
        try:validate(receipt,up,node,stamp)
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,subprocess.SubprocessError) as error:receipt['status']='rejected';receipt['error']=str(error)
    return receipt


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for k in ('upstream','out'):p.add_argument('--'+k,type=Path,required=True)
    for k in ('commit','run-id','attempt'):p.add_argument('--'+k,required=True)
    a=p.parse_args();stamp={'repository':'zanedonovan/codeweave','commit':a.commit,'upstream':Q.PIN,'run_id':a.run_id,'run_attempt':a.attempt}
    Q.need(not a.out.exists(),'reference build receipt already exists')
    with tempfile.TemporaryDirectory() as work:receipt=measure(a.upstream.resolve(strict=True),stamp,Path(work))
    with a.out.open('x') as out:json.dump(receipt,out,ensure_ascii=False,indent=2)
    print(receipt['status'],receipt.get('error',''))
    return int(receipt['status']!='complete')

if __name__=='__main__':raise SystemExit(main())
