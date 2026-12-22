#!/usr/bin/env python3
"""Compare real TypeScript signature binding and Codeweave public graph, no generated JS is run."""
import argparse, hashlib, json, sqlite3, subprocess, tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
API="export class Foo {\n  public static bar(x:number){return x+1;}\n}\nexport type Handle = {\n  stop:()=>Promise<boolean>;\n};\n"
OTHER="export class Foo { static bar(x:number){return x-8;} async stop(){return false;} }\n"
USE="import { Foo as F } from './api';\nimport type {Handle as H} from './api';\nexport function run(){return F.bar(41)}\nexport async function finish(rec:H){return await rec.stop()}\n"
CASES=[('aliases',API,USE,{'run':'static','finish':'contract'},None),
 ('shadow',API,USE.replace('function run()','function run(F: {bar:(x:number)=>number})'),{'finish':'contract'},None),
 ('wrong-type',API,USE.replace('F.bar(41)',"F.bar('x')"),{'finish':'contract'},2345),
 ('instance',API.replace('public static','public'),USE,{'finish':'contract'},2339),
 ('type-only',API,USE.replace('import { Foo','import type { Foo'),{'finish':'contract'},1361),
 ('private',API.replace('public static','private static'),USE,{'finish':'contract'},2341),
 ('invalid-optional',API.replace('stop:','stop?:'),USE,{'run':'static'},2722),
 ('new-import',API,USE.replace("import { Foo as F } from './api'","import { Foo as F } from './other'"),{'run':'other','finish':'contract'},None),
 ('restored',API,USE,{'run':'static','finish':'contract'},None)]
def digest(p):
    with open(p,'rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def measure(up,exe):
    initial=digest(exe);rows=[]
    with tempfile.TemporaryDirectory() as w:
        w=Path(w);repo=w/'repo';repo.mkdir();db=w/'graph.sqlite'
        def cli(*xs):return json.loads(subprocess.check_output([exe,'--repo','r','--db',db,'--json',*xs]))
        for label,api,use,expected,error in CASES:
            source=dict(zip(['api.ts','use.ts','other.ts'],[api,use,OTHER]))
            for k,v in source.items():(repo/k).write_text(v)
            compiler=json.loads(subprocess.check_output(['node',HERE/'checker.cjs',up/'node_modules/typescript',repo]))
            errs={e['code'] for e in compiler['errors']}
            if (error is None and errs) or (error is not None and error not in errs):raise AssertionError((label,compiler))
            compiler_calls={k['caller']:k for k in compiler['calls']}
            index=cli('index' if not rows else 'sync',repo)
            with sqlite3.connect(f'file:{db}?mode=ro',uri=True) as conn:
                nodes={i:(p,q,k,l) for i,p,q,k,l in conn.execute('select id,path,qname,kind,start_line from node')}
            found={}
            for caller in ['run','finish']:
                g=cli('callees',caller,'--file','use.ts')
                candidates=[e for e in g['edges'] if e['kind']=='calls' and nodes[e['from']['id']][:2]==('use.ts',caller)]
                if caller not in expected:
                    if candidates:raise AssertionError((label,caller,candidates))
                    continue
                tag=expected[caller]; c=compiler_calls[caller]
                if len(candidates)!=1:raise AssertionError((label,caller,candidates))
                e=candidates[0];p,q,k,line=nodes[e['to']['id']]
                property=tag=='contract'
                if (p,q,k)!=(('other.ts' if tag=='other' else 'api.ts'),('Handle::stop' if property else 'Foo::bar'),'method') or (p,line)!=(c['target_file'],c['target_line']) or [e['line'],e['column']]!=c['at']:raise AssertionError((label,c,e,p,q,k,line))
                if e.get('semantics')!=('declared-signature' if property else None) or c['signature']!=('FunctionType' if property else 'MethodDeclaration'):raise AssertionError((c,e))
                for op in ['callers','impact']:
                    back=cli(op,e['to']['id'],*(['--depth','1'] if op=='impact' else []))
                    if not any(z['from']==e['from'] and z['to']==e['to'] and z.get('semantics')==e.get('semantics') for z in back['edges']):raise AssertionError((label,op,back))
                found[caller]={'path':p,'member':q,'site':c['at'],'semantic':e.get('semantics'),'typescript_signature':c['signature']}
            rows.append({'case':label,'ts_diagnostics':sorted(errs),'checked':found,'published':index['published'],'sources':{k:hashlib.sha256(v.encode()).hexdigest() for k,v in source.items()}})
    if digest(exe)!=initial:raise ValueError('binary changed')
    return {'typescript':compiler['version'],'binary_sha256':initial,'checker_sha256':digest(HERE/'checker.cjs'),'runner_sha256':digest(__file__),'cases':rows}
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__);a.add_argument('upstream',type=Path);a.add_argument('binary',type=Path);a.add_argument('out',type=Path);o=a.parse_args()
    data=measure(o.upstream.resolve(),o.binary.resolve());o.out.write_text(json.dumps(data,indent=2)+'\n');print(data['typescript'],len(data['cases']),'cases passed')
