#!/usr/bin/env python3
"""Actual inert R/R6 source executions under the isolated authenticated SDK."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from fixtures import HERE,PIN,SOURCE_SHA,original,cases,sha,sha_bytes


def prepare(sdk, receipt):
    for name,p in receipt['packages'].items():
        assert sha(sdk/(name+'.deb'))==p['sha256']
    r=sdk/'root/usr/lib/R'
    packaged=sdk/'root/etc/R'
    etc=r/'etc'
    template=etc/'Renviron.ucf'
    dst=packaged/'Renviron'
    if not dst.exists():
        shutil.copyfile(template,dst)
    assert dst.is_file() and sha(dst)==sha(template)
    # Debian's maintainer scripts normally establish these config links.
    # Preserve the signed package files; rebase only their known /etc/R
    # symlinks inside this isolated extraction. Never modify host /etc.
    rebased=[]
    for p in sorted(etc.iterdir()):
        if not p.is_symlink():
            continue
        target=os.readlink(p)
        if target.startswith('/etc/R/'):
            f=packaged/Path(target).name
            assert f.is_file() and f.parent==packaged
            p.unlink()
            p.symlink_to(os.path.relpath(f,p.parent))
        assert p.resolve().is_file() and p.resolve().is_relative_to(packaged.resolve())
        rebased.append(dict(name=p.name,sha256=sha(p.resolve())))
    return r,rebased


def observe(up,sdk,receipt_path):
    receipt=json.loads(receipt_path.read_text())
    r,configuration=prepare(sdk,receipt)
    exe=r/'bin/exec/R'
    package=r/'site-library/R6'
    package_files=['DESCRIPTION','NAMESPACE','R/R6.rdb','R/R6.rdx']
    result=dict(upstream=PIN,source_sha256=SOURCE_SHA,selector_sha256=sha(HERE/'fixture.cjs'),
                generator_sha256=sha(HERE/'fixtures.py'),driver_sha256=sha(Path(__file__)),
                sdk_receipt_sha256=sha(receipt_path),runtime_sha256=sha(exe),
                libR_sha256=sha(r/'lib/libR.so'),package_sha256={f:sha(package/f)for f in package_files},
                rebased_config=configuration,case_identity={k:v for k,v in original(up).items()if k!='source'},
                observations={},system_install=False,analyzed_project_scripts_executed=False)
    c=cases(up)
    with tempfile.TemporaryDirectory() as d:
        w=Path(d)
        home=w/'home';home.mkdir()
        # Explicit environment prevents the runtime loading user/site profile,
        # external project libraries, or startup hooks.
        env=dict(HOME=str(home),PATH='/usr/bin:/bin',LANG='C.UTF-8',R_HOME=str(r),
                 LD_LIBRARY_PATH=str(r/'lib'),R_LIBS_SITE=str(r/'site-library'),
                 R_LIBS_USER=str(home),R_DEFAULT_PACKAGES='NULL',TMPDIR=str(w))
        def run(directory,code):
            driver=directory/'driver.R'
            driver.write_text(code)
            proc=subprocess.run([exe,'--vanilla','--slave','--file=driver.R'],cwd=directory,env=env,
                                text=True,capture_output=True,timeout=40)
            assert proc.returncode==0,(directory.name,proc.stderr.splitlines()[-4:])
            return proc.stdout.splitlines()
        version=run(w,'cat(R.version.string,"\\n",as.character(utils::packageVersion("R6")),"\\n",sep="")')
        assert version[0].startswith('R version 4.5.0 ') and version[1]=='2.6.1',version
        result['r_version'],result['r6_version']=version
        for name,cfg in c.items():
            f=w/name;f.mkdir()
            for path,src in cfg['files'].items():
                (f/path).write_bytes(src.encode())
            source='options(keep.source=TRUE)\n'+''.join(f'source("{p}",keep.source=TRUE)\n'for p in cfg['order'])
            if cfg['error']:
                code=source+'value<-tryCatch(use(),error=function(e)conditionMessage(e)); cat("ERROR\\t",value,"\\n",sep="")\n'
                actual=run(f,code)
                assert actual==['ERROR\t'+cfg['result']],(name,actual)
                evidence=dict(error=cfg['result'])
            else:
                code=source+'value<-use(); cat("RESULT\\t",value,"\\n",sep="")\n'
                if cfg['witness']:
                    g=cfg['generator']
                    code+=(
                        f'declared<-{g}$public_methods$log; instance<-{g}$new(); bound<-instance$log\n'
                        'a<-as.integer(attr(declared,"srcref")); b<-as.integer(attr(bound,"srcref"))\n'
                        'stopifnot(length(a)==8L,identical(a,b),identical(body(declared),body(bound)))\n'
                        'cat("CLASS\\t",class(instance)[1L],"\\n",sep="")\n'
                        'cat("DECLARED\\t",paste(a,collapse=","),"\\n",sep="")\n'
                        'cat("BOUND\\t",paste(b,collapse=","),"\\n",sep="")\n'
                        'cat("BODY_EQUAL\\t",identical(body(declared),body(bound)),"\\n",sep="")\n'
                    )
                actual=run(f,code)
                assert actual[0]=='RESULT\t'+str(cfg['result']),(name,actual)
                evidence=dict(result=cfg['result'])
                if cfg['witness']:
                    vals=dict(a.split('\t',1) for a in actual[1:])
                    assert vals['CLASS']==cfg['display'] and vals['DECLARED']==vals['BOUND'] and vals['BODY_EQUAL']=='TRUE',vals
                    evidence.update(class_display=vals['CLASS'],declared_srcref=[int(x) for x in vals['DECLARED'].split(',')],
                                    bound_srcref=[int(x) for x in vals['BOUND'].split(',')],same_method_body=True)
                    if name=='original':
                        assert evidence['declared_srcref'][:4]==[1,53,1,64]
            evidence['fixture_sha256']={p:sha(f/p)for p in cfg['files']}
            evidence['order']=cfg['order']
            result['observations'][name]=evidence
    return result


if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__)
    for k in ('upstream','sdk','sdk_receipt','output'):
        a.add_argument(k,type=Path)
    p=a.parse_args()
    d=observe(*(getattr(p,k).resolve() for k in ('upstream','sdk','sdk_receipt')))
    p.output.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n')
    print([(k,v.get('result',v.get('error')))for k,v in d['observations'].items()])
