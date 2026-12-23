"""Authenticated SDK/compiler source controls; no application or hook is executed."""
import hashlib,json,os,re,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def run(cmd,cwd):
    p=subprocess.run([str(x) for x in cmd],cwd=cwd,text=True,capture_output=True,timeout=60)
    return dict(rc=p.returncode,stdout=p.stdout,stderr=p.stderr)
def main(sdk,up,out):
    assert (sdk/'package-lock.json').read_bytes()==(H/'sdk-package-lock.json').read_bytes()
    assert (sdk/'package.json').read_bytes()==(H/'sdk-package.json').read_bytes()
    lock=json.loads((H/'sdk-package-lock.json').read_text())
    actual={}
    for path,desc in lock['packages'].items():
        if not path:continue
        assert desc['resolved'].startswith('https://registry.npmjs.org/') and desc['integrity'].startswith('sha512-')
        version=json.loads((sdk/path/'package.json').read_text())['version']
        assert version==desc['version']
        if path in ('node_modules/@reduxjs/toolkit','node_modules/react','node_modules/react-redux','node_modules/@types/react'):
            actual[path.removeprefix('node_modules/')]=version
    rows={}
    with tempfile.TemporaryDirectory(prefix='cw-rtk26-sdk-') as tmp:
        d=Path(tmp);(d/'node_modules').symlink_to(sdk/'node_modules')
        (d/'check.mjs').write_text("""
import assert from 'node:assert/strict';
import { createApi, fakeBaseQuery } from '@reduxjs/toolkit/query/react';
const api=createApi({baseQuery:fakeBaseQuery(),endpoints:build=>({
  list:build.query({queryFn:()=>({data:7})}),
  update:build.mutation({queryFn:()=>({data:7})})
})});
const {useListQuery,useLazyListQuery,useUpdateMutation}=api;
assert.equal(typeof useListQuery,'function');
assert.equal(useListQuery,api.endpoints.list.useQuery);
assert.equal(useLazyListQuery,api.endpoints.list.useLazyQuery);
assert.equal(useUpdateMutation,api.endpoints.update.useMutation);
const replacement=()=>0;
replace();
const {useListQuery: changed}=api;
function replace(){api.useListQuery=replacement;}
assert.equal(changed,replacement);
assert.notEqual(changed,api.endpoints.list.useQuery);
const protoApi=createApi({baseQuery:fakeBaseQuery(),endpoints:build=>({__proto__:build.query({queryFn:()=>({data:7})})})});
assert.equal(Object.hasOwn(protoApi.endpoints,"__proto__"),false);
assert.equal(Object.hasOwn(protoApi,"use__proto__Query"),false);
assert.equal(protoApi.use__proto__Query,undefined);
console.log(JSON.stringify({query:true,lazy:true,mutation:true,replaced:true,prototypeNotHook:true}));
""")
        node=run(['node','check.mjs'],d)
        assert node['rc']==0,node
        rows['sdk']=json.loads(node['stdout'])
        producer="""import { createApi, fakeBaseQuery } from '@reduxjs/toolkit/query/react';
export const api=createApi({baseQuery:fakeBaseQuery(),endpoints:build=>({
  list:build.query<number,void>({queryFn:()=>({data:7})})
})});
export const {useListQuery}=api;
"""
        consumer="import { useListQuery as selected } from './api';\nexport function view(){return selected()}\n"
        (d/'api.ts').write_text(producer)
        (d/'views.ts').write_text(consumer)
        tsc=up/'node_modules/typescript/bin/tsc'
        argv=['node',tsc,'--noEmit','--strict','--skipLibCheck','--target','ES2022','--module','ESNext','--moduleResolution','Bundler','api.ts','views.ts']
        ok=run(argv,d);assert ok['rc']==0,ok
        bad=[]
        for label,source in (
            ('typeOnly',consumer.replace('import {','import type {')),
            ('unexported',consumer.replace("from './api'","from './wrong'")),
        ):
            (d/'views.ts').write_text(source)
            (d/'wrong.ts').write_text(producer.replace('export const {','const {'))
            r=run(argv,d);assert r['rc']!=0 and 'error TS' in r['stdout'],r
            bad.append(dict(label=label,diagnostic=re.search(r'error TS\d+:[^\n]*',r['stdout']).group(0)))
        rows['tsc']={'positive':True,'negative':bad,'source':hashlib.sha256(producer.encode()+consumer.encode()).hexdigest(),'version':run(['node',tsc,'--version'],d)['stdout'].strip()}
        app="class Svc { public void run() { } }\nclass App {\n  private Svc svc;\n  public void go() { this.svc.run(); }\n}\n"
        (d/'App.java').write_text(app)
        (d/'classes').mkdir()
        javac=['javac','-proc:none','-d','classes','App.java']
        result=run(javac,d);assert result['rc']==0,result
        bytecode=run(['java','-m','jdk.jdeps/com.sun.tools.javap.Main','-p','-c','-classpath','classes','App'],d)
        assert bytecode['rc']==0 and re.search(r'getfield.*Field svc:LSvc;',bytecode['stdout']) and re.search(r'invokevirtual.*Method Svc.run:\(\)V',bytecode['stdout']),bytecode
        negatives=[]
        for label,source in [('private',app.replace('public void run()','private void run()')),('arity',app.replace('void run()','void run(int x)'))]:
            (d/'App.java').write_text(source)
            r=run(javac,d);assert r['rc']!=0 and 'error:' in r['stderr'],r
            negatives.append({'label':label,'compilerRejected':True,'diagnostic':next(x[x.index('error:'):] for x in r['stderr'].splitlines() if 'error:' in x)})
        rows['java']={'positive':True,'bytecode':[line.strip() for line in bytecode['stdout'].splitlines() if 'getfield' in line or 'invokevirtual' in line],'negatives':negatives,'sourceSha256':hashlib.sha256(app.encode()).hexdigest(),'version':run(['javac','-version'],d)['stdout'].strip()}
    out.write_text(json.dumps({'sdkVersions':actual,'lockSha256':sha(H/'sdk-package-lock.json'),'runnerSha256':sha(__file__),'results':rows,'scope':'RTK generated property identity and replacement only (no hook invocation); actual TypeScript compile and Java compiler/bytecode, no class or application execution.'},indent=2)+'\n')
    print('RTK actual query/lazy/mutation/replacement; TypeScript alias compile/2 negatives; Java invokevirtual/private/arity: verified')
if __name__=='__main__':main(*map(lambda x:Path(x).resolve(),sys.argv[1:]))
