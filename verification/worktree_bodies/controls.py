#!/usr/bin/env python3
"""Check exact branch-only symbols, re-publication scope, live/archived separation and HTTP boundary."""
import argparse,contextlib,hashlib,importlib.util,json,os,re,secrets,selectors,subprocess,tempfile,time
from pathlib import Path
HERE=Path(__file__).resolve().parent
S=importlib.util.spec_from_file_location('control_http',HERE.parent/'reopen_bodies/control.py');net=importlib.util.module_from_spec(S);S.loader.exec_module(net)

@contextlib.contextmanager
def stdio(binary,db,repo,flags):
    p=subprocess.Popen([binary,'--db',db,'--repo',repo,'serve','--mcp','--tools','all',*flags],
        stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env={**os.environ,'PATH':''})
    sel=selectors.DefaultSelector();sel.register(p.stdout,selectors.EVENT_READ)
    seq=0
    def send(method,params,notify=False):
        nonlocal seq
        o=dict(jsonrpc='2.0',method=method,params=params)
        if not notify:seq+=1;o['id']=seq
        p.stdin.write(json.dumps(o).encode()+b'\n');p.stdin.flush()
        if notify:return
        assert sel.select(7),'MCP response deadline'
        line=p.stdout.readline();assert line,('MCP EOF',p.poll())
        reply=json.loads(line);assert reply['id']==seq
        return reply
    try:
        assert 'protocolVersion' in send('initialize',dict(protocolVersion='2025-11-25',capabilities={},clientInfo=dict(name='local-worktree',version='1')))['result']
        send('notifications/initialized',{},True)
        def call(name,args):
            r=send('tools/call',dict(name='spannercg_'+name,arguments=args));return r['result']
        yield call
    finally:
        sel.close();p.stdin.close()
        try:p.wait(2)
        except subprocess.TimeoutExpired:p.kill();p.wait()

def run(binary):
    def exec_(*cmd,**kw):
        return subprocess.run(cmd,check=True,timeout=25,stdout=subprocess.PIPE,stderr=subprocess.PIPE,**kw).stdout
    with tempfile.TemporaryDirectory() as t:
        temp=Path(t).resolve();a=temp/'main';b=a/'wt-private';a.mkdir();db=temp/'graph.sqlite'
        g=lambda *c:exec_('git','-c','commit.gpgsign=false','-c','user.name=fixture','-c','user.email=test@localhost','-C',a,*c)
        g('init','-q');(a/'file.ts').write_text('export function branchMainOnly(){return 1}\n')
        g('add','.');g('commit','-qm','initial')
        def pub(repo,root):return json.loads(exec_(binary,'--db',db,'--repo',repo,'index',root))
        pub('alpha',a);g('worktree','add','-qb','feature',b)
        (b/'file.ts').write_text('export function branchFeatureOnly(){return 2}\n')
        assert exec_('git','-C',b,'rev-parse','HEAD')==g('rev-parse','HEAD')
        pub('beta',b)
        def check(start,index):return json.loads(exec_(binary,'--db',temp/'nonexistent.db','worktree-check','--start',start,'--index-root',index))
        assert check(b,a)['mismatch']==dict(indexRoot=str(a),worktreeRoot=str(b))
        sub=a/'src';sub.mkdir();assert check(b,sub)['mismatch'] is None
        sym=temp/'alias';sym.symlink_to(a,target_is_directory=True);assert check(a,sym)['mismatch'] is None
        forged=a/'forged';forged.mkdir();(forged/'.git').write_bytes((b/'.git').read_bytes());assert check(forged,a)['working'] is None
        clone=temp/'independent';exec_('git','-c','protocol.file.allow=always','clone','-q','--local',a,clone)
        assert check(clone,a)['mismatch'] is None and not (temp/'nonexistent.db').exists()
        def value(r): assert not r.get('isError'),r;return json.loads(r['content'][0]['text'])
        def names(v):return {x['name'] for x in v['nodes']}
        flags=['--project-root',a,'--worktree-start',b]
        with stdio(binary,db,'alpha',flags) as call:
            own=value(call('search',{'query':'branchMainOnly'}));rv1=own['revision']
            assert 'branchMainOnly' in names(own) and str(b) in own['worktreeNotice']
            assert 'branchFeatureOnly' not in names(value(call('search',{'query':'branchFeatureOnly'})))
            other=value(call('search',{'repo':'beta','query':'branchFeatureOnly'}))
            assert 'branchFeatureOnly' in names(other) and 'worktreeNotice' not in other
            assert 'worktreeNotice' not in value(call('list_repos',{}))
            # The same still-open stdio session must recheck the published repo's binding.
            pub('alpha',b)
            refused=call('search',{'query':'branchFeatureOnly'})
            assert refused['isError'] and 'branchFeatureOnly' not in refused['content'][0]['text'],refused
        with stdio(binary,db,'alpha',['--project-root',b,'--worktree-start',b]) as call:
            data=value(call('search',{'query':'branchFeatureOnly'}));rv2=data['revision'];assert rv1!=rv2
            assert 'branchFeatureOnly' in names(data) and 'worktreeNotice' not in data
            # The operator's two open directory handles are not interchangeable with recreated paths.
            moved=temp/'moved-feature';b.rename(moved);b.mkdir()
            try:
                refused=call('search',{'query':'branchFeatureOnly'})
                assert refused['isError'] and 'configured checkout replaced' in refused['content'][0]['text']
                assert 'branchFeatureOnly' not in refused['content'][0]['text']
            finally:
                b.rmdir();moved.rename(b)
        # The existing strict live local-checkout CLI must not read another tree.
        wrong=subprocess.run([binary,'--db',db,'--repo','alpha','query','branchFeatureOnly','-p',a],capture_output=True,timeout=5)
        assert wrong.returncode and b'checkout is not uniquely bound' in wrong.stderr,wrong.stderr
        token=secrets.token_urlsafe(34);tf=temp/'token';tf.write_text(token);tf.chmod(0o600)
        with tempfile.TemporaryFile() as logs:
            p=subprocess.Popen([binary,'--db',db,'--repo','alpha','http','--tools','all','--listen','127.0.0.1:0','--token-file',tf],stderr=logs,stdout=subprocess.DEVNULL)
            try:
                def endpoint():
                    logs.seek(0);log=logs.read().decode();m=re.search(r'(http://127\.0\.0\.1:[0-9]+)/mcp',log)
                    if p.poll() is not None:raise AssertionError(log)
                    return m and m[1]
                url=net.wait(endpoint,'HTTP startup')
                code,body=net.read_endpoint(url,token,query=('search',{'query':'branchFeatureOnly'}))
                assert 'branchFeatureOnly' in names(net.result(code,body)) and str(temp) not in body and 'worktreeNotice' not in body
                code,body=net.read_endpoint(url,token,query=('search',{'query':'branchFeatureOnly','projectPath':str(b)}))
                assert str(temp) not in body and (code>=400 or '"isError":true' in body or '"error":{' in body),(code,body)
            finally:
                p.terminate()
                try:p.wait(4)
                except subprocess.TimeoutExpired:p.kill();p.wait()
        return dict(branch_same_head_distinct_symbols=True,first_revision=rv1,rebound_revision=rv2,
            changed_binding_refused_within_same_stdio_session=True,recreated_checkout_refused_by_held_stdio_session=True,shared_other_repo_not_annotated=True,
            explicitly_reopened_worktree_passed=True,independent_clone_subdir_alias_and_forged_marker_checked=True,
            topology_only_did_not_open_db=True,wrong_verified_checkout_refused=True,remote_project_path_refused_without_local_paths=True)
if __name__=='__main__':
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--binary',type=Path,required=True)
    b=ap.parse_args().binary.resolve();print(json.dumps(dict(**run(b),binary_sha256=hashlib.sha256(b.read_bytes()).hexdigest(),
        source_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        http_support_sha256=hashlib.sha256((HERE.parent/'reopen_bodies/control.py').read_bytes()).hexdigest()),indent=2))
