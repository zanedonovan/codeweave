"""Optional current Linux archive interface diagnostic; never modifies raw/v1 gates."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys
import time
import tomllib

import coverage as C
import evaluate_source_truth_v2 as V
import fresh_runtime_matrix as F
import interface_truth_v2 as I
import library_probe as L
import observe_source_truth_v2 as O
import reduce_source_truth_v2 as D
import reference_build as R
import source_truth as S
import whole_body as Q
from source_truth_v2 import interface_plan

Q.need(Path(C.__file__).resolve()==Q.HERE/'coverage.py','wrong process guard module')
SCOPE='linux-reference-interface-diagnostic-only'
ROLE='candidate-interface-sdk-probe'
EXAMPLE='graph_query_probe'
SOURCE='crates/core/examples/graph_query_probe.rs'
PATHS=('Cargo.toml','Cargo.lock','crates','crates/core')
JSON_LIMIT=16*1024*1024
TOTAL_LIMIT=128*1024*1024
PROBE_LIMIT=L.PROBE_LIMIT
CHILD_COUNT_MAX=128
WRAPPER=Q.HERE/'bounded_exec.py'
SELECTOR=Q.HERE/'original_fixtures.cjs'
RUSTC_ID_SHA='fe42589528a60ccc76afa988855ba06100ffea2da4b0ca92661d100f42268b1d'
TOOL_HASHES={'rustc':'4b5fa0c9e8728ad557ac46724cfeee63b8e5849dd3c3e93f9f21ff32967730df','cargo':'f5feea24962b670205ff7e8d9d465e4a2444f8e5b741beb063d3060d09c40f7f'}

def read_json(p,limit=JSON_LIMIT):
    return L.unique_json(L.read_bytes(p,limit))

def atomic_json(path,value):
    temp=path.with_name(path.name+'.tmp')
    with temp.open('x') as stream:json.dump(value,stream,sort_keys=True);stream.write('\n')
    os.replace(temp,path)

def source_objects(commit):
    Q.clean_revision(Q.ROOT,commit)
    for flags in (('--others','--exclude-standard'),('--others','--ignored','--exclude-standard')):
        Q.need(not Q.git(Q.ROOT,'ls-files',*flags,'--',*PATHS,'.cargo'),'untracked build input')
    Q.need(not Q.git(Q.ROOT,'ls-files','--','.cargo'),'unreviewed Cargo config')
    return {p:Q.git(Q.ROOT,'rev-parse',commit+':'+p).decode() for p in PATHS}

def cargo_record(raw,root,exe):
    root,exe=map(L.canonical_absolute,(str(root),str(exe)))
    Q.need(exe.parts[-3:]==('release','examples',EXAMPLE),'wrong probe path')
    rows=[L.unique_json(line) for line in raw.splitlines() if line.strip()]
    Q.need(rows and rows[-1]=={'reason':'build-finished','success':True},'probe build not successful')
    hits=[r for r in rows if r.get('reason')=='compiler-artifact' and r.get('target',{}).get('name')==EXAMPLE]
    Q.need(len(hits)==1,'missing or repeated probe artifact')
    r=hits[0];target=r['target'];profile=r['profile']
    Q.need(target['kind']==['example'] and target['crate_types']==['bin'] and str(profile['opt_level'])=='3' and profile['test'] is False,'wrong role/profile')
    Q.need(L.canonical_absolute(target['src_path'])==root/SOURCE and L.canonical_absolute(r['manifest_path'])==root/'crates/core/Cargo.toml' and L.canonical_absolute(r['executable'])==exe,'wrong probe source/output')
    package=tomllib.loads((Q.ROOT/'crates/core/Cargo.toml').read_text())['package']
    ident=f"path+{(root/'crates/core').as_uri()}#{package['name']}@{package['version']}"
    Q.need(r['features']==['verification-probes'] and r['package_id']==ident,'wrong probe feature/package closure')
    return {k:r[k] for k in ('package_id','target','profile','features','manifest_path','executable')}

def copy_probe(source,dest,expected):
    Q.need(source==expected and source.resolve(strict=True)==source and source.parts[-3:]==('release','examples',EXAMPLE),'noncanonical probe output')
    identity=lambda x:(x.st_dev,x.st_ino,x.st_size,x.st_mtime_ns,x.st_ctime_ns,x.st_nlink)
    before=source.lstat()
    Q.need(stat.S_ISREG(before.st_mode) and before.st_nlink>=1 and 0<before.st_size<=PROBE_LIMIT,'unsafe producer probe')
    h=hashlib.sha256()
    with os.fdopen(os.open(source,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK),'rb') as stream,dest.open('xb') as out:
        Q.need(identity(os.fstat(stream.fileno()))==identity(before),'probe changed before read')
        for chunk in iter(lambda:stream.read(1024*1024),b''):h.update(chunk);out.write(chunk)
        Q.need(identity(os.fstat(stream.fileno()))==identity(source.lstat())==identity(before),'producer changed during read')
    dest.chmod(0o700)
    Q.need(h.hexdigest()==L.held_digest(dest,PROBE_LIMIT),'probe transfer hash mismatch')
    return h.hexdigest()

def distinct_probe(digest,member):
    Q.need(digest!=member['member_sha256'],'SDK role substituted for archive member')

def legacy_fence(folder,member,stamp,archive,cli):
    names=('candidate.commit','candidate-digests.txt','linux-qa.SHA256SUMS','linux-qa-producer.json','raw-exit-code','legacy-exit-code',
      *('measurements/'+n for n in ('manifest.json',*V.SETS)),
      *('source-truth/'+n for n in ('decision.json','static.json','public-cli.json','additional-source-controls.json','navigation-controls.json')))
    Q.need(L.read_bytes(folder/'candidate.commit',128)==(stamp['commit']+'\n').encode(),'legacy commit drift')
    for f in ('raw-exit-code','legacy-exit-code'):Q.need(L.read_bytes(folder/f,64)==b'1\n','required red raw/legacy exit not observed')
    wanted=f"{member['archive_sha256']}  {archive}\n{member['member_sha256']}  {cli}\n".encode()
    Q.need(L.read_bytes(folder/'candidate-digests.txt',2048)==wanted,'legacy executable/archive hash binding changed')
    Q.need(read_json(folder/'measurements/manifest.json')=={'binary_sha256':member['member_sha256'],'reference':Q.PIN},'legacy raw subject mismatch')
    Q.need(L.held_digest(folder/'linux-qa.SHA256SUMS',L.META_LIMIT)==member['checksum_manifest_sha256'] and L.held_digest(folder/'linux-qa-producer.json',L.META_LIMIT)==member['producer_stamp_sha256'],'legacy archive stamp mismatch')
    d=read_json(folder/'source-truth/decision.json');raw={name:read_json(folder/'measurements'/name) for name in V.SETS}
    historical={name:read_json(Q.HERE/'b9ab135'/name) for name in V.SETS}
    static,public,semantic,navigation=(read_json(folder/'source-truth'/n) for n in ('static.json','public-cli.json','additional-source-controls.json','navigation-controls.json'))
    recomputed=S.evaluate(raw,historical,static,public,member['member_sha256'],semantic,navigation)
    Q.need(F.canonical(recomputed)==F.canonical(d) and d['source_truth_pass'] is False and d['raw_inclusion_pass'] is False,'legacy disposition/subject mismatch')
    plan=interface_plan();r=V.locate(raw[plan['bundle']]['cases'],plan['suite'],plan['test'])
    Q.need(F.canonical(r['files'])==F.canonical(plan['inputs']) and r['port']=='indexed' and r['reference']=='indexed','interface raw fixture publication mismatch')
    cases=[x for x in semantic['cases'] if x['id']==plan['id']]
    Q.need(len(cases)==1,'interface legacy case multiplicity')
    return {p:L.held_digest(folder/p,JSON_LIMIT) for p in names},{name:r[name] for name in plan['reference_domains']},cases[0]

def reference_fence(up,node,commit):
    drivers=['verification/quality/hosted_interface_diagnostic.py','verification/quality/bounded_exec.py',
       'verification/quality/original_fixtures.cjs','verification/quality/coverage.py','verification/quality/whole_body.py','verification/quality/reference_build.py',
       'verification/quality/fresh_runtime_matrix.py','verification/quality/library_probe.py','packaging/linux_qa_attempt.py',
       'packaging/release.py','verification/quality/reduce_source_truth_v2.py',
       *(p.relative_to(Q.ROOT).as_posix() for p in D.evaluator_paths().values())]
    return dict(drivers={p:F.checked_blob(Q.ROOT,p,commit) for p in sorted(set(drivers))},node=F.check_node_runtime(node),
      source_sha256=Q.sha(F.canonical(R.source_inventory(up))),dist_sha256=Q.sha(F.canonical(R.dist_inventory(up))),
      dependencies=F.dependency_inventory(up/'node_modules'),scope='pinned post-build reference bytes; not a fresh-build receipt')

class Owned:
    def __init__(self,out):
        self.out=out;self.rows=[];self.actual=[];self.total=0;self.deadline=time.monotonic()+1800
        self.python=Path(sys.executable).resolve(strict=True)
    def run(self,argv,cwd,env,stdin=None,timeout=60,role='observer',limit=JSON_LIMIT):
        Q.need(len(self.rows)<CHILD_COUNT_MAX and self.total<TOTAL_LIMIT and time.monotonic()<self.deadline,'diagnostic budget exhausted')
        args=list(map(str,argv));exe=Path(args[0]);Q.need(exe.is_absolute() and exe.resolve(strict=True)==exe,'child executable not canonical')
        n=len(self.rows)+1;base=self.out/f'{n:03}';input_path=None;input_hash=None
        if stdin is not None:
            Q.need(isinstance(stdin,bytes) and len(stdin)<=2*1024*1024,'child input bound')
            input_path=base.with_suffix('.stdin')
            with input_path.open('xb') as stream:stream.write(stdin)
            input_hash=L.held_digest(input_path,2*1024*1024)
        cmd=[str(self.python),'-I','-S',str(WRAPPER),str(limit),str(input_path) if input_path else '-','--',*args]
        stdout,stderr=base.with_suffix('.stdout'),base.with_suffix('.stderr')
        record=C.bounded_control(cmd,cwd,env,stdout,stderr,min(timeout,max(1,int(self.deadline-time.monotonic()))))
        sizes=[p.stat().st_size for p in (stdout,stderr)]
        row=dict(role=role,argv=args,executed_argv=cmd,cwd=str(cwd),stdin_sha256=input_hash,ownership=record,stdout_bytes=sizes[0],stderr_bytes=sizes[1])
        self.rows.append(row);self.total+=sum(sizes)
        if max(sizes)>JSON_LIMIT or self.total>TOTAL_LIMIT:
            atomic_json(self.out/'children.json',self.rows)
            raise ValueError('diagnostic output bound')
        stdout_hash,body=L.held_output_log(stdout,JSON_LIMIT,sizes[0],retain=True)
        stderr_hash,_=L.held_output_log(stderr,JSON_LIMIT,sizes[1])
        row.update(stdout_sha256=stdout_hash,stderr_sha256=stderr_hash)
        atomic_json(self.out/'children.json',self.rows)
        Q.need(record['actual_rc']==0 and not record['timed_out'] and record['ownership_verified'] and record['owned_drain'] and not record['adopted'],'owned diagnostic command rejected')
        if input_path:Q.need(L.held_digest(input_path,2*1024*1024)==input_hash,'child stdin changed')
        if role in ('cli','sdk'):
            item=L.unique_json(body);self.actual.append((n,args,item))
        return body

def invoke_observer(owned,cli,graph,up,node,work):
    git=Path('/usr/bin/git').resolve(strict=True)
    def local(value,cwd):
        p=Path(value);return p.is_absolute() and p.resolve()==p and p.is_relative_to(cwd) and p!=cwd
    def invoke(argv,cwd,env,stdin):
        cwd=Path(cwd);Q.need(cwd.is_absolute() and cwd.resolve()==cwd and cwd.is_relative_to(work) and cwd!=work,'outside owned observer cwd')
        expected={'PATH':'/usr/bin:/bin','HOME':str(cwd/'home'),'XDG_CONFIG_HOME':str(cwd/'home'),'NO_COLOR':'1','LLVM_PROFILE_FILE':'/dev/null','SPANNERCG_NO_UPDATE_CHECK':'1','DO_NOT_TRACK':'1','SPANNERCG_NO_WATCHDOG':'1','SPANNERCG_NO_DAEMON':'1','SPANNERCG_KERNEL':'0','SPANNERCG_NO_WATCH':'1','SPANNERCG_WORKERS':'1'}
        Q.need(env==expected,'observer environment changed')
        owner=argv[0]
        if owner=='git':
            Q.need(stdin is None and argv[1:3]==['-C',str(up)] and argv[3:] in (['rev-parse','HEAD'],['diff','--quiet','HEAD','--']),'unreviewed Git observer')
            return owned.run([str(git),*argv[1:]],cwd,env,role='reference-git')
        if owner==str(node):
            Q.need(stdin is None and argv==[str(node),str(SELECTOR),str(up),'--framework-integration'],'unreviewed selector')
            return owned.run(argv,cwd,env,role='selector')
        if owner==str(cli):
            Q.need(stdin is None and len(argv)>=8 and argv[1]=='--db' and local(argv[2],cwd) and argv[3:6]==['--repo','controlled','--json'],'unreviewed CLI prefix')
            op=argv[6];args=argv[7:]
            if op in ('index','sync'):Q.need(args==[str(cwd/'src')],'unreviewed source root')
            elif op in ('callees','callers','impact'):
                Q.need(len(args)==3 and args[0] and args[1:]==(['--depth','1'] if op=='impact' else ['--limit','64']),'unreviewed graph request')
            else:raise ValueError('unreviewed CLI operation')
            return owned.run(argv,cwd,env,role='cli')
        if owner==str(graph):
            Q.need(len(argv)==4 and argv[1]=='callGraph' and local(argv[2],cwd) and argv[3]=='controlled' and isinstance(stdin,bytes),'unreviewed SDK call')
            request=L.unique_json(stdin);Q.need(set(request)=={'id','depth'} and isinstance(request['id'],str) and request['id'] and type(request['depth']) is int and request['depth']==1,'unreviewed SDK request')
            body=owned.run(argv,cwd,env,stdin,role='sdk')
            Q.need(L.unique_json(body)['result']['roots']==[request['id']],'actual SDK root mismatch')
            return body
        raise ValueError('unbridged observer executable')
    return invoke

def held_archive_fence(archive,manifest,producer,cli,member):
    Q.need(L.held_digest(archive,PROBE_LIMIT)==member['archive_sha256'] and L.held_digest(manifest,L.META_LIMIT)==member['checksum_manifest_sha256'] and L.held_digest(producer,L.META_LIMIT)==member['producer_stamp_sha256'] and L.held_digest(cli,PROBE_LIMIT)==member['member_sha256'],'archive/member drift')

def cargo_config_fence(source,cargo_home):
    dirs=sorted({p/'.cargo' for p in (source,*source.parents)}|{cargo_home})
    for directory in dirs:
        Q.need(not directory.is_symlink(),'linked Cargo config directory')
        for n in ('config','config.toml'):
            p=directory/n
            Q.need(not p.exists() and not p.is_symlink(),'unreviewed ancestor or Cargo home config')
    return [str(p) for p in dirs]

def verify_tools(cargo,rustc):
    paths={'cargo':cargo,'rustc':rustc}
    observed={name:L.held_digest(path,PROBE_LIMIT) for name,path in paths.items()}
    Q.need(observed==TOOL_HASHES,'pinned compiler tool bytes changed')
    return observed

def tool(root,name):
    rustup=shutil.which('rustup');Q.need(rustup is not None,'Rustup unavailable')
    p=Path(subprocess.check_output([rustup,'which','--toolchain','1.100.1',name],text=True,timeout=30).strip()).resolve(strict=True)
    Q.need(p.name==name and p.is_file() and p.parts[-3:]==('1.100.1-x86_64-unknown-linux-gnu','bin',name),'wrong pinned tool path')
    return p

def run(a):
    root=Path(os.environ['RUNNER_TEMP']).resolve(strict=True);out=a.out
    Q.need(out==root/'source-qualified-interface' and out.resolve(strict=True)==out,'wrong diagnostic output directory')
    terminal=dict(scope=SCOPE,status='rejected',new_raw_credit=0,release_qualified=False,full_v2_qualified=False)
    try:
        Q.need(L.read_bytes(out/'preflight-exit-code',64)==b'0\n','actual preflight did not complete successfully')
        Q.need(L.read_bytes(out/'toolchain-exit-code',64)==b'0\n','actual pinned toolchain setup did not complete successfully')
        Q.need(a.binary==root/'codeweave' and a.assets==root/'reference-assets' and a.legacy==root/'reference-evidence' and a.upstream==Q.ROOT/'.reference','wrong current source-truth paths')
        stamp=L.current_stamp(a.commit);Q.need(stamp['run_id']==a.run_id and stamp['run_attempt']==a.attempt,'wrong attempt')
        tag='v'+tomllib.loads((Q.ROOT/'crates/cli/Cargo.toml').read_text())['package']['version']
        archive=a.assets/f'codeweave-{tag}-x86_64-unknown-linux-gnu.tar.gz';manifest=a.assets/'linux-qa.SHA256SUMS';producer=a.assets/'linux-qa-producer.json'
        member=Q.bind_linux_qa_archive(archive,manifest,a.binary,a.commit,a.run_id,a.attempt)
        node=Path(shutil.which('node')).resolve(strict=True);src=source_objects(a.commit)
        ref=reference_fence(a.upstream,node,a.commit);legacy,raw,case=legacy_fence(a.legacy,member,stamp,archive,a.binary)
        terminal.update(stamp=stamp,source_objects=src,reference=ref,archive_member=member,legacy_files=legacy)
        work=root/'interface-diagnostic-work';work.mkdir();home=work/'home';home.mkdir();temp=work/'tmp';temp.mkdir()
        target=work/'target';cargo=tool(root,'cargo');rustc=tool(root,'rustc')
        cargo_home=Path(os.environ.get('CARGO_HOME',str(Path.home()/'.cargo'))).resolve()
        configs=cargo_config_fence(Q.ROOT,cargo_home);tools=verify_tools(cargo,rustc)
        terminal.update(config_directories=configs,compiler_tools_sha256=tools,preflight_exit_sha256=L.held_digest(out/'preflight-exit-code',64),toolchain_exit_sha256=L.held_digest(out/'toolchain-exit-code',64))
        env={'PATH':str(rustc.parent)+':/usr/bin:/bin','HOME':str(home),'TMPDIR':str(temp),'CARGO_HOME':str(cargo_home),'CARGO_TARGET_DIR':str(target),'CARGO_INCREMENTAL':'0','RUSTC':str(rustc),'LC_ALL':'C.UTF-8','DO_NOT_TRACK':'1'}
        C.enter_subreaper();C.require_childless();owned=Owned(out)
        compiler=owned.run([rustc,'-vV'],Q.ROOT,env,role='compiler')
        Q.need(Q.sha(compiler)==RUSTC_ID_SHA,'wrong complete compiler identity')
        terminal['rustc_sha256']=Q.sha(compiler)
        args=[cargo,'build','--locked','--release','-p','cg-core','--example',EXAMPLE,'--features','verification-probes','--message-format=json']
        raw_log=owned.run(args,Q.ROOT,env,timeout=900,role='sdk-build',limit=512*1024*1024)
        source=target/'release/examples'/EXAMPLE;record=cargo_record(raw_log,Q.ROOT,source)
        graph=work/'interface-sdk';digest=copy_probe(source,graph,source);distinct_probe(digest,member)
        terminal['probe']=dict(role=ROLE,sha256=digest,cargo_record=record,cargo_sha256=Q.sha(raw_log))
        Q.need(source_objects(a.commit)==src and cargo_config_fence(Q.ROOT,cargo_home)==configs and verify_tools(cargo,rustc)==tools,'candidate source/tool config changed after build')
        owned.deadline=time.monotonic()+600
        observation=O.run_interface(a.binary,graph,a.upstream,SELECTOR,node,invoke_observer(owned,a.binary,graph,a.upstream,node,work),work)
        atomic_json(out/'observation.json',observation)
        D.bind_walk_outputs(observation,owned.actual)
        result=I.qualify_interface(raw,case,observation,member['member_sha256'],digest)
        held_archive_fence(archive,manifest,producer,a.binary,member)
        Q.need(L.held_digest(graph,PROBE_LIMIT)==digest and source_objects(a.commit)==src and reference_fence(a.upstream,node,a.commit)==ref,'diagnostic inputs changed')
        Q.need(legacy_fence(a.legacy,member,stamp,archive,a.binary)[0]==legacy,'legacy evidence changed')
        Q.need(cargo_config_fence(Q.ROOT,cargo_home)==configs and verify_tools(cargo,rustc)==tools,'compiler tool/config changed')
        Q.need(L.held_digest(out/'preflight-exit-code',64)==terminal['preflight_exit_sha256'] and L.held_digest(out/'toolchain-exit-code',64)==terminal['toolchain_exit_sha256'],'optional preflight markers changed')
        C.require_childless()
        terminal.update(status='observed-interface-only',classification=result,observation_sha256=L.held_digest(out/'observation.json',JSON_LIMIT),children_sha256=L.held_digest(out/'children.json',JSON_LIMIT))
    except (ValueError,TypeError,KeyError,OSError,RuntimeError,AssertionError,subprocess.SubprocessError) as error:
        terminal['reason']=str(error)[:1000]
    atomic_json(out/'terminal.json',terminal)
    print(terminal['status'])
    return int(terminal['status']!='observed-interface-only')

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for k in ('binary','assets','upstream','legacy','out'):p.add_argument('--'+k,type=Path,required=True)
    for k in ('commit','run-id','attempt'):p.add_argument('--'+k,required=True)
    return run(p.parse_args())

if __name__=='__main__':raise SystemExit(main())
