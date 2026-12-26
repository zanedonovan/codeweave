#!/usr/bin/env python3
"""Reduce independently hash-approved actual v2 receipts, without new native runs.

An expected manifest SHA-256 must come from separate custody. The manifest is
an explicit inventory of relocatable files/directories, not a signature or
external proof that a supplied producer actually ran. This is diagnostic only.
"""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import os
import re
import stat
import subprocess
import sys

import evaluate_source_truth_v2 as v2
from check_reference import PIN, SETS
from source_truth import HERE, canonical, require

SCHEMA='source-qualified-v2-receipt-manifest/1'
ROLES={'legacy','interface','event','compiler','reference_build','probe_build','ordinary_build'}
MAX_JSON=32*1024**2
MAX_FILES=30000


def same(a,b,message):require(canonical(a)==canonical(b),message)

def sha_bytes(body):return hashlib.sha256(body).hexdigest()

def valid_sha(value):
    require(isinstance(value,str) and re.fullmatch('[a-f0-9]{64}',value),'invalid SHA-256')
    return value


def digest(path):
    require(path.is_file() and not path.is_symlink(),'nonregular input: '+str(path))
    with path.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()


def unique_object(items):
    result={}
    for key,value in items:
        require(key not in result,'duplicate JSON key: '+key)
        result[key]=value
    return result


def parse(body):return json.loads(body,object_pairs_hook=unique_object)


def read(path):
    require(path.is_file() and not path.is_symlink() and path.stat().st_size<=MAX_JSON,'JSON input bound')
    return parse(path.read_bytes())


def checked(path,sha):
    valid_sha(sha);require(path.is_file() and not path.is_symlink(),'nonregular JSON input')
    with path.open('rb') as stream:body=stream.read(MAX_JSON+1)
    require(len(body)<=MAX_JSON,'JSON input bound')
    same(sha_bytes(body),sha,'input digest mismatch: '+str(path));return parse(body)


def safe_relative(name):
    require(isinstance(name,str) and name and '\\' not in name and '\x00' not in name,'invalid relative inventory name')
    p=PurePosixPath(name)
    require(bool(p.parts) and not p.is_absolute() and p.as_posix()==name and all(x not in ('','.','..') for x in p.parts),'noncanonical inventory name')
    return p


def leaf(root,name):
    rel=safe_relative(name);path=root.joinpath(*rel.parts)
    require(path.resolve().is_relative_to(root.resolve()),'escaped inventory leaf')
    for i in range(1,len(rel.parts)+1):require(not root.joinpath(*rel.parts[:i]).is_symlink(),'linked inventory component')
    return path


class Manifest:
    def __init__(self,path,expected_sha):
        path=Path(path).absolute();self.base=path.parent.resolve();self.sha=valid_sha(expected_sha)
        d=checked(path,self.sha)
        same(d['schema'],SCHEMA,'manifest schema mismatch')
        require(set(d)=={'schema','receipts','recorded_inputs','observer_producers','reference_roots','product_checkout','evaluator_inputs'},'manifest fields')
        require(set(d['receipts'])==ROLES,'receipt role inventory')
        require(set(d['observer_producers'])=={'interface','event'},'observer producer inventory')
        require(set(d['reference_roots'])=={'event','legacy'},'reference root inventory')
        require(all(set(x)=={'directory','terminal_sha256'} for x in d['receipts'].values()),'receipt manifest fields')
        require(all(set(x)=={'driver','observer'} for x in d['observer_producers'].values()),'observer producer fields')
        self.data=d;self.used=set()
        self.folders={role:self.path(x['directory'],directory=True) for role,x in d['receipts'].items()}
        require(len(set(self.folders.values()))==len(ROLES),'aliased receipt directories')
        self.terminals={role:checked(self.folders[role]/'terminal.json',x['terminal_sha256']) for role,x in d['receipts'].items()}
        self.receipt_digests={role:valid_sha(x['terminal_sha256']) for role,x in d['receipts'].items()}
    def path(self,value,directory=False):
        require(isinstance(value,str) and value and '\x00' not in value,'invalid explicit path')
        p=Path(value)
        if not p.is_absolute():
            p=leaf(self.base,value)
        require(not p.is_symlink(),'symlink input root')
        require(p.is_dir() if directory else p.is_file(),'missing explicit input: '+str(p))
        return p.resolve()
    def recorded(self,name,expected_sha):
        require(name in self.data['recorded_inputs'],'unmapped recorded input identity')
        p=self.path(self.data['recorded_inputs'][name]);self.used.add(name)
        same(digest(p),valid_sha(expected_sha),'mapped recorded input hash mismatch')
        return p
    def terminal(self,role):return self.terminals[role]
    def folder(self,role):return self.folders[role]
    def producer(self,role,name,expected_sha):
        p=self.path(self.data['observer_producers'][role][name]);same(digest(p),valid_sha(expected_sha),'observer producer identity mismatch')
        return p
    def assert_complete(self):
        require(self.used==set(self.data['recorded_inputs']),'unconsumed recorded input inventory')


def guard_receipt(folder,row,rc):
    same(row['actual_rc'],rc,'actual process exit mismatch');same(row['guard'],None,'guard refusal')
    same(row['owned_drain'],True,'unproved drain');same(row['ownership_qualified'],True,'unproved ownership');same(row['adopted'],[],'adopted processes')
    label=row['label'];require(isinstance(label,str) and re.fullmatch('[A-Za-z0-9_-]+',label),'invalid child label')
    same(read(leaf(folder,label+'.child.json')),row,'child receipt changed')
    for suffix in ('stdout','stderr','samples.jsonl'):
        field='samples_sha256' if suffix=='samples.jsonl' else suffix+'_sha256';p=leaf(folder,label+'.'+suffix)
        same(digest(p),valid_sha(row[field]),'child output changed')
        if suffix!='samples.jsonl':same(p.stat().st_size,row[suffix+'_bytes'],'child output length changed')


def matching_json_outputs(folder,children):
    """Index parsed actual stdout by requested operation; no response editing."""
    results=[]
    for i,row in enumerate(children,1):
        p=leaf(folder,f'{i:03}.stdout')
        if p.stat().st_size==0 or p.stat().st_size>MAX_JSON:continue
        try:value=read(p)
        except (ValueError,UnicodeDecodeError):continue
        if isinstance(value,dict):results.append((i,row['argv'],value))
    return results


def bind_walk_outputs(observation,actual):
    index={op:set() for op in ('callees','callers','impact','callGraph','index','sync')}
    for _,args,output in actual:
        for op in index:
            if op in args:index[op].add(sha_bytes(canonical(output).encode()))
    for snapshot in observation['snapshots'].values():
        for query in snapshot['audit']['walk_replies']:
            op='impact' if query['tool']=='impact-support' else query['tool']
            reply=query['response']
            require(sha_bytes(canonical(reply).encode()) in index[op],
                    'observed public reply missing from actual process outputs')
        for name,op in [('publish',('index','sync')),('fresh',('index',)),('no_op',('sync',))]:
            reply=snapshot['audit']['lifecycle'][name]
            require(any(sha_bytes(canonical(reply).encode()) in index[x] for x in op),
                    'observed lifecycle reply missing from actual process outputs')


def observed(m,role,cli,graph):
    t=m.terminal(role);folder=m.folder(role)
    same(t['status'],'observed','observer incomplete');same(t['identity_and_drain_final'],True,'observer final fence failed')
    require(bool(t['children']),'empty observer process census')
    for i,row in enumerate(t['children'],1):
        same(row['actual_rc'],0,'observer child exit');same(row['timed_out'],False,'observer timeout')
        same(row['ownership_verified'],True,'observer ownership');same(row['owned_drain'],True,'observer drain');same(row['adopted'],[],'observer adoption')
        for suffix in ('stdout','stderr'):
            p=leaf(folder,f'{i:03}.{suffix}');same(digest(p),valid_sha(row[suffix+'_sha256']),'observer output changed');same(p.stat().st_size,row[suffix+'_bytes'],'observer output length changed')
        if 'stdin_sha256' in row:
            p=leaf(folder,f'{i:03}.stdin');same(digest(p),valid_sha(row['stdin_sha256']),'SDK request changed')
            req=read(p);same(req['depth'],1,'unexpected SDK query depth');require(isinstance(req['id'],str) and req['id'],'missing SDK query root')
            same(row['argv'][1],'callGraph','unexpected SDK operation')
            answer=read(leaf(folder,f'{i:03}.stdout'));same(answer['result']['roots'],[req['id']],'SDK stdout/root request mismatch')
    same(digest(leaf(folder,'stdin_exec.py')),valid_sha(t['wrapper_sha256']),'SDK stdin wrapper changed')
    for path,sha in {**t['pins'],**t['build_receipts']}.items():m.recorded(path,sha)
    same(sorted(t['build_receipts'].values()),sorted(m.receipt_digests[k] for k in ('probe_build','ordinary_build')),'observer build receipt set mismatch')
    m.producer(role,'driver',t['driver_sha256']);m.producer(role,'observer',t['observer_sha256'])
    d=checked(leaf(folder,'observation.json'),t['observation_sha256']);same(list(d['snapshots']),t['snapshot_names'],'observer snapshot inventory changed')
    same(d['subject']['binary_sha256'],cli,'observer native subject mismatch');same(d['subject']['graph_sha256'],graph,'observer SDK subject mismatch')
    same(d['node_sha256'],t['node_sha256'],'observer Node runtime mismatch')
    bind_walk_outputs(d,matching_json_outputs(folder,t['children']))
    return d


def dependency_inventory(root):
    root=root.resolve();members={}
    def walk(p):
        require(len(members)<MAX_FILES,'dependency member cap')
        st=p.lstat();rel=p.relative_to(root).as_posix();mode=stat.S_IMODE(st.st_mode)
        if stat.S_ISLNK(st.st_mode):
            target=os.readlink(p);require(not Path(target).is_absolute() and (p.parent/target).resolve(strict=True).is_relative_to(root),'external dependency link')
            members[rel]={'mode':mode,'type':'symlink','target':target}
        elif stat.S_ISDIR(st.st_mode):
            members[rel]={'mode':mode,'type':'dir'}
            for n in sorted(p.iterdir()):walk(n)
        elif stat.S_ISREG(st.st_mode):members[rel]={'mode':mode,'type':'file','bytes':st.st_size,'sha256':digest(p)}
        else:raise ValueError('unsupported dependency member')
    walk(root);return sha_bytes(canonical(members).encode())


def bound_reference(m):
    t=m.terminal('reference_build');same(t['status'],'pass','reference build unqualified');same(t['upstream'][0],PIN,'reference revision mismatch')
    same(t['dist_absent_before'],True,'not fresh reference build');same(t['source_unchanged'],True,'reference source changed')
    [child]=t['children'];guard_receipt(m.folder('reference_build'),child,0)
    source=t['source_files'];dist=t['dist_files'];require(0<len(source)<MAX_FILES and 0<len(dist)<MAX_FILES,'reference inventory cap')
    same(sha_bytes(canonical(source).encode()),valid_sha(t['source_manifest_sha256']),'reference source manifest digest')
    same(sha_bytes(canonical(dist).encode()),valid_sha(t['dist_manifest_sha256']),'reference dist manifest digest')
    for root in (m.path(p,directory=True) for p in m.data['reference_roots'].values()):
        same(git_object(root,PIN+'^{tree}'),t['upstream'][1],'reference Git tree identity mismatch')
        object_inventory=git_source_inventory(root,PIN)
        same(object_inventory,{name:f['git_blob'] for name,f in source.items()},'reference Git blob inventory mismatch')
        for name,f in source.items():
            p=leaf(root,name);n=p.stat().st_size;require(n<=256*1024**2 and p.is_file(),'source leaf cap')
            h=hashlib.sha256();git=hashlib.sha1(b'blob '+str(n).encode()+b'\0');seen=0
            with p.open('rb') as stream:
                for block in iter(lambda:stream.read(1024**2),b''):
                    seen+=len(block);require(seen<=n,'source leaf grew');h.update(block);git.update(block)
            same({'sha256':h.hexdigest(),'bytes':seen,'git_blob':git.hexdigest()},f,'reference source leaf mismatch: '+name)
        for subtree in ('src','__tests__'):
            actual={str(p.relative_to(root)) for p in (root/subtree).rglob('*') if p.is_file() or p.is_symlink()}
            same(sorted(actual),sorted(name for name in source if name.startswith(subtree+'/')),'unexpected source subtree member')
        actual={str(p.relative_to(root/'dist')) for p in (root/'dist').rglob('*') if p.is_file() or p.is_symlink()}
        same(sorted(actual),sorted(dist),'reference dist path inventory mismatch')
        for name,f in dist.items():
            p=leaf(root/'dist',name);st=p.stat();require(stat.S_ISREG(st.st_mode),'nonregular reference dist leaf')
            same({'sha256':digest(p),'bytes':st.st_size,'mode':stat.S_IMODE(st.st_mode)},f,'reference dist leaf mismatch: '+name)
        same(dependency_inventory(root/'node_modules'),valid_sha(t['dependency_sha256']),'reference installed dependency identity mismatch')
    return valid_sha(dist['bin/codegraph.js']['sha256'])


def git_source_inventory(repo,commit):
    require(re.fullmatch('[a-f0-9]{40}',commit),'invalid Git source selector')
    env={'PATH':os.defpath,'GIT_CONFIG_NOSYSTEM':'1','GIT_OPTIONAL_LOCKS':'0','HOME':os.devnull}
    raw=subprocess.check_output(['git','-C',str(repo),'ls-tree','-r','--full-tree','-z',commit],env=env,stderr=subprocess.PIPE,timeout=10)
    result={}
    for record in raw.split(b'\0'):
        if not record:continue
        meta,path=record.split(b'\t',1);mode,kind,blob=meta.decode().split();name=path.decode()
        require(mode in ('100644','100755') and kind=='blob' and re.fullmatch('[a-f0-9]{40}',blob),'nonregular reference Git entry')
        safe_relative(name);require(name not in result and len(result)<MAX_FILES,'duplicate or oversized Git inventory');result[name]=blob
    return result


def git_object(repo,revision):
    # Only read-only object-name plumbing with validated revision/paths. No
    # build, checkout, hook or external fixture/producer execution.
    require(re.fullmatch(r'[a-f0-9]{40}(?:\^\{tree\}|:(?:Cargo\.toml|Cargo\.lock|crates/core))?',revision),'invalid object proof selector')
    env={'PATH':os.defpath,'GIT_CONFIG_NOSYSTEM':'1','GIT_OPTIONAL_LOCKS':'0','HOME':os.devnull}
    result=subprocess.check_output(['git','-C',str(repo),'rev-parse','--verify',revision],env=env,stderr=subprocess.PIPE,timeout=10).decode().strip()
    require(re.fullmatch('[a-f0-9]{40}',result),'invalid Git object proof')
    return result


def bound_builds(m):
    repo=m.path(m.data['product_checkout'],directory=True);sources={};roles={}
    for role,name in (('probe_build','graph_query_probe'),('ordinary_build','codeweave')):
        t=m.terminal(role);same(t['status'],'pass','unqualified actual build')
        commit,tree=t['source'];same(git_object(repo,commit+'^{tree}'),tree,'build source object mismatch');sources[role]=commit
        r=t['role'];sha=valid_sha(r['sha256']);same(r['artifact']['target']['name'],name,'wrong built role')
        same(r['artifact']['executable'],r['path'],'built role path mismatch');m.recorded(r['path'],sha)
        [child]=t['children'];guard_receipt(m.folder(role),child,0);roles[role]=sha
    # Probe uses core-only verification-probes. It must not be joined from a
    # different compiled core/lock/workspace closure merely because it runs.
    probe=m.terminal('probe_build')['children'][0]['argv']
    need_feature='verification-probes'
    require('--features' in probe and probe[probe.index('--features')+1]==need_feature,'unreviewed SDK probe feature closure')
    closure={}
    for path in ('Cargo.toml','Cargo.lock','crates/core'):
        a=git_object(repo,sources['probe_build']+':'+path);b=git_object(repo,sources['ordinary_build']+':'+path)
        same(a,b,'SDK/core closure changed: '+path);closure[path]=a
    return roles['ordinary_build'],roles['probe_build'],closure


def evaluator_paths():
    from source_truth import __file__ as source
    import semantic_policy,semantic_navigation,check_reference,source_truth_v2,interface_truth_v2,event_truth_v2,observe_source_truth_v2
    modules=(v2,semantic_policy,semantic_navigation,check_reference,source_truth_v2,interface_truth_v2,event_truth_v2,observe_source_truth_v2)
    result={Path(mod.__file__).name:Path(mod.__file__) for mod in modules};result['source_truth.py']=Path(source)
    for name in ('run_source_truth.py','run_reference.py','semantic/policy-v1.json','semantic/navigation-v1.json','20be570/adjudicated.json',*(f'b9ab135/{n}' for n in SETS)):
        result[name]=HERE/name
    return result


def bound_inputs(m):
    local=evaluator_paths();expected=m.data['evaluator_inputs'];require(set(local)==set(expected),'evaluator dependency inventory changed')
    for name,p in local.items():same(digest(p),valid_sha(expected[name]),'evaluator dependency changed: '+name)
    cli,graph,closure=bound_builds(m);ref=bound_reference(m)
    legacy=m.terminal('legacy');folder=m.folder('legacy');same(legacy['status'],'complete_actual_diagnostic','raw/v1 run incomplete')
    same(legacy['binary_sha256'],cli,'raw/v1 subject mismatch');same(legacy['reference_build_receipt_sha256'],m.receipt_digests['reference_build'],'raw/v1 reference provenance mismatch')
    same(legacy['source'],m.terminal('ordinary_build')['source'],'raw/v1 source build mismatch')
    same((legacy['raw_exit'],legacy['legacy_exit']),(1,1),'raw/v1 outcomes changed')
    same([x['label'] for x in legacy['children']],['raw81','legacy-v1'],'raw/v1 child inventory changed')
    for child,driver in zip(legacy['children'],('run_reference.py','run_source_truth.py'),strict=True):
        guard_receipt(folder,child,1);m.recorded(child['argv'][2],expected[driver])
    same(leaf(folder,'raw-exit-code').read_text().strip(),'1','raw exit file changed')
    for sub,field,want in (('measurements','raw_files',set(SETS)|{'manifest.json'}),('source-truth','legacy_files',{'static.json','public-cli.json','additional-source-controls.json','navigation-controls.json','decision.json'})):
        f=folder/sub;same(sorted(p.name for p in f.iterdir()),sorted(want),'raw/legacy report path inventory changed')
        same(sorted(legacy[field]),sorted(want),'raw/legacy terminal inventory changed')
        for name,sha in legacy[field].items():same(digest(leaf(f,name)),valid_sha(sha),'raw/legacy report changed')
    same(read(folder/'measurements/manifest.json'),{'binary_sha256':cli,'reference':PIN},'raw manifest changed')
    old=read(folder/'source-truth/decision.json');same(old['other_failures'],legacy['other_failures'],'legacy failure inventory changed')
    same(old['source_truth_pass'],False,'legacy decision changed');same(old['raw_inclusion_pass'],False,'raw decision changed')
    comp=m.terminal('compiler');same(comp['status'],'pass','compiler run incomplete')
    same(comp['source'],m.terminal('ordinary_build')['source'],'compiler and ordinary subject source mismatch')
    [child]=comp['children'];guard_receipt(m.folder('compiler'),child,0)
    for p,sha in comp['inputs'].items():m.recorded(p,sha)
    compiler_result=leaf(m.folder('compiler'),'compiler-result.json')
    require(compiler_result.is_file() and not compiler_result.is_symlink(),'nonregular compiler JSON input')
    with compiler_result.open('rb') as stream:body=stream.read(MAX_JSON+1)
    require(len(body)<=MAX_JSON,'compiler JSON input bound')
    same(sha_bytes(body),valid_sha(comp['compiler_receipt_sha256']),'compiler receipt changed')
    inter=observed(m,'interface',cli,graph);event=observed(m,'event',cli,graph)
    m.assert_complete()
    args={'inputs':{n:read(folder/'measurements'/n) for n in SETS},'historical':{n:read(HERE/'b9ab135'/n) for n in SETS},
        'static':read(folder/'source-truth/static.json'),'cli':read(folder/'source-truth/public-cli.json'),'digest':cli,
        'semantic':read(folder/'source-truth/additional-source-controls.json'),'navigation':read(folder/'source-truth/navigation-controls.json'),
        'legacy':old,'interface':inter,'event':event,'compiler_body':body,'compiler_terminal':comp,'graph_sha':graph,'reference_cli_sha':ref}
    return args,closure


def reduce(manifest,expected_sha):
    m=Manifest(manifest,expected_sha);data,closure=bound_inputs(m);result=v2.evaluate_v2(**data)
    result['custody']={'manifest_sha256':m.sha,'terminal_sha256':m.receipt_digests,'sdk_core_closure_git_objects':closure,
        'raw_files':m.terminal('legacy')['raw_files'],'legacy_files':m.terminal('legacy')['legacy_files'],
        'interface_observation_sha256':m.terminal('interface')['observation_sha256'],
        'event_observation_sha256':m.terminal('event')['observation_sha256'],
        'compiler_receipt_sha256':m.terminal('compiler')['compiler_receipt_sha256'],
        'evaluator_sha256':digest(Path(v2.__file__)),'reducer_sha256':digest(Path(__file__)),
        'scope':'Receipt integrity and source/build joins under the independently supplied manifest digest; not external producer authentication or release qualification.'}
    return result


def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--manifest',type=Path,required=True);p.add_argument('--expected-sha256',required=True);p.add_argument('--out',type=Path,required=True);args=p.parse_args()
    require(not args.out.exists(),'refusing to overwrite an existing decision')
    result=reduce(args.manifest,args.expected_sha256)
    with args.out.open('x') as out:out.write(json.dumps(result,indent=2)+'\n')
    print('raw/v1/v2',result['raw_inclusion_pass'],result['legacy_source_truth_pass'],result['source_qualified_v2_pass'],digest(args.out))
    return int(not result['source_qualified_v2_pass'])
if __name__=='__main__':raise SystemExit(main())
