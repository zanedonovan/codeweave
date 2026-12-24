"""Public checkout graph and exact stored source evidence; no deployed mobile runtime."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tempfile

H=Path(__file__).resolve().parent
MODULE='android/bridge/BluetoothModule.kt'
PROVIDER='android/bridge/BluetoothPackage.java'
KT=(H/'fixture'/MODULE).read_text()
JAVA=(H/'fixture'/PROVIDER).read_text()
JS=(H/'fixture/index.ts').read_text()
PKG=(H/'fixture/package.json').read_text()
WANT={('scan','startScan'),('stop','stopScan')}


def sha(p):
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()


def field(n,b):
    def var(v):return bytes([v]) if v<128 else bytes([128+(v&127)])+var(v>>7)
    return var(n*8+2)+var(len(b))+b


def measure(old,new,stage=False,baseline=False):
    old,new=(Path(p).resolve() for p in (old,new))
    a,b=sha(old),sha(new)
    checks=[]
    observations={}
    with tempfile.TemporaryDirectory(prefix='rn28-') as name:
        d=Path(name);root=d/'project';shutil.copytree(H/'fixture',root)
        def put(f,text):
            p=root/f;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(text)
        def cmd(exe,db,*args):
            env=dict(os.environ)
            if exe==old:env['LLVM_PROFILE_FILE']=os.devnull
            r=subprocess.run([exe,'--repo','r','--json','--db',db,*args],env=env,capture_output=True,timeout=60)
            assert r.returncode==0,r.stderr.decode(errors='replace')[-1000:]
            return json.loads(r.stdout)
        def sql(db,query,params=()):
            with sqlite3.connect(db.as_uri()+'?mode=ro',uri=True)as cx:
                return cx.execute(query,params).fetchall()
        def graph(db):
            return sql(db,'select path,data from file where repo=\'r\' order by path')
        def check(name,condition):
            assert condition,name
            checks.append(name)
        def observed(exe,db):
            nodes=sql(db,"select j.value from file f,json_each(f.data,'$.nodes') j where f.repo='r'")
            raw_nodes=[json.loads(v) for (v,) in nodes]
            unique={n['id']:(n['name'],n['filePath'],n['startLine'],n['startColumn'],n['qualifiedName']) for n in raw_nodes}
            assert len(unique)==len(raw_nodes)
            assert set(unique)=={i for (i,) in sql(db,"select id from node where repo='r'")}
            raw=sql(db,"""select j.value from file f,json_each(f.data,'$.edges') j where f.repo='r'
                           and json_extract(j.value,'$.kind')='calls'""")
            found={}
            for (value,) in raw:
                e=json.loads(value)
                s,t=unique.get(e['source']),unique.get(e['target'])
                if not s or not t or s[1]!='index.ts' or t[1]!=MODULE or t[0] not in ('startScan','stopScan'):
                    continue
                key=(s[0],t[0]);assert key not in found
                outer=cmd(exe,db,'impact',e['target'],'--depth','1')
                assert not outer['truncated'] and outer['root']['id']==e['target']
                assert any(x['from']['id']==e['source'] and x['to']['id']==e['target'] and x['kind']=='calls'
                           and x['line']==e['line'] and x['column']==e['column'] for x in outer['edges'])
                found[key]={'source_id':e['source'],'target_id':e['target'],'source_name':s[0],
                            'target_name':t[0],'target_path':t[1],'target_line':t[2],
                            'target_column':t[3],'target_qualified_name':t[4],
                            'line':e['line'],'column':e['column'],'metadata':e['metadata'],
                            'provenance':e['provenance']}
            return found
        def exact(exe,db,want,name):
            got=observed(exe,db);check(name,set(got)==want)
            if exe==new and want:
                for v in got.values():
                    check(name+' '+v['source_name']+' exact source authority',
                          v['metadata'].get('basis')=='kotlin-explicit-legacy-factory'
                          and v['metadata'].get('runtimeVerified') is False
                          and v['metadata'].get('hostActivationVerified') is False
                          and v['provenance']=='heuristic'
                          and v['target_qualified_name']=='com.example::BluetoothModule::'+v['target_name'])
            observations[name]=[got[k]for k in sorted(got)]
        warm=d/'warm.db'
        original=cmd(old,warm,'index',root)
        exact(old,warm,set(),'old Kotlin explicit graph has no source call')
        if baseline:
            return dict(previous_cli_sha256=a,fixture_sha256=fixture_hashes(),driver_sha256=sha(__file__),
                        checks=checks,observations=observations,scope='Actual prior public baseline only.')
        if stage:
            warm=d/'stage.db';update=cmd(new,warm,'index',root)
        else:
            pinned=sqlite3.connect(warm.as_uri()+'?mode=ro',uri=True)
            pinned.execute('BEGIN')
            revision=pinned.execute("select revision from repo where id='r'").fetchone()[0]
            assert revision==original['revision']
            update=cmd(new,warm,'sync',root)
            check('same source upgrade publishes',update['published'] and update['revision']!=revision
                  and not update['sourceChanges']['modified'])
            check('old reader pinned',pinned.execute("select revision from repo where id='r'").fetchone()[0]==revision)
            pinned.close()
        exact(new,warm,WANT,'new Kotlin explicit graph')
        cold=d/'fresh.db';fresh=cmd(new,cold,'index',root)
        check('initial fresh exact',update['revision']==fresh['revision'] and graph(warm)==graph(cold))
        repeat=cmd(new,warm,'sync',root)
        check('initial no-op',not repeat['published'] and repeat['extracted']==0)
        def transition(label,want,args=(),removed=False):
            u=cmd(new,warm,'sync',root,*args,*(['--no-scip-guard'] if removed else []))
            independent=d/(label+'.db');f=cmd(new,independent,'index',root,*args)
            check(label+' warm/fresh',u['revision']==f['revision'] and graph(warm)==graph(independent))
            exact(new,warm,want,label)
        (root/PROVIDER).unlink();transition('factory_removed',set())
        put(PROVIDER,JAVA.replace("new BluetoothModule(ctx)","new other.BluetoothModule(ctx)"))
        transition('wrong_factory_fqn',set());put(PROVIDER,JAVA);transition('factory_restored',WANT)
        for label,text in [
            ('wrong_annotation_import',KT.replace('com.facebook.react.bridge.ReactMethod','fake.ReactMethod')),
            ('wrong_native_name',KT.replace('BluetoothManager','Other')),
            ('internal_classfile_name',KT.replace('@ReactMethod fun startScan','@ReactMethod internal fun startScan')),
            ('reflected_name_collision',KT.replace('@ReactMethod fun startScan','@ReactMethod @JvmName("stopScan") fun startScan')),
            ('reflected_name_collision_escaped',KT.replace('@ReactMethod fun startScan','@ReactMethod @`JvmName`("stopScan") fun startScan')),
            ('reflected_name_collision_qualified_trivia',KT.replace('@ReactMethod fun startScan','@ReactMethod @kotlin.jvm . JvmName("stopScan") fun startScan')),
            ('suspend_signature',KT.replace('@ReactMethod fun startScan','@ReactMethod suspend fun startScan')),
        ]:
            put(MODULE,text);transition(label, {('stop','stopScan')} if label in ('internal_classfile_name','suspend_signature') else set())
        put(MODULE,KT);transition('module_restored',WANT)
        put('package.json',PKG.replace('0.74.0','0.73.0'));transition('wrong_version',set());put('package.json',PKG)
        put('package.json','{"dependencies":{"react-native":"0.73.0","react-native":"0.74.0"}}');transition('duplicate_manifest_key',set());put('package.json',PKG)
        put('android/package.json','{}');transition('nested_project_boundary',set());(root/'android/package.json').unlink()
        put('index.ts',JS.replace("'react-native'","'fake-rn'"));transition('unrelated_js_import',set());put('index.ts',JS)
        for label,path,text in [
           ('duplicate_provider_fqn','DuplicateProvider.java','package com.example; class BluetoothPackage {}\n'),
           ('dynamic_module_identity','Dynamic.kt',KT.replace('BluetoothModule','Other').replace('"BluetoothManager"','"Bluetooth" + "Manager"')),
           ('unsupported_kotlin_factory','OtherProvider.kt','package com.example\nimport com.facebook.react.ReactPackage\nimport com.facebook.react.bridge.NativeModule\nimport com.facebook.react.bridge.ReactApplicationContext\nimport com.facebook.react.uimanager.ViewManager\nclass OtherProvider : ReactPackage {\n override fun `createNativeModules`(ctx: ReactApplicationContext): List<NativeModule> = listOf(BluetoothModule(ctx))\n override fun createViewManagers(ctx: ReactApplicationContext): List<ViewManager<*, *>> = emptyList()\n}\n'),
           ('same_fqn_backtick','Duplicate.kt','package com.example\nclass `BluetoothModule` {}\n'),
           ('record_competing_fqn','Duplicate.java','package com.example; record BluetoothModule(int v) {}\n'),
           ('local_sdk_replacement','SdkFake.kt','package com.facebook.react.bridge\nannotation class ReactMethod\n'),
           ('ineligible_factory_competitor','OtherPackage.java',JAVA.replace('BluetoothPackage','OtherPackage').replace('Collections.singletonList','List.of')),
           ('ineligible_module_competitor','Other.kt',KT.replace('BluetoothModule','Other').replace('class Other','open class Other')),
        ]:
            put(path,text);transition(label,set())
            if label=='ineligible_module_competitor':
                proof=d/'authority.scip';proof.write_bytes(field(2,field(1,path.encode())+field(5,text.encode())+bytes([48,1])))
                transition('covered_competitor',set(),('--scip',proof))
                (root/path).unlink();transition(label+'_removed',WANT,removed=True)
            else:
                (root/path).unlink();transition(label+'_removed',WANT)
        for i,path in enumerate((MODULE,PROVIDER,'index.ts')):
            proof=d/'authority.scip';proof.write_bytes(field(2,field(1,path.encode())+field(5,(root/path).read_bytes())+bytes([48,1])))
            transition('covered_endpoint_'+str(i),set(),('--scip',proof))
            transition('removed_coverage_'+str(i),WANT,removed=True)
        check('binary identities unchanged',a==sha(old) and b==sha(new))
    return dict(previous_cli_sha256=a,candidate_cli_sha256=b,fixture_sha256=fixture_hashes(),driver_sha256=sha(__file__),stage=stage,
                checks=checks,observations=observations,
                scope='Actual public CLI impact and persisted exact source-call evidence. Synthetic coverage documents are separate authority controls; no Android runtime or host activation.')


def fixture_hashes():
    return {str(p.relative_to(H/'fixture')):sha(p) for p in sorted((H/'fixture').rglob('*')) if p.is_file()}


if __name__=='__main__':
    p=argparse.ArgumentParser()
    for arg in ('old','new','out'):p.add_argument(arg,type=Path)
    p.add_argument('--stage',action='store_true');p.add_argument('--baseline',action='store_true')
    a=p.parse_args()
    o=measure(a.old,a.new,a.stage,a.baseline)
    a.out.write_text(json.dumps(o,indent=2)+'\n')
    print(len(o['checks']), 'public source observations')
