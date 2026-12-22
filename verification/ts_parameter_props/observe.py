"""Compiler declaration witnesses vs actual public navigator; generated inputs only."""
from pathlib import Path
import argparse,hashlib,json,os,shutil,sqlite3,subprocess,sys,tempfile
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent/'quality'))
from public_mcp import session
H=lambda p: hashlib.file_digest(open(p,'rb'),'sha256').hexdigest()
C='apps/billing/src/users/user.controller.ts';S=C.replace('controller','service'); A=S.replace('/billing/','/admin/')
K='ts-readonly-parameter-property'
# Target is expected for ordinary same-repo code; abstention cases are not a claim that TS itself rejects every unsupported input.
CASES=[('literal',None,None,None,S,[]),
('changed-import',C,"'./user.service'","'../../../admin/src/users/user.service'",A,[]),
('named-alias',C,'{ UserService }','{ UserService as Named }',S,[]),
('private-target',S,'findAll():','private findAll():',None,[2341]),
('static-target',S,'findAll(): string[] {\n    return this.repo.load_billing();','static findAll(): string[] {\n    return [];',None,[2576]),
('overloaded-target',S,'  findAll(): string[] {','  findAll(): string[];\n  findAll(): string[] {',None,[]),
('optional-receiver',C,'this.users.findAll()','this.users?.findAll()',None,[]),
('optional-invocation',C,'this.users.findAll()','this.users.findAll?.()',None,[]),
('non-property',C,'private readonly users','users',None,[2339]),
('nontrivial-flow',C,'return this.users.findAll();', 'if (this.users) { return this.users.findAll(); } return [];',None,[]),
('mutable-property',C,'private readonly users','private users',None,[]),
('shadowed-type',C,'class UserController {','class UserController<UserService> {',None,[2339]),
('missing-module',C,"'./user.service'","'./missing-module'",None,[2307]),
('wrong-arity',C,'this.users.findAll()','this.users.findAll(123)',None,[2554]),
('retyped-this',C,'  list():',"  list(this: {users: import('../../../admin/src/users/user.service').UserService}):",None,[]),
('namespace-qualifier',C,"{ UserService }","* as ns",None,[])]
def run(up,exe,case_dir):
    case=case_dir/'literal-fixture'; inputs=json.loads((case_dir/'original.json').read_text())['fixture_sha256']
    if len(inputs)!=6 or inputs!={str(p.relative_to(case)):H(p) for p in case.rglob('*.ts')}:raise ValueError('incomplete/changed original fixture')
    digest=H(exe);rows=[]
    with tempfile.TemporaryDirectory() as tmp:
      base=Path(tmp);env=dict(os.environ,HOME=tmp,LLVM_PROFILE_FILE=str(base/'instrumented-%p.profraw'))
      for variant,file,old,new,target,codes in CASES:
        root=base/variant;shutil.copytree(case,root);db=base/(variant+'.sqlite')
        if file:
            p=root/file;text=p.read_text();assert text.count(old)==1
            text=text.replace(old,new)
            if variant=='named-alias':text=text.replace('users: UserService','users: Named')
            if variant=='namespace-qualifier':text=text.replace('users: UserService','users: ns.UserService')
            p.write_text(text)
        program=json.loads(subprocess.check_output(['node',HERE/'checker.cjs',up,root],env=env,timeout=40))
        dc=sorted(set(d['code'] for d in program['diagnostics']))
        if dc!=codes:raise AssertionError((variant,'compiler diagnostics',dc,codes))
        cmd=[exe,'--repo','r','--db',db]
        subprocess.run(cmd+['index',root],check=True,capture_output=True,env=env,timeout=30)
        with sqlite3.connect(f'file:{db}?mode=ro',uri=True) as conn:
            ed=[dict(src=x[0],source=x[1],dst=x[2],target=x[3],line=x[4],column=x[5]) for x in conn.execute(
                "select s.path,s.name,t.path,t.name,e.line,e.col from edge e join node s on s.repo=e.repo and s.id=e.src join node t on t.repo=e.repo and t.id=e.dst where e.kind='calls' and s.name in ('findAll','list') and s.repo='r' order by s.path,t.path,e.line,e.col")]
        # Four original directed facts/coordinates, not just nonempty lists or non-leakage.
        if variant=='literal':
            comp=sorted((r['file'],r['owner'],r['target_file'],r['target'],r['line'],r['column']) for r in program['calls'])
            actual=sorted((r['src'],r['source'],r['dst'],r['target'],r['line'],r['column']) for r in ed)
            if len(comp)!=4 or comp!=actual:raise AssertionError(('literal exact endpoints',comp,actual))
        intended=[r for r in ed if r['src']==C and r['source']=='list' and r['target']=='findAll']
        if ([r['dst'] for r in intended] != ([target] if target else [])):raise AssertionError((variant,'indexed receiver',intended))
        if variant=='retyped-this':
            sources=[r['target_file'] for r in program['calls'] if r['file']==C and r['owner']=='list' and r['callee']=='findAll']
            if sources!=[A]:raise AssertionError(('explicit this must resolve to other class',sources))
        if target and not any(r['file']==C and r['owner']=='list' and r['target_file']==target and r['target']=='findAll' and r['line']==intended[0]['line'] and r['column']==intended[0]['column'] for r in program['calls']):raise AssertionError((variant,'checker disagrees'))
        def get(c,tool,name,file):
            a={'symbol':name,'file':file}
            v=json.loads(subprocess.check_output(cmd+[tool,name,'--file',file],env=env));m=json.loads(c.tool(tool,a));assert v==m and v['root']['filePath']==file
            return v
        with session(cmd+['serve','--mcp','--tools','all'],env,root,base/'sdk.log') as (c,_,_):
            v=get(c,'callees','list',C);root_id=v['root']['id'];names={n['id']:(n['filePath'],n['name']) for n in v['nodes']}
            dests=[names[e['to']['id']][0] for e in v['edges'] if e['kind']=='calls' and e['from']['id']==root_id and names[e['to']['id']][1]=='findAll']
            if dests!=([target] if target else []):raise AssertionError((variant,'outgoing',dests))
            for dest in [A,S]:
                v=get(c,'callers','findAll',dest);ids={n['id'] for n in v['nodes'] if n['filePath']==C and n['name']=='list'}
                assert any(e['kind']=='calls' and e['from']['id'] in ids and e['to']['id']==v['root']['id'] for e in v['edges'])==(dest==target),(variant,'incoming',dest)
        rows.append(dict(variant=variant,source_sha256={str(p.relative_to(root)):H(p) for p in root.rglob('*.ts')},compiler=program['compiler'],diagnostics=program['diagnostics'],compiler_calls=program['calls'],stored_calls=ed,queried_target=target))
    if H(exe)!=digest:raise ValueError('binary changed')
    return dict(binary_sha256=digest,compiler_api_sha256=H(up/'node_modules/typescript/lib/typescript.js'),runner_sha256=H(__file__),compiler_probe_sha256=H(HERE/'checker.cjs'),rows=rows)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);p.add_argument('binary',type=Path);p.add_argument('samples',type=Path);p.add_argument('out',type=Path)
    a=p.parse_args();d=run(a.upstream.resolve(),a.binary.resolve(),a.samples.resolve());a.out.write_text(json.dumps(d,indent=2)+'\n');print(len(d['rows']),'compiler+native variants passed')
