#!/usr/bin/env python3
"""Actual frozen and candidate CLI graphs, TS checker and verified PHP authored declarations."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile

H=Path(__file__).resolve().parent
SCOPE="""function callback(){return 100;}
const arrow = ()=>1;
function direct(){return callback()+arrow();}
function parameter(callback:()=>number){return callback();}
function local(){const callback=()=>200; return callback();}
function assigned(){let callback:()=>number; callback=()=>400; return callback();}
function destructure({callback}:{callback:()=>number}){return callback();}
function lambda(){const call=(callback:()=>number)=>callback(); return call;}
function caught(){try{throw ()=>500;}catch(callback){if(typeof callback==="function"){return callback();}}}
function hoisted(){{var callback=()=>200;} return callback();}
function writeInBlock(){let callback:()=>number; {callback=()=>1;} return callback();}
function shadowThenOuter(){ {let callback=()=>2; callback=()=>3;} return callback();}
function writesProperty(){const x={callback:0}; x.callback=4; return callback();}
function nested(){ function onlyHere(){return 4;} return onlyHere(); }
function astral(callback:()=>number){ /* 🧭 */ return callback(); }
function loops(xs:(()=>number)[]){for(const callback of xs){return callback();} return 0;}
function aliasPattern({callback:other}:{callback:()=>number}){return callback();}
"""
BLOCKED={'parameter','local','assigned','destructure','lambda','caught','hoisted','writeInBlock','astral','loops'}
KEPT={'direct':{'callback','arrow'},'shadowThenOuter':{'callback'},'writesProperty':{'callback'},'nested':{'onlyHere'},'aliasPattern':{'callback'}}
CHECKER=r"""const ts=require(process.argv[1]);const fs=require('node:fs');const file=process.argv[2];const p=ts.createProgram([file],{target:ts.ScriptTarget.ES2022,strict:true,types:[],noEmit:true,skipLibCheck:true});const errors=ts.getPreEmitDiagnostics(p);if(errors.length){console.error(errors.map(x=>ts.flattenDiagnosticMessageText(x.messageText,'\n')));process.exit(1);}
const checker=p.getTypeChecker(),source=p.getSourceFile(file),out=[];
function visit(n){if(ts.isCallExpression(n)&&ts.isIdentifier(n.expression)){const x=n.expression;const sym=checker.getSymbolAtLocation(x);if(!sym||!sym.declarations?.length) throw Error('unowned compiler site');const at=source.getLineAndCharacterOfPosition(x.getStart(source));const decl=sym.declarations.map(d=>({kind:ts.SyntaxKind[d.kind],line:source.getLineAndCharacterOfPosition(d.getStart(source)).line+1}));let atfn=n.parent;while(atfn&&!ts.isFunctionDeclaration(atfn))atfn=atfn.parent;out.push({caller:atfn?.name?.text??'',name:x.text,line:at.line+1,column:at.character,declarations:decl});}ts.forEachChild(n,visit);}
visit(source);console.log(JSON.stringify({version:ts.version,calls:out}));
"""
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def pct(v):return hashlib.sha256(json.dumps(v,sort_keys=True).encode()).hexdigest()

def graph(db):
    with sqlite3.connect(f'file:{db}?mode=ro',uri=True)as c:
        files=[json.loads(s)for s, in c.execute('SELECT data FROM file ORDER BY path')]
        assert not c.execute('SELECT 1 FROM file WHERE source IS NOT NULL').fetchone()
    by={n['id']:(f['path'],n['name'],n['startLine'])for f in files for n in f['nodes']}
    edges=sorted([*by[e['source']],*by[e['target']],(e.get('line') or 0),(e.get('column') or 0),e['kind']]for g in files for e in g['edges']if e['source']in by and e['target']in by)
    return files,edges

def compiler(up,source):
    return json.loads(subprocess.check_output(['node','-e',CHECKER,up/'node_modules/typescript/lib/typescript.js',source],text=True,timeout=60))

def mk_scip(path,source):
    def vi(n):
        b=bytearray()
        while n>=128:b.append((n&127)|128);n>>=7
        b.append(n);return bytes(b)
    def field(n,v):return vi(n*8+2)+vi(len(v))+v
    doc=field(1,path.encode())+field(5,source.encode())+vi(6*8)+vi(1)
    return field(2,doc)

def run(up,cli,phpdir,legacy):
    import_spec=importlib.util.spec_from_file_location('php_verify',H.parent/'php_members21/compiler.py')
    helper=importlib.util.module_from_spec(import_spec);import_spec.loader.exec_module(helper)
    php,lib=helper.verified(phpdir)
    env=dict(os.environ,LD_LIBRARY_PATH=str(lib))
    result={'binary_sha256':sha(cli),'legacy':legacy,'verifier_sha256':sha(Path(__file__)), 'fixtures':{},'snapshots':{}}
    with tempfile.TemporaryDirectory()as d:
        t=Path(d);root=t/'scope';root.mkdir();db=t/'warm.db'
        def put(p,s,base=root):
            f=base/p;f.parent.mkdir(exist_ok=True,parents=True);f.write_bytes(s.encode());return f
        def invoke(database,*args,ok=True):
            cmd=[cli,'--db',database,'--repo','r',*args,'--json']
            r=subprocess.run(cmd,capture_output=True,timeout=120)
            if ok:
                assert r.returncode==0,(cmd,r.stderr.decode()[-1500:])
                return json.loads(r.stdout)
            assert r.returncode!=0,(cmd,r.stdout[:300])
        def record(label, database, base, *args):
            r=invoke(database,*args)
            g=graph(database)
            fresh=t/(label+'-fresh.db');invoke(fresh,'index',base)
            assert graph(fresh)==g,label
            result['snapshots'][label]={'digest':pct(g),'extracted':r['extracted'],'reused':r['reused']}
            return g
        f=put('scope.ts',SCOPE.replace('\n','\r\n'))
        ts=compiler(up,f);result['compiler']=ts;result['fixtures']['scope.ts']=sha(f)
        scoped={r['caller'] for r in ts['calls']if r['name']=='callback'and any(q['line']!=1 for q in r['declarations'])}
        assert scoped==BLOCKED,scoped
        before=record('initial',db,root,'index',root)
        def calls(g,path='scope.ts'):return [e for e in g[1]if e[0]==path and e[-1]=='calls']
        before_calls=calls(before)
        actual_bad={e[1]for e in before_calls if e[1]in BLOCKED and e[4]=='callback'and e[5]==1}
        assert actual_bad==(BLOCKED if legacy else set()),actual_bad
        for caller,targets in KEPT.items():assert {e[4]for e in before_calls if e[1]==caller}==targets,(caller,before_calls)
        result['false_binding_callers']=sorted(actual_bad)
        # Exact UTF16 source locations of kept direct edges.
        for e in before_calls:
            if e[1] in KEPT:
                assert any(r['caller']==e[1] and r['name']==e[4]and [r['line'],r['column']]==e[6:8] for r in ts['calls']),e
        assert record('noop',db,root,'sync',root)==before
        edited=SCOPE.replace('parameter(callback:()=>number)','parameter(other:()=>number)')
        put('scope.ts',edited);fresh=record('parameter_edit',db,root,'sync',root)
        assert any(e[1]=='parameter' and e[4]=='callback'for e in calls(fresh))
        put('scope.ts',SCOPE.replace('\n','\r\n'));assert record('restore',db,root,'sync',root)==before
        put('scope.ts',SCOPE+'\nfunction broken( {');invoke(db,'sync',root,ok=False)
        assert graph(db)==before
        put('scope.ts',SCOPE.replace('\n','\r\n'))
        # A compiler-owned document cannot inherit the heuristic binding graph.
        artifact=t/'scope.scip';artifact.write_bytes(mk_scip('scope.ts',f.read_bytes().decode()))
        cdb=t/'covered.db';s=invoke(cdb,'index',root,'--scip',artifact)
        assert s['scip']['coveredFiles']==1 and not calls(graph(cdb))
        # Genuine imported call with source and target coverage controls.
        cross=t/'cross';cross.mkdir()
        sources={'api.ts':'export function f(){return 1;}',
                 'use.ts':"import { f } from './api'; export function run(){return f();}"}
        for path,src in sources.items():
            put(path,src,cross)
        b=t/'cross.db';invoke(b,'index',cross)
        assert any(e[0]=='use.ts'and e[3]=='api.ts'and e[-1]=='calls'for e in graph(b)[1])
        compiler_coverage={}
        for path,src in sources.items():
            artifact=t/(path+'.scip');artifact.write_bytes(mk_scip(path,src))
            b=t/(path+'.db');r=invoke(b,'index',cross,'--scip',artifact)
            assert r['scip']['coveredFiles']==1
            compiler_coverage[path]=any(e[0]=='use.ts'and e[3]=='api.ts'and e[-1]=='calls'for e in graph(b)[1])
        # Do not silently promote a target-only empty document to an oracle.
        # The existing imported caller still has a source-confirmed import.
        # Distinguish this residual policy from the same-file source veto.
        assert compiler_coverage=={'api.ts':True,'use.ts':False}
        result['cross_file_empty_scip_document_call_retained']=compiler_coverage
        # Actual source-free selected sync of a supported ordinary profile.
        base=t/'selective';base.mkdir();b=t/'selective.db'
        initial='export function target(){return 1;}\nexport function run(target){return target();}'
        put('api.ts',initial,base)
        put('neighbor.ts','export function untouched(){return 1;}',base)
        raw=record('selective_initial',b,base,'index',base)
        assert any(e[1]=='run' and e[4]=='target'for e in raw[1] if e[-1]=='calls')==legacy
        put('api.ts',initial.replace('run(target)','run(other)'),base)
        edit=record('selective_edit',b,base,'sync',base,'--path','api.ts')
        assert result['snapshots']['selective_edit']['extracted']==1 and any(e[1]=='run'and e[4]=='target' for e in edit[1]if e[-1]=='calls')
        put('api.ts',initial,base)
        assert record('selective_restore',b,base,'sync',base,'--path','api.ts')==raw
        # Public indexed prefix operation, not a pure normalizePath replacement.
        paths=t/'paths';paths.mkdir();q=t/'paths.db'
        for p in ['src/components/Button.tsx','src/main.ts','other.ts']:put(p,'export function x(){}',paths)
        invoke(q,'index',paths)
        for prefix in ['src/components','src\\components']:
            view=invoke(q,'files','--filter',prefix,'--format','flat')
            assert [v['path']for v in view['files']]==['src/components/Button.tsx']
        assert len(invoke(q,'files','--filter','','--format','flat')['files'])==3
        for bad in ['../src','C:\\src','\\\\host\\share']:invoke(q,'files','--filter',bad,'--format','flat',ok=False)
        result['portable_prefix_controls']=6
        # Authored inert PHP declarations; use actual packaged PHP compiler and reflection.
        ph=t/'php';ph.mkdir();q=t/'php.db'
        php_src={
            'Greeter.php': '<?php class Greeter { public function greet() { return 1; } }',
            'OtherGreeter.php': '<?php class OtherGreeter { private function greet() { return 2; } }',
            'App.php': '<?php class App { public function __construct(private readonly Greeter $greeter) {} public function run(){return $this->greeter->greet();} }',
            'PrivateApp.php': '<?php class PrivateApp { public function __construct(private readonly OtherGreeter $greeter) {} public function run(){return $this->greeter->greet();} }',
        }
        for path,src in php_src.items():
            f=put(path,src,ph);assert subprocess.run([php,'-n','-l',f],env=env,capture_output=True).returncode==0
        reflection=subprocess.check_output([php,'-n','-r',"""foreach($GLOBALS['argv'] as $i=>$f){if($i)require $f;}foreach(['App','PrivateApp'] as $a){$p=new ReflectionProperty($a,'greeter');$m=new ReflectionMethod($p->getType()->getName(),'greet');echo json_encode([$a,$m->getDeclaringClass()->getName(),$m->isPublic(),$p->isReadOnly()]),"\\n";}""",*[ph/p for p in php_src]],env=env,text=True,timeout=30)
        witnesses=[json.loads(l)for l in reflection.splitlines()]
        assert witnesses==[['App','Greeter',True,True],['PrivateApp','OtherGreeter',False,True]]
        invoke(q,'index',ph);edges=graph(q)[1]
        assert any(e[0]=='App.php'and e[3]=='Greeter.php'and e[4]=='greet' and e[-1]=='calls' for e in edges)
        assert not any(e[0]=='PrivateApp.php'and e[3]=='OtherGreeter.php'and e[4]=='greet'and e[-1]=='calls' for e in edges)
        result['php_declared_owner']=witnesses
    return result
if __name__=='__main__':
    p=argparse.ArgumentParser()
    for n in ['up','cli','phpdir','output']:p.add_argument(n,type=Path)
    p.add_argument('--legacy',action='store_true');a=p.parse_args()
    a.output.write_text(json.dumps(run(a.up.resolve(),a.cli.resolve(),a.phpdir.resolve(),a.legacy),indent=2)+'\n')
