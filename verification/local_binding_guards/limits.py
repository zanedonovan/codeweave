#!/usr/bin/env python3
"""Real collision-heavy import targets, minified source and TS value/type namespace controls."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile

from controls import graph,sha,pct
CHECK=r"""const ts=require(process.argv[1]);const fs=require('node:fs');const names=JSON.parse(fs.readFileSync(0,'utf8'));const prog=ts.createProgram(names,{target:ts.ScriptTarget.ES2022,strict:true,types:[],noEmit:true,skipLibCheck:true});const chk=prog.getTypeChecker();const errors=ts.getPreEmitDiagnostics(prog).map(d=>({code:d.code,path:d.file?.fileName?.split('/').pop(),line:d.file?.getLineAndCharacterOfPosition(d.start??0).line+1}));const uses=[];for(const f of names){const s=prog.getSourceFile(f);function walk(n){if(ts.isCallExpression(n)){const x=ts.isPropertyAccessExpression(n.expression)?n.expression.name:n.expression;if(ts.isIdentifier(x)){let sym=chk.getSymbolAtLocation(x);if(sym?.flags&ts.SymbolFlags.Alias)sym=chk.getAliasedSymbol(sym);const at=s.getLineAndCharacterOfPosition(x.getStart(s));const defs=sym?.declarations?.map(d=>({file:d.getSourceFile().fileName.split('/').pop(),line:d.getSourceFile().getLineAndCharacterOfPosition(d.getStart()).line+1,kind:ts.SyntaxKind[d.kind]}))??[];uses.push({file:f.split('/').pop(),name:x.text,line:at.line+1,column:at.character,definitions:defs});}}ts.forEachChild(n,walk);}walk(s);}console.log(JSON.stringify({version:ts.version,errors,uses}));"""
RUNTIME="""function target(){return 1;}
function classShadow(){class target{}; return target();}
function enumShadow(){enum target {A}; return target();}
namespace Scope {namespace target {export const x=1;} export function moduleShadow(){return target();}}
function classExpression(){const C=class target {run(){return target();}}; return target();}
function typeOnly(){type target=number;return target();}
function interfaceOnly(){interface target {x:number};return target();}
"""
def run(up,cli,legacy):
    with tempfile.TemporaryDirectory()as w:
        t=Path(w);p=t/'project';p.mkdir()
        def put(name,source):
            f=p/name;f.parent.mkdir(exist_ok=True,parents=True);f.write_text(source);return f
        paths=[]
        for i in range(501):
            paths.append(put(f'widgets/w{i}.ts',f'export class Widget {{ public static init(){{return {i};}} }}; export function common(){{return {i};}}'))
        main=put('use.ts',"""import { Widget as Chosen, common as pinned } from './widgets/w500';
export function init(){return Chosen.init()+pinned();}
declare const unknown: {init():number};
export function unbound(){return unknown.init();}
""");paths.append(main)
        long=put('long.ts','const padding="'+('x'*11000)+'"; export function own(){return 1;} export function direct(){return own();} export function shadow(own:()=>number){return own();}')
        paths.append(long)
        values=put('values.ts',RUNTIME);paths.append(values)
        report=json.loads(subprocess.check_output(['node','-e',CHECK,up/'node_modules/typescript/lib/typescript.js'],input=json.dumps([str(f)for f in paths]).encode(),timeout=60))
        assert {e['path']for e in report['errors']}=={'values.ts'} and all(e['code'] in (2348,2349)for e in report['errors']),report['errors']
        assert {r['line']for r in report['errors']}=={2,3,4,5}
        u=[r for r in report['uses'] if r['file']=='use.ts']
        assert len(u)==3 and {d['file']for r in u[:2]for d in r['definitions']}=={'w500.ts'}
        assert u[2]['definitions'] and all(d['file']=='use.ts'for d in u[2]['definitions'])
        db=t/'data.db'
        res=subprocess.run([cli,'--db',db,'--repo','r','index',p,'--json'],capture_output=True,timeout=140)
        assert res.returncode==0,res.stderr.decode()[-1500:]
        files,edges=graph(db)
        def outgoing(path,fn):return {(e[3],e[4])for e in edges if e[0]==path and e[1]==fn and e[-1]=='calls'}
        actual=outgoing('use.ts','init')
        assert ('widgets/w500.ts','common') in actual and actual <= {('widgets/w500.ts','init'),('widgets/w500.ts','common')},actual
        assert not any(e[0]=='use.ts' and e[1]=='unbound'and e[3].startswith('widgets/')and e[-1]=='calls'for e in edges)
        assert outgoing('long.ts','direct')=={('long.ts','own')}
        assert outgoing('long.ts','shadow')==({('long.ts','own')}if legacy else set())
        wrong=[e for e in edges if e[0]=='values.ts' and e[4]=='target'and e[5]==1 and e[-1]=='calls' and (
            e[6]in (2,3,4) or (e[6]==5 and e[7]==RUNTIME.splitlines()[4].index("target();"))
        )]
        expected={(r['line'],r['column']) for r in report['uses'] if r['file']=='values.ts' and any(d['kind'] in ('ClassDeclaration','EnumDeclaration','ModuleDeclaration','ClassExpression')for d in r['definitions'])}
        assert len(expected)==4 and {(e[6],e[7])for e in wrong}==(expected if legacy else set()),(expected,wrong)
        for name in ['classExpression','typeOnly','interfaceOnly']:
            assert outgoing('values.ts',name)=={('values.ts','target')},name
        return {'binary_sha256':sha(cli),'legacy':legacy,'verifier_sha256':sha(Path(__file__)),'compiler':report,'fixture_tree_sha256':pct([(str(f.relative_to(p)),sha(f))for f in paths]),'real_same_name_modules':501,'indexed_files':len(files),'exact_export_paths':sorted(actual),'typed_static_alias_unresolved':('widgets/w500.ts','init') not in actual,'unbound_no_decoy':True,'long_line_bytes':len(long.read_bytes()),'long_line_correct_direct':True,'long_line_false_shadow':bool(outgoing('long.ts','shadow')),'runtime_owner_false_edges':wrong}
if __name__=='__main__':
    a=argparse.ArgumentParser()
    for arg in ['up','cli','output']:a.add_argument(arg,type=Path)
    a.add_argument('--legacy',action='store_true');p=a.parse_args();p.output.write_text(json.dumps(run(p.up.resolve(),p.cli.resolve(),p.legacy),indent=2)+'\n')
