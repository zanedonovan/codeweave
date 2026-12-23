#!/usr/bin/env python3
"""Actual CLI/SQLite OHPM and named emitter controls; no Harmony runtime execution."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile

SRC='feature/goods/src/GoodsVm.ets'
REPORT='feature/goods/src/report.ts'
TARGET='core/data/src/CartRepository.ets'
ENTRY='core/data/src/entry.ets'
OTHER='other/data/src/CartRepository.ets'
PACKAGE='feature/goods/oh-package.json5'
MAIN='core/data/oh-package.json5'
SOURCE="""import { CartRepository } from 'data';
export class GoodsVm {
  private cart: CartRepository = new CartRepository();
  add(id: string): void { /* 🧭 */ this.cart.addToCart(id); }
}
"""
CONSUMER="import { CartRepository } from 'data';\nexport function report(cart: CartRepository): string {return typeof cart;}"
MEMBER="export class CartRepository {\n  addToCart(id: string): void {}\n}"
BARREL="export { CartRepository } from './CartRepository';"
GOOD="{name:'goods',dependencies:{data:'file:../../core/data'},description:'UNRELATED_NONAUTHORITY_MARKER_OHPM26'}"
TARGET_MANIFEST="{name:'data',main:'src/entry.ets'}"
EVENT="""import emitter from '@ohos.events.emitter';
export class EmitterConst {
  static readonly ADD_EVENT_ID: number = 2;
  static readonly OTHER_EVENT_ID: number = 2;
}
class EventsId {
  eventId: number;
  constructor(eventId: number) { this.eventId = eventId; }
}
export class Bus {
  subscribeCart(callback: Function): void {
    let a: EventsId = new EventsId(EmitterConst.ADD_EVENT_ID);
    emitter.on(a, (eventData) => { callback(eventData); });
  }
  publishAdd(goodId: number): void {
    let b: EventsId = new EventsId(EmitterConst.ADD_EVENT_ID);
    /* 🧭 */ emitter.emit(b);
  }
}
"""
CHECK=r"""const ts=require(process.argv[1]),path=require('node:path');
const dir=process.argv[2];const p=ts.createProgram(['feature/goods/src/GoodsVm.ts','feature/goods/src/report.ts'].map(f=>path.join(dir,f)),{target:ts.ScriptTarget.ES2022,strict:true,types:[],noEmit:true,skipLibCheck:true,moduleResolution:ts.ModuleResolutionKind.Bundler,module:ts.ModuleKind.ESNext,baseUrl:dir,paths:{data:['core/data/src/entry.ts']}});
const checker=p.getTypeChecker();const diagnostics=ts.getPreEmitDiagnostics(p);if(diagnostics.length){console.error(diagnostics.map(d=>ts.flattenDiagnosticMessageText(d.messageText,'\n')));process.exit(1);}
const results=[];for(const f of p.getRootFileNames()){let sf=p.getSourceFile(f);function walk(n){
if(ts.isCallExpression(n)&&ts.isPropertyAccessExpression(n.expression)&&n.expression.name.text==='addToCart'){
const m=checker.getSymbolAtLocation(n.expression.name);results.push({kind:'nominal-call',target:m.declarations.map(d=>path.relative(dir,d.getSourceFile().fileName))});}
if(ts.isParameter(n)&&ts.isTypeReferenceNode(n.type)&&n.type.typeName.getText(sf)==='CartRepository'){
const t=checker.getTypeAtLocation(n.type);results.push({kind:'nominal-type',target:t.symbol.declarations.map(d=>path.relative(dir,d.getSourceFile().fileName))});}
ts.forEachChild(n,walk);}walk(sf);}console.log(JSON.stringify({version:ts.version,results,scope:'same authored source bytes with .ts extension and an explicit equivalent path mapping; not OHPM or Harmony runtime'}));
"""
def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()
def pct(v):
    return hashlib.sha256(json.dumps(v,sort_keys=True).encode()).hexdigest()
def mk_scip(path,source):
    def vi(n):
        b=bytearray()
        while n>=128:b.append((n&127)|128);n>>=7
        b.append(n);return bytes(b)
    def fld(k,v):return vi(k*8+2)+vi(len(v))+v
    return fld(2,fld(1,path.encode())+fld(5,source.encode())+vi(6*8)+vi(1))

def graph(db):
    with sqlite3.connect(f'file:{db}?mode=ro',uri=True)as c:
        files=[json.loads(s)for s, in c.execute('SELECT data FROM file ORDER BY path')]
        assert not c.execute('SELECT 1 FROM file WHERE source IS NOT NULL').fetchone()
    return files

def lookup(files,kind=None,from_path=None):
    nodes={n['id']:(f['path'],n['qualifiedName'],n['startLine'])for f in files for n in f['nodes']}
    return [(nodes[e['source']],nodes[e['target']],e)for f in files for e in f['edges']
            if e['source']in nodes and e['target']in nodes and (kind is None or e['kind']==kind)
            and (from_path is None or nodes[e['source']][0]==from_path)]

def run(up,cli,legacy):
    rec={'legacy':legacy,'cli_sha256':sha(cli),'verifier_sha256':sha(Path(__file__)),
         'typescript_module_sha256':sha(up/'node_modules/typescript/lib/typescript.js'),'upstream_package_lock_sha256':sha(up/'package-lock.json'),
         'fixtures':{},'snapshots':{},'event_cases':{}}
    with tempfile.TemporaryDirectory()as w:
        t=Path(w);root=t/'repo';root.mkdir();main=t/'warm.db'
        env={**os.environ,'LLVM_PROFILE_FILE':os.environ.get('LLVM_PROFILE_FILE',str(t/'%m-%p.profraw'))}
        def put(p,s,base=root):
            f=base/p;f.parent.mkdir(exist_ok=True,parents=True);f.write_bytes(s.encode());return f
        def invoke(db,*args,ok=True):
            cmd=[cli,'--db',db,'--repo','r',*args,'--json']
            r=subprocess.run(cmd,capture_output=True,env=env,timeout=100)
            if ok:
                assert r.returncode==0,(cmd,r.stderr.decode()[-1500:])
                return json.loads(r.stdout)
            assert r.returncode!=0,(cmd,r.stdout[:300])
            return r.stderr.decode()
        def compare(label,expected=None,*,action='sync',base=root,db=main):
            r=invoke(db,action,base);g=graph(db)
            fresh=t/(label+'-fresh.db');invoke(fresh,'index',base);assert g==graph(fresh),label
            rec['snapshots'][label]={'digest':pct(g),'extracted':r['extracted'],'reused':r['reused']}
            got=[(a,b,e)for a,b,e in lookup(g,'calls',SRC)if b[1].endswith('CartRepository::addToCart')]
            assert [(b[0],b[1])for _,b,_ in got]==([]if expected is None or legacy else [(expected,'CartRepository::addToCart')]),(label,got)
            if got:
                a,b,e=got[0];assert a[1]=='GoodsVm::add' and e['metadata']['runtimeVerified']is False
                assert e['metadata']['basis']=='arkts-ohpm-nominal-property'
                assert [e['line'],e['column']]==[4,len(SOURCE.splitlines()[3].split('this.cart')[0].encode('utf-16-le'))//2]
                assert any(b[0]==expected and b[1]=='CartRepository'for _,b,e in lookup(g,'references',REPORT))
            return g,r
        files={SRC:SOURCE,REPORT:CONSUMER,TARGET:MEMBER,ENTRY:BARREL,OTHER:MEMBER,
               'other/data/src/entry.ets':BARREL,PACKAGE:GOOD,MAIN:TARGET_MANIFEST,
               'other/data/oh-package.json5':TARGET_MANIFEST}
        rec['fixtures']={p:sha(put(p,s)) for p,s in files.items()}
        # Compiler checks the authored nominal source through an explicit
        # corresponding path mapping. Neither an OHPM install nor SDK is run.
        eq=t/'checker';eq.mkdir()
        for p,s in {SRC:SOURCE,REPORT:CONSUMER,TARGET:MEMBER,ENTRY:BARREL}.items():
            put(p.replace('.ets','.ts'),s,eq)
        c=json.loads(subprocess.check_output(['node','-e',CHECK,up/'node_modules/typescript/lib/typescript.js',eq],env=env,text=True,timeout=60))
        assert {r['kind']for r in c['results']}=={'nominal-call','nominal-type'} and all(r['target']==[TARGET.replace('.ets','.ts')] for r in c['results'])
        rec['compiler']=c
        initial,_=compare('cold',TARGET,action='index')
        assert b'UNRELATED_NONAUTHORITY_MARKER_OHPM26' not in main.read_bytes()
        same,_=compare('noop',TARGET);assert same==initial
        put(PACKAGE,GOOD.replace('../../core/data','../../other/data'))
        g,r=compare('dependency_switch',OTHER);assert r['extracted']==0
        for label,s in [
            ('remote',"{name:'goods',dependencies:{data:'1.2.3'}}"),
            ('duplicate',"{name:'goods',dependencies:{data:'file:../../other/data',data:'file:../../core/data'}}"),
            ('missing_package',"{name:'goods',dependencies:{data:'file:../../missing/data'}}"),
            ('escape',"{name:'goods',dependencies:{data:'file:../../../elsewhere'}}"),
        ]:
            put(PACKAGE,s);_,r=compare(label);assert r['extracted']==0
        put(PACKAGE,GOOD)
        put(MAIN,"{name:'data',main:'src/Missing.ets'}");compare('main_missing')
        put(MAIN,TARGET_MANIFEST)
        nested=root/'feature/goods/src/oh-package.json5'
        nested.write_text("{name:'bad', dependencies:")
        compare('nearest_bad')
        nested.unlink();nested.symlink_to(root/PACKAGE)
        compare('nearest_symlink');nested.unlink()
        put(TARGET,MEMBER.replace('addToCart(id','private addToCart(id'));compare('private')
        put(TARGET,MEMBER.replace('id: string','id: string, extra: number'));compare('arity')
        put(TARGET,MEMBER)
        put(SRC,SOURCE.replace("  add(id","  reset(x: CartRepository): void { this.cart = x; }\n  add(id"))
        compare('receiver_write')
        put(SRC,SOURCE.replace("import { CartRepository }","import type { CartRepository }"));compare('type_only_value')
        put(SRC,SOURCE)
        put('core/data/src/CartRepository.ts',MEMBER);compare('extension_collision')
        (root/'core/data/src/CartRepository.ts').unlink()
        restored,_=compare('restored',TARGET);assert restored==initial
        # Both endpoints and explicit main barrel are separately compiler-owned.
        for ix,p in enumerate([SRC,TARGET,ENTRY]):
            art=t/f'covered{ix}.scip';art.write_bytes(mk_scip(p,(root/p).read_bytes().decode()))
            db=t/f'covered{ix}.db';r=invoke(db,'index',root,'--scip',art)
            assert r['scip']['coveredFiles']==1
            g=graph(db)
            assert not any((e.get('metadata')or {}).get('basis')=='arkts-ohpm-nominal-property'for _,_,e in lookup(g,'calls',SRC))
        rec['compiler_coverage_controls']=3
        # Explicit .ts-only OHPM manifest prevents a source-free profile from
        # ignoring declaration policy when the last .ets source disappears.
        ordinary=t/'ordinary';ordinary.mkdir();b=t/'ordinary.db'
        put('oh-package.json5',"{name:'consumer'}",ordinary);put('api.ts','export function run(){return 1;}',ordinary)
        invoke(b,'index',ordinary)
        if not legacy:
            put('api.ts','export function run(){return 2;}',ordinary)
            msg=invoke(b,'sync',ordinary,'--path','api.ts',ok=False)
            assert 'full' in msg.lower() or 'scope' in msg.lower()
        # Real event source and exact source coordinates, not imperative calls.
        ep=t/'event';ep.mkdir();edb=t/'event.db'
        ef=put('Bus.ets',EVENT,ep);rec['fixtures']['Bus.ets']=sha(ef)
        def event(label,source,expect,action='sync'):
            put('Bus.ets',source,ep);invoke(edb,action,ep);g=graph(edb)
            fresh=t/(label+'.db');invoke(fresh,'index',ep);assert g==graph(fresh),label
            got=[(a,b,e)for a,b,e in lookup(g,from_path='Bus.ets')if (e.get('metadata')or {}).get('synthesizedBy')=='arkui-emitter']
            assert len(got)==int(expect and not legacy),(label,got)
            if got:
                a,b,e=got[0];assert (a[1],b[1],e['kind'])==('Bus::publishAdd','Bus::subscribeCart','possible_event_subscription')
                assert e['metadata']['deliveryVerified']is False and e['metadata']['runtimeVerified']is False
                assert e['line']==17 and e['column']==len(EVENT.splitlines()[16].split('emitter.emit')[0].encode('utf-16-le'))//2
                assert e['metadata']['subscriptionAt']['line']==13
                assert not any(a[1]=='Bus::publishAdd'and b[1]=='Bus::subscribeCart' for a,b,e in lookup(g,'calls','Bus.ets'))
            rec['event_cases'][label]={'possible':len(got),'digest':pct(g)}
        event('initial_event',EVENT,True,'index')
        for label,s in [
          ('same_numeric_different_identity',EVENT.replace('let b: EventsId = new EventsId(EmitterConst.ADD_EVENT_ID);','let b: EventsId = new EventsId(EmitterConst.OTHER_EVENT_ID);')),
          ('provider_escape',EVENT+'\nObject.assign(emitter, {});'),
          ('provider_shorthand',EVENT+'\nconst mirror={emitter};'),
          ('class_shorthand',EVENT+'\nconst mirror={EmitterConst};'),
          ('class_method_escape',EVENT+'\nEmitterConst.reset();'),
          ('class_prototype_escape',EVENT+'\nconst leak=new Unknown(EmitterConst.prototype);'),
          ('unknown_second_emission',EVENT+'\nfunction extra(){emitter.emit({eventId:2});}'),
          ('unknown_second_subscription',EVENT+'\nclass Extra {\n subscribe(callback: Function) { let c: EventsId = new EventsId(EmitterConst.ADD_EVENT_ID); emitter.on(c, callback); }\n}'),

          ('unknown_provider',EVENT.replace("'@ohos.events.emitter'","'./emitter'")),
          ('mutable_constant',EVENT.replace('static readonly ADD_EVENT_ID','static ADD_EVENT_ID')),
          ('constant_write',EVENT+'\nEmitterConst.ADD_EVENT_ID=4;'),
          ('wrong_constructor',EVENT.replace('this.eventId = eventId','this.eventId = 3')),
          ('dynamic_callback',EVENT.replace('emitter.on(a, (eventData) => { callback(eventData); });','emitter.on(a, callback);')),
        ]:event(label,s,False)
        event('restore_event',EVENT,True)
        doc=t/'event.scip';doc.write_bytes(mk_scip('Bus.ets',EVENT));b=t/'event-covered.db';r=invoke(b,'index',ep,'--scip',doc)
        assert r['scip']['coveredFiles']==1 and not any((e.get('metadata')or {}).get('basis')=='arkui-emitter'for _,_,e in lookup(graph(b)))
        rec['source_free']=True
    return rec
if __name__=='__main__':
    a=argparse.ArgumentParser()
    for k in ['up','cli','output']:a.add_argument(k,type=Path)
    a.add_argument('--legacy',action='store_true');p=a.parse_args();p.output.write_text(json.dumps(run(p.up.resolve(),p.cli.resolve(),p.legacy),indent=2)+'\n')
