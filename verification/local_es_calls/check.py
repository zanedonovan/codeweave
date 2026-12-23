"""Public CLI/method site vs real TypeScript binding. Never execute a fixture."""
from pathlib import Path
import tempfile,subprocess,json,sqlite3,sys,hashlib
HERE=Path(__file__).parent.resolve()
PIN='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
def sha(p):
 with open(p,'rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def measure(up,cli,probe=None):
 def check(op,args,data):
  return json.loads(subprocess.check_output(['node',HERE/'checker.cjs',up,op,*args],input=json.dumps(data).encode()))
 src=[subprocess.check_output(['git','-C',up,'show',f'{PIN}:__tests__/{file}.test.ts']).decode() for file in ['resolution','adaptive-explore-sizing']]
 fixtures=check('fixtures',[],src)
 want={'ts':['use'],'js':['use'],'typed':['use','useOther'],'stat':['useA','useB'],'single':['callFromImportedFile','callInDefinitionFile'],'adaptive':['RequestDispatcher::dispatch','InterceptorChain::proceed']}
 groups=[(key,fixture,want[key],None) for key,fixture in fixtures.items()]
 text=fixtures['typed']['svc.ts']
 groups += [
 ('private',{'svc.ts':text.replace('class Logger { log','class Logger { private log')},['useOther'],2341),
 ('static',{'svc.ts':text.replace('class Logger { log','class Logger { static log')},['useOther'],2576),
 ('explicit-dynamic-mutation',{'svc.ts':text+'\nexport function patch(){return Object.defineProperty(Logger.prototype,"log",{value:null})}'},[],None),
 ('declaration-retarget',{'svc.ts':text.replace('lg: Logger','lg: Other')},['use','useOther'],None),
 ('restore',fixtures['typed'],['use','useOther'],None)]
 rows=[]
 for label,files,roots,diag in groups:
  with tempfile.TemporaryDirectory() as w:
   w=Path(w);repo=w/'repo';repo.mkdir();db=w/'graph.db'
   for p,v in files.items():(repo/p).parent.mkdir(exist_ok=True,parents=True);(repo/p).write_text(v)
   oracle=check('check',[repo],list(files))
   if (diag is None and oracle['errors']) or (diag is not None and diag not in oracle['errors']):raise AssertionError((label,oracle))
   def run(*xs):return json.loads(subprocess.check_output([cli,'--db',db,'--repo','r','--json',*xs]))
   publication=run('index',repo)
   with sqlite3.connect(f'file:{db}?mode=ro',uri=True) as c:
    nodes={(p,q):(i,l,col) for p,q,i,l,col in c.execute('SELECT path,qname,id,start_line, json_extract(data,"$.startColumn") FROM node')}
   observed=[]
   checked=[c for c in oracle['calls'] if c['owner'] in roots]
   if len(checked)!=len(roots):raise AssertionError((label,roots,oracle))
   for call in checked:
    begin=nodes[call['file'],call['owner']][0];target,l,col=nodes[call['target_file'],call['target']]
    if [l,col]!=call['target_at']:raise AssertionError((label,call,l,col))
    out=[e for e in run('callees',begin)['edges'] if e['kind']=='calls' and e['from']['id']==begin and [e['line'],e['column']]==call['at']]
    if len(out)!=1 or out[0]['to']['id']!=target:raise AssertionError((label,call,out))
    if probe:
     walk=json.loads(subprocess.check_output([probe,'callGraph',db,'r'],input=json.dumps({'id':begin,'depth':1}).encode()))
     sdk=[e for e in walk['result']['edges'] if e['source']==begin and e['kind']=='calls' and [e['line'],e['column']]==call['at']]
     if walk['revision']!=publication['revision'] or walk['result'].get('truncated') or len(sdk)!=1 or sdk[0]['target']!=target or sdk[0].get('semantics')!=out[0].get('semantics'):raise AssertionError((label,call,sdk))
    for op,args in [('callers',[]),('impact',['--depth','1'])]:
     if not any(e['from']==out[0]['from']and e['to']==out[0]['to'] and e.get('semantics')==out[0].get('semantics') for e in run(op,target,*args)['edges']):raise AssertionError((label,call,op))
    if call['owner'] in ['use','useOther'] and label not in ['ts','js']:
     if out[0].get('semantics')!='possible-virtual':raise AssertionError((label,out))
    observed.append(call)
   if label in ['private','static','explicit-dynamic-mutation']:
    for name in set(['use','useOther'])-set(roots):
     id=nodes['svc.ts',name][0]
     assert not any(e['kind']=='calls' and e['from']['id']==id for e in run('callees',id)['edges']),label
   rows.append(dict(case=label,diagnostics=oracle['errors'],checked=observed,source_hashes={k:hashlib.sha256(v.encode()).hexdigest()for k,v in files.items()}))
 return dict(upstream=PIN,sdk_probe_sha256=sha(probe) if probe else None,typescript=oracle['version'],binary_sha256=sha(cli),checker_sha256=sha(HERE/'checker.cjs'),runner_sha256=sha(__file__),cases=rows)
if __name__=='__main__':
 up,cli,out=map(lambda x:Path(x).resolve(),sys.argv[1:4]);probe=Path(sys.argv[4]).resolve() if len(sys.argv)==5 else None;d=measure(up,cli,probe);out.write_text(json.dumps(d,indent=2)+'\n');print(len(d['cases']),'compiler/CLI controls passed')
