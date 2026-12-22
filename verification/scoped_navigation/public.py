"""Measure JSON through CLI and real MCP, not by manufacturing original Markdown."""
from pathlib import Path
import argparse,hashlib,json,os,subprocess,sys,tempfile
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'quality'))
from public_mcp import session
H=lambda p: hashlib.file_digest(open(p,'rb'),'sha256').hexdigest()
def run(exe,case_dir):
    case=case_dir/'literal-fixture'; inputs=json.loads((case_dir/'original.json').read_text())['fixture_sha256']
    if len(inputs)!=6 or inputs!={str(p.relative_to(case)):H(p) for p in case.rglob('*.ts')}:raise ValueError('incomplete/changed fixture')
    digest=H(exe);checks=[];literal=[]
    with tempfile.TemporaryDirectory() as work:
        base=Path(work);db=base/'db';log=base/'sdk.log'
        env={**os.environ,'HOME':str(base),'LLVM_PROFILE_FILE':str(base/'instrumented-%p.profraw')}
        def cli(repo,*args,ok=True):
            r=subprocess.run([exe,'--db',db,'--repo',repo,*args],capture_output=True,env=env,timeout=30)
            if ok!=(r.returncode==0):raise RuntimeError('unexpected exit: '+str(args[0])+' '+r.stderr.decode()[:150])
            return json.loads(r.stdout) if ok else r.stderr.decode()
        def ck(key,p):
            if not p:raise AssertionError(key)
            checks.append(key)
        def serv(repo):return session([exe,'--db',db,'--repo',repo,'serve','--mcp','--tools','all'],env,base,log)
        def both(c,repo,tool,arg,argv):
            r=cli(repo,tool,*argv);w=json.loads(c.tool(tool,arg))
            if r!=w:raise ValueError('CLI/MCP discrepancy: '+tool)
            return r
        cli('literal','index',case,'--store-source')
        # Separate real source control: repeated symbol names, explicitly local function calls.
        root=base/'direct';root.mkdir()
        for i in range(10):
            d=root/('domain%02d'%i);d.mkdir();(d/'main.ts').write_text('export function sharedProbe(){return 1}\nexport function ownCaller(){return sharedProbe()}\n')
        other=root/'domain00-extra';other.mkdir();(other/'sibling.ts').write_text('export const ONLY_SIBLING=9;\n')
        cli('direct','index',root)
        with serv('direct') as (c,_,_):
            for p in ['', '/', '.', './', '//', './/', '\\', './domain00', '/domain00/', 'domain00\\.\\', 'domain00/main.ts', 'not-indexed']:
                data=both(c,'direct','files',{'format':'flat','includeMetadata':False,'path':p},['--filter',p,'--format','flat','--no-metadata'])
                want=({f.relative_to(root).as_posix() for f in root.rglob('*.ts')} if p in ['', '/', '.', './','//','.//','\\'] else (set() if p=='not-indexed' else {'domain00/main.ts'}))
                ck('only selected-repo lexical files for '+repr(p),set(data['files'])==want and not data['truncated'])
            for p in ['../domain00','domain00/../','//machine/share','\\\\?\\c:\\a','C:/root','file:///etc','./https://machine/p','bad\nname']:
                r=cli('direct','files','--filter',p,ok=False)
                m=c.send('tools/call',{'name':'spannercg_files','arguments':{'path':p}})
                ck('invalid indexed prefix rejected on both surfaces '+repr(p),bool(r) and m.get('isError') and 'ONLY_SIBLING' not in str(m))
            for tool,sym,near in [('callers','sharedProbe','ownCaller'),('callees','ownCaller','sharedProbe'),('impact','sharedProbe','ownCaller')]:
                v=both(c,'direct',tool,{'symbol':sym},[sym]);gs=v['groups']
                ck('bounded separate native graph roots: '+tool,v['ambiguous'] and len(gs)==8 and v['groupsTruncated'] and v['truncated'] and len(v['matches'])==10)
                for g in gs:
                    rr=g['root'];ns={n['id']:n for n in g['nodes']};target=[n for n in ns.values() if n['name']==near]
                    check=any(e['kind']=='calls' and ((e['from']['id']==rr['id'] and e['to']['id']==n['id']) if tool=='callees' else (e['to']['id']==rr['id'] and e['from']['id']==n['id'])) for e in g['edges'] for n in target)
                    ck('direct source witness '+tool+' '+rr['filePath'],len(target)==1 and check and all(n['filePath']==rr['filePath'] and n['repo']=='direct' for n in ns.values()))
                f='domain09/main.ts';v=both(c,'direct',tool,{'symbol':sym,'file':f},[sym,'--file',f]);ck('exact qualifier narrows '+tool,v['root']['filePath']==f and not v.get('groups') and v['nodes'])
                v=both(c,'direct',tool,{'symbol':sym,'file':'absent.ts'},[sym,'--file','absent.ts']);ck('invalid qualifier never widens '+tool,v['found']==False and not v.get('groups') and 'selected file' in v['reason'])
        with serv('literal') as (c,_,_):
            for tool,sym,other in [('callers','findAll','list'),('callees','list','findAll'),('impact','UserService','UserController')]:
                v=both(c,'literal',tool,{'symbol':sym},[sym]);gs=v['groups']
                ck('original groups rooted and isolated '+tool,len(gs)==2 and len({g['root']['id'] for g in gs})==2 and all(all(n['filePath'].split('/')[1]==g['root']['filePath'].split('/')[1] for n in g['nodes']) for g in gs))
                for g in gs:
                    rr=g['root'];ns={n['id']:n for n in g['nodes']};target=[n for n in ns.values() if n['name']==other]
                    direct=[e for e in g['edges'] if e['kind']=='calls' and any((e['from']['id']==rr['id'] and e['to']['id']==n['id']) if tool=='callees' else (e['to']['id']==rr['id'] and e['from']['id']==n['id']) for n in target)]
                    literal.append({'tool':tool,'root_file':rr['filePath'],'root_symbol':sym,'expected_symbol':other,'related_in_group':bool(target),'direct_calls':direct})
            for app in ('billing','admin'):
                f=f'apps/{app}/src/users/user.service.ts';v=both(c,'literal','callees',{'symbol':'findAll','file':f},['findAll','--file',f]);n=v['root'];target=[a for a in v['nodes'] if a['name']=='load_'+app and a['filePath']==f'apps/{app}/src/users/user.repository.ts'];direct=[e for e in v['edges'] if e['kind']=='calls' and e['from']['id']==n['id'] and any(e['to']['id']==t['id'] for t in target)]
                literal.append({'tool':'callees','root_file':f,'root_symbol':'findAll','expected_symbol':'load_'+app,'related_in_group':bool(target),'direct_calls':direct})
    if H(exe)!=digest:raise ValueError('binary changed')
    return dict(binary_sha256=digest,probe_sha256=H(__file__),fixture_sha256=inputs,checks=checks,original_fixture_witnesses=literal)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);p.add_argument('case_dir',type=Path);p.add_argument('out',type=Path)
    a=p.parse_args();v=run(a.binary.resolve(),a.case_dir.resolve());a.out.write_text(json.dumps(v,indent=2)+'\n');print(len(v['checks']), 'typed checks passed;',sum(bool(r['direct_calls']) for r in v['original_fixture_witnesses']), 'observed direct-call witnesses across both navigational directions (raw observations, not unique edges)')
