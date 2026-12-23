"""Generate real versioned SCIP files, exercise the native CLI, and compare SQLite snapshots."""
import hashlib,importlib.util,json,os,shutil,sqlite3,subprocess,sys,tempfile
from pathlib import Path
H=Path(__file__).resolve().parent
S=importlib.util.spec_from_file_location('ts_emit',H.parent/'scip19/produce.py')
T=importlib.util.module_from_spec(S);S.loader.exec_module(T)
def sha(f):
    with open(f,'rb')as a:return hashlib.file_digest(a,'sha256').hexdigest()
def measure(old,new,deps):
    with tempfile.TemporaryDirectory()as d:
        w=Path(d);db=w/'graph.db'; arts=w/'artifacts';arts.mkdir()
        def create(name,package,version,source):
            p=w/name;p.mkdir();(p/'package.json').write_text(json.dumps(dict(name=package,version=version,main='index.ts',types='index.ts')))
            (p/'tsconfig.json').write_text(json.dumps({'compilerOptions':{'module':'node16','moduleResolution':'node16','target':'es2020','strict':True,'types':[]},'files':['index.ts']}))
            (p/'index.ts').write_text(source);return p
        def emit(p,tag):
            dest=arts/(tag+'.scip');compiler=T.emit(deps,p,dest);return dest,compiler
        libsrc='export function settleInvoice(cents: number): number { return cents + 1; }\n'
        lib=create('supplier','qa-invoice','1.2.3',libsrc);v2=create('supplier2','qa-invoice','2.0.0',libsrc)
        app=create('consumer','qa-checkout','1.0.0',"import { settleInvoice } from 'qa-invoice';\nexport function checkout(cents: number) { return settleInvoice(cents); }\nexport function capture() { return settleInvoice; }\n")
        dep=app/'node_modules'/'qa-invoice';dep.parent.mkdir();shutil.copytree(lib,dep)
        l1,cc=emit(lib,'supplier');l2,_=emit(v2,'supplier2');partial,_=emit(app,'partial')
        (app/'also.ts').write_text('export const sentinel = 7;\n')
        conf=app/'tsconfig.json';config=json.loads(conf.read_text());config['files'].append('also.ts');conf.write_text(json.dumps(config));c,_=emit(app,'consumer')
        mixed=w/'output';mixed.mkdir();(mixed/'empty.scip').write_bytes(b'');shutil.copy(c,mixed/'index.scip')
        objs=[(lib,'supplier',l1),(v2,'other-version',l2)]
        def run(exe,db,repo,args,ok=True):
            env=dict(os.environ);env.update({'NO_COLOR':'1','GIT_CONFIG_NOSYSTEM':'1'}); 
            if exe==old:env['LLVM_PROFILE_FILE']=os.devnull
            a=subprocess.run([exe,'--repo',repo,'--db',db,'--json',*args],capture_output=True,env=env,timeout=60)
            if ok:
                assert a.returncode==0,a.stderr.decode();return json.loads(a.stdout)
            assert a.returncode!=0;return a.stderr.decode()
        def snapshot(db):
            con=sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True)
            try:return [*con.execute("SELECT id,revision FROM repo ORDER BY id")], [*con.execute("SELECT repo,path,id,scip FROM node WHERE scip IS NOT NULL ORDER BY 1,2,3")], [*con.execute("SELECT repo,src,dst,kind,line,col,provenance FROM edge ORDER BY 1,2,3,4,5,6,7")]
            finally:con.close()
        def links(exe,db,kind,fn):
            view=run(exe,db,'consumer',['callees',fn]);edges=view['edges'];nodes={(n['repo'],n['id']):n for n in view['nodes']}
            return sorted((e['kind'],e['to']['repo'],nodes[(e['to']['repo'],e['to']['id'])]['name'],e['provenance'])for e in edges if e['to']['repo']!='consumer')
        def target(exe,db,repo='supplier'):
            for fn,k in [('checkout','calls'),('capture','references')]:assert links(exe,db,k,fn)==([] if repo is None else [(k,repo,'settleInvoice','scip')]),links(exe,db,k,fn)
        for root,repo,artifact in objs:run(old,db,repo,['index',root,'--scip',artifact])
        run(old,db,'consumer',['index',app,'--scip',c]);target(old,db)
        before=snapshot(db);oldrefusal=run(old,db,'consumer',['sync',app,'--scip',mixed],False);assert 'empty' in oldrefusal.lower(),oldrefusal;assert snapshot(db)==before
        for root,repo,artifact in objs:run(new,db,repo,['sync',root,'--scip',artifact])
        accepted=run(new,db,'consumer',['sync',app,'--scip',mixed]);assert accepted['published'] and accepted['scip']['documents']==2,accepted;stable=snapshot(db);target(new,db)
        repeat=run(new,db,'consumer',['sync',app,'--scip',mixed]);assert not repeat['published'] and snapshot(db)==stable
        fresh=w/'fresh.db'
        for root,repo,artifact in objs:run(new,fresh,repo,['index',root,'--scip',artifact])
        run(new,fresh,'consumer',['index',app,'--scip',mixed]);assert snapshot(fresh)==stable;target(new,fresh)
        empty=w/'empty';empty.mkdir();(empty/'shard.scip').write_bytes(b'')
        def refuse(label,args,need):
            e=run(new,db,'consumer',['sync',app,*args],False);assert need.lower() in e.lower(),(label,e);assert snapshot(db)==stable;target(new,db);return label
        neg=[]
        for label,args,need in [('missing',['--scip',w/'missing.scip'],'no such file'),('present-empty-only',['--scip',mixed,'--scip',empty],'no SCIP data'),('explicit-empty',['--scip',mixed,'--scip',mixed/'empty.scip'],'no SCIP data'),('missing-previous-document',['--scip',partial],'previously SCIP-covered'),('no-artifact',[],'previous snapshot has SCIP')]:neg.append(refuse(label,args,need))
        (mixed/'bad.scip').write_bytes(b'\x80');neg.append(refuse('malformed-positive',['--scip',mixed],'invalid SCIP protobuf'));(mixed/'bad.scip').unlink()
        shutil.copy(l2,mixed/'conflict.scip');neg.append(refuse('conflicting-document',['--scip',mixed],'conflicting SCIP documents'));(mixed/'conflict.scip').unlink()
        if os.name=='posix':
            (mixed/'shadow.scip').symlink_to(empty/'shard.scip');neg.append(refuse('symlinked-empty-peer',['--scip',mixed],'redirected'));(mixed/'shadow.scip').unlink()
        run(new,db,'same-version-fork',['index',lib,'--scip',l1]);target(new,db,None)
        return dict(previous_sha256=sha(old),candidate_sha256=sha(new),driver_sha256=sha(__file__),compiler_driver_sha256=sha(H.parent/'scip19/produce.py'),compiler=cc,artifact_sha256={f.name:sha(f)for f in arts.iterdir()},supplier_symbols=[r[3]for r in stable[1] if r[0]in {'supplier','other-version'} and 'settleInvoice' in r[3]],same_input_previous_refused_mixed=('empty' in oldrefusal),accepted=dict(published=accepted['published'],documents=accepted['scip']['documents']),repeat_published=repeat['published'],fresh_equals_warm=True,confirmed_failure_preserves_graph=neg,versioned_call_and_function_value=True,duplicate_exact_version_suppressed=True)
if __name__=='__main__':
    old,new,deps,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);m=measure(old,new,deps);out.write_text(json.dumps(m,indent=2)+'\n');print({k:v for k,v in m.items() if k not in ('artifact_sha256','compiler')})
