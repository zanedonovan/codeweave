"""Public versioned migration and retraction on the very same inert Nest declaration fixture."""
import hashlib,json,os,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
def sha(p):
    with open(p,'rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def measure(old,new,stage=False):
    expected={'GET /v1/quote':('/admin/v1/quote','Billing::quote'),'GET /users/:id':('/admin/teams/users/:id','Users::lookup')}
    fixture=['features.ts','controllers.ts','root.ts','package.json']
    with tempfile.TemporaryDirectory() as w:
        home=Path(w);src=home/'repo';src.mkdir();warm=home/'warm.db';fresh=home/'fresh.db'
        for file in fixture:(src/file).write_bytes((H/'runtime'/file).read_bytes())
        def act(exe,db,*args):
            env=dict(os.environ)
            if exe==old:env['LLVM_PROFILE_FILE']='/dev/null'
            return json.loads(subprocess.check_output([exe,'--json','--db',db,'--repo','r',*args],env=env,timeout=60))
        def view(exe,db):
            seen={}
            for sym,(_,method) in expected.items():
                answer=act(exe,db,'node',sym,'--file','controllers.ts');assert not answer['ambiguous'] and not answer['truncated']
                [node]=answer['nodes'];assert node['kind']=='route' and node['name']==sym
                call=node['callees'];assert not call['truncated'];[edge]=call['edges'];[target]=call['nodes']
                assert edge['kind']=='references' and edge['from']['id']==node['id'] and edge['to']['id']==target['id'] and target['qualifiedName']==method
                seen[sym]={'id':node['id'],'handler':target['id'],'handlerName':target['qualifiedName'],'edge':edge,'mount':node.get('declaredMount')}
            return seen
        def labels(v):return {s:(x['mount']['path'] if x['mount'] else None)for s,x in v.items()}
        def base(v):return {s:{k:x for k,x in d.items()if k!='mount'}for s,d in v.items()}
        no=dict.fromkeys(expected);yes={k:v[0]for k,v in expected.items()}
        a=act(old,warm,'index',src);before=view(old,warm);assert labels(before)==no
        b=act(new,warm,'sync',src);migrated=view(new,warm)
        c=act(new,fresh,'index',src);now=view(new,fresh)
        if not stage:
            assert a['revision']!=b['revision'] and b['published'] and b['extracted']==3,b
            assert migrated==now
        assert labels(now)==yes and base(now)==base(before)
        for k,r in now.items():
            h=r['mount'];assert h['runtimeVerified'] is False and h['sourceFile']=='root.ts' and h['line']==6
            label='BillingModule' if 'quote' in k else 'Users'
            assert (src/'root.ts').read_text().splitlines()[5][h['column']:].startswith(label)
        d=act(new,fresh,'sync',src);assert not d['published'] and d['extracted']==0
        # Reflective controls consume this same TS fixture's source bytes, not a synthetic target list.
        root=(src/'root.ts').read_text();feature=(src/'features.ts').read_text()
        controls={}
        def compare(label,expected_values):
            act(new,fresh,'sync',src);v=view(new,fresh)
            other=home/(label+'.db');act(new,other,'index',src);assert v==view(new,other)
            assert labels(v)==expected_values and base(v)==base(before),(label,v)
            controls[label]=labels(v)
        (src/'features.ts').write_text(feature.replace('controllers:[Users]','controllers:[]'))
        compare('omit_registered_controller',{**yes,'GET /users/:id':None})
        (src/'features.ts').write_text(feature);(src/'root.ts').write_text(root.replace('RM.register(','RM.forChild('));compare('forChild_absent',no)
        (src/'root.ts').write_text(root);(src/'tsconfig.json').write_text('{"compilerOptions":{"paths":{"@nestjs/core":["./lookalike"]}}}');compare('compiler_path_override',no)
        (src/'tsconfig.json').unlink();compare('restore',yes)
        assert not any(b['sourceChanges'].get(k)for k in('added','modified','removed'))
        return dict(previous_sha256=sha(old),candidate_sha256=sha(new),driver_sha256=sha(__file__),fixture_sha256={k:sha(H/'runtime'/k)for k in fixture},states=[{k:v[k]for k in('published','revision','extracted','reused')}for v in(a,b,c,d)],previous=before,upgraded=migrated,fresh=now,controls=controls,stage=stage,scope='Declared group path and unchanged controller handler reference; no deployed URL or live request.')
if __name__=='__main__':
    old,new,out=map(lambda x:Path(x).resolve(),sys.argv[1:4]);v=measure(old,new,'--stage' in sys.argv[4:]);out.write_text(json.dumps(v,indent=2)+'\n');print({k:v['states'][i]for i,k in enumerate(['before','upgrade','fresh','noOp'])})
