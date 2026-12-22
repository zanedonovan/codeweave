#!/usr/bin/env python3
"""Read the actual Node/Vuex and original, baseline, candidate CLI outcomes on pinned literals."""
import argparse, hashlib, json, os, subprocess, sys, tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent/"quality"))
from framework_matrix import PIN,read
FIX=HERE.parents[1]/"crates/indexer/tests/fixtures/vuex_collections"
NAMES={"login","logout","SET_TOKEN","fetchMenu","setName","upperName","getList","pushItem"}
def sha(b):return hashlib.sha256(b).hexdigest()
def runtime(package,files,root_spread=False):
    with tempfile.TemporaryDirectory() as w:
        p=Path(w)
        # Keep userModule.js byte-for-byte unchanged. Node ESM requires the
        # exact specifier supplied by this fixture: write auth-utils WITHOUT suffix.
        (p/"userModule.js").write_text(files["userModule.js"])
        (p/"auth-utils").write_text(files["auth-utils.js"])
        (p/"package.json").write_text('{"type":"module"}')
        witness="""import {createRequire} from 'node:module';import module from './userModule.js';
const req=createRequire(import.meta.url), pkg=process.argv[2];if(req(pkg+'/package.json').version!=='4.1.0')throw new Error('need vuex 4.1.0');
const {createStore}=req(pkg); const store=createStore({state:{token:'root untouched'},mutations:{SET_TOKEN(s,v){s.token=v}}, modules:{account:module}});
const called=[]; store.subscribe(m=>called.push(m.type)); store.commit('account/SET_TOKEN','present'); called.length=0;
await store.dispatch('account/logout'); console.log(JSON.stringify({mutationTypes:called,account:store.state.account.token,root:store.state.token}));"""
        (p/"witness.mjs").write_text(witness)
        value=json.loads(subprocess.check_output(["node",p/"witness.mjs",package],text=True))
        expected=({"mutationTypes":["SET_TOKEN"],"account":"present","root":"spread payload"} if root_spread else
                  {"mutationTypes":["account/SET_TOKEN"],"account":"","root":"root untouched"})
        assert value==expected,value
        return {"version":"4.1.0","userModule_sha256":sha(files["userModule.js"].encode()),"caller_sha256":sha(witness.encode()),"registered_as":"account","observed":value}
def observe(files,up,bins):
    with tempfile.TemporaryDirectory() as w:
        p=Path(w);src=p/"source";src.mkdir();env=dict(os.environ,HOME=w,XDG_CONFIG_HOME=w,LLVM_PROFILE_FILE=str(p/"cli-%p.profraw"),SPANNERCG_NO_DAEMON="1",SPANNERCG_WORKERS="2",SPANNERCG_KERNEL="0")
        for path,body in files.items():(src/path).write_text(body)
        result={}
        for key,b in [*bins.items(),("original",up/"dist/bin/codegraph.js")]:
            rust=key!="original"; db=p/(key+".sqlite") if rust else src/".spannercg/spannercg.db"
            cmd=[b,"--db",db,"--repo","sample","index",src] if rust else ["node",b,"index",src,"--quiet"]
            subprocess.run(cmd,env=env,check=True,capture_output=True,timeout=90)
            graph,_,nodes=read(db,rust)
            result[key]={"functions":sorted(v for v in nodes if v[1]=="function" and v[2] in NAMES|{"run","doThing","doOther"}),
                         "edges":sorted(e for e in graph if e[0][2] in ("login","logout") and e[2][2] in ("SET_TOKEN","persistToken") and e[1]=="calls")}
        return result
def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument("upstream",type=Path);parser.add_argument("--baseline",type=Path,required=True);parser.add_argument("--binary",type=Path,required=True);parser.add_argument("--vuex",type=Path,required=True);parser.add_argument("--out",type=Path,required=True);a=parser.parse_args()
    up=a.upstream.resolve();bins={"baseline":a.baseline.resolve(),"candidate":a.binary.resolve()}
    assert subprocess.check_output(["git","-C",up,"rev-parse","HEAD"],text=True).strip()==PIN
    inputs=json.loads(subprocess.check_output(["node",HERE.parent/"quality/original_fixtures.cjs",up,"--native-and-app"]))
    stock=json.loads((FIX/"store.json").read_text());plain=json.loads((FIX/"plain.json").read_text())
    assert all(any(v["suite"]=="vue-store-extraction.test.ts" and v["files"]==f for v in inputs) for f in [stock,plain])
    def changed(before,after):
        files=dict(stock);files["userModule.js"]=files["userModule.js"].replace(before,after);assert files!=stock;return files
    cases={"literal-store":stock,"literal-plain":plain,"controlled-root":changed("commit('SET_TOKEN', '');","commit('SET_TOKEN','',{root:true});"),"controlled-foreign":changed("commit('SET_TOKEN', '');","foreign.commit('SET_TOKEN','');"),"controlled-mutation-replaced":changed("export default","mutations.SET_TOKEN=foreign;\nexport default")}
    spread=changed("commit('SET_TOKEN', '');","const rest=['spread payload',{root:true}]; commit('SET_TOKEN', ...rest);")
    cases["controlled-spread-root"]=spread
    digest=lambda:{k:sha(p.read_bytes()) for k,p in bins.items()}
    out={"upstream":PIN,"binary_sha256":digest(),"scope":"Real CLIs over same literal or controlled input; selected function names and raw edges by natural endpoints. Vuex execution separately registers only the stated fixture; it is not proof of installation elsewhere.","runtime":{"literal":runtime(a.vuex.resolve(),stock),"controlled_spread_root":runtime(a.vuex.resolve(),spread,True)},"cases":{}}
    for key,files in cases.items():
        obs=observe(files,up,bins)
        targets=lambda v:{(s[2],d[2]) for s,k,d in v["edges"]}
        if key=="literal-store":
            assert {n[2] for n in obs["candidate"]["functions"]}==NAMES
            assert targets(obs["candidate"])=={("login","persistToken"),("logout","SET_TOKEN")}
            assert targets(obs["baseline"])=={("login","persistToken")}
        elif key=="literal-plain":assert [v[2] for v in obs["candidate"]["functions"]]==["run"] and not obs["candidate"]["edges"]
        else:assert ("logout","SET_TOKEN") not in targets(obs["candidate"])
        out["cases"][key]={"input_sha256":{k:sha(v.encode()) for k,v in files.items()},"outcomes":obs}
        print(key,{k:sorted(targets(v)) for k,v in obs.items()},flush=True)
    assert digest()==out["binary_sha256"];a.out.write_text(json.dumps(out,indent=2)+"\n")
if __name__=="__main__":main()
