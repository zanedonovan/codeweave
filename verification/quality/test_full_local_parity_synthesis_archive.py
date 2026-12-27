"""Synthetic role, SQL/metadata and checkpoint controls; never runtime parity evidence."""
import json,shutil,subprocess,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
import fresh_runtime_matrix as F
import synthesis_archive_profiles as S
import graph_archive_profiles as G
class SynthesisArchive(unittest.TestCase):
    def test_exact_profiles_existing_archive_role(self):
        p=S.profiles()
        self.assertEqual([x['count'] for x in p.values()],[22,14,7,7,5,7])
        keys={(f,n) for v in p.values() for f,ls in v['sites'].items() for n in ls}
        self.assertEqual(len(keys),62)
        self.assertEqual(p['synthesis-field-framework-graph']['sites'],{'ts-field-classification':[43,116,143],'drupal':[555],'gin-middleware-chain':[36],'goframe':[33,130]})
        for family in (G.profiles(),{k:v for k,v in F.PROFILES.items() if k not in p and 'sites' in v}):
            self.assertFalse(keys & {(f,n) for v in family.values() for f,ls in v['sites'].items() for n in ls})
        for name in p:
            self.assertTrue(F.is_graph(name));self.assertTrue(F.is_synthesis(name));self.assertFalse(F.is_probe(name))
            self.assertEqual(F.binding_key(name),'member')
            self.assertEqual(F.binding_hash(name,{'member_sha256':'5'*64}),'5'*64)
            with self.assertRaises((ValueError,KeyError)):F.binding_hash(name,{'probe_sha256':'5'*64,'scope':'candidate-core-query-probe'})
        bad=dict(S.SHARDS);bad['synthesis-state-graph']=bad['synthesis-jvm-graph']
        with patch.object(S,'SHARDS',bad),self.assertRaises(ValueError):S.profiles()
    def test_independent_archive_failure_keeps_prior_and_later(self):
        prior={('already-paired',1):{'native_raw':'passed'}}
        selected=S.profiles()
        first=next(iter(selected));second=list(selected)[1]
        accepted={('synthetic-later',2):{'native_raw':'failed'}}
        checkpoints=[]
        def measure(profile,*args):
            if profile!=second:raise ValueError('synthetic refusal')
            return {'profile':profile,'status':'complete'}
        def validate(bundle,**kwargs):
            if bundle['status']!='complete':raise ValueError('synthetic no credit')
            return accepted,{}
        with patch.object(F,'PROFILES',selected),patch.object(F,'measure',side_effect=measure),patch.object(F,'validate',side_effect=validate):
            observed,bundles=F.collect_synthesis(None,None,{}, {}, {}, prior,checkpoint=lambda o,b:checkpoints.append((dict(o),tuple(b))))
        with patch.object(F,'PROFILES',selected),patch.object(F,'measure',side_effect=AssertionError('must not run synthesis in old archive cohort')) as measure:
            self.assertEqual(F.collect(None,None,{}, {}, {},prior),(prior,{}))
            measure.assert_not_called()
        self.assertEqual(observed,prior|accepted)
        self.assertEqual(set(bundles),set(selected))
        self.assertEqual(len(checkpoints),6)
        self.assertEqual(checkpoints[0][0],prior)
        self.assertTrue(all(o==prior|accepted for o,_ in checkpoints[1:]))
        self.assertEqual(bundles[first]['status'],'rejected')
    def test_complete_registry_partitions_roles_and_preserves_every_checkpoint(self):
        # Expected roles come from independent profile registries, not the
        # collector's classification predicates. The four legacy profiles
        # are explicit and use the original archive subject.
        import extraction_shards,framework_archive_profiles,route_shards
        import source_utility_shards,core_query_shards,preparse_utility_shards,context_archive_profiles,graph_navigation_profiles,checkout_archive_profiles,public_mcp_profiles,import_catalog_profiles,scip_inspection_profiles
        roles=(
            (F.collect,{'receiver','value','project_policy','project_config'}|set(G.profiles())|set(framework_archive_profiles.profiles())),
            (F.collect_probe,set(extraction_shards.profiles())),
            (F.collect_route,set(route_shards.profiles())),
            (F.collect_utility,set(source_utility_shards.profiles())),
            (F.collect_core,set(core_query_shards.profiles())),
            (F.collect_preparse,set(preparse_utility_shards.profiles())),
            (F.collect_synthesis,set(S.profiles())),
            (F.collect_context,set(context_archive_profiles.profiles())),
            (F.collect_mixed,set(graph_navigation_profiles.profiles())),
            (F.collect_directory_scope,{checkout_archive_profiles.SCOPE_NAME}),
            (F.collect_checkout_sync,{checkout_archive_profiles.SYNC_NAME}),
            (F.collect_worktree,{checkout_archive_profiles.WORKTREE_NAME}),
            (F.collect_public_mcp,set(public_mcp_profiles.profiles())),
            (F.collect_import_catalog,set(import_catalog_profiles.profiles())),
            (F.collect_scip_inspection,set(scip_inspection_profiles.profiles())),
        )
        self.assertEqual(set().union(*(selected for _,selected in roles)),set(F.PROFILES))
        self.assertEqual(sum(len(selected) for _,selected in roles),len(F.PROFILES))
        prior={('already-paired',1):{'native_raw':'passed'}}
        for collect,selected in roles:
            with self.subTest(role=collect.__name__):
                order=[k for k in F.PROFILES if k in selected]
                if collect in (F.collect_context,F.collect_mixed,F.collect_directory_scope,F.collect_checkout_sync,F.collect_worktree):self.assertEqual(len(order),1)
                elif collect is F.collect_import_catalog:self.assertEqual(order,[import_catalog_profiles.NAME,import_catalog_profiles.CPP_NAME])
                else:self.assertGreaterEqual(len(order),2)
                accepted={k:{('synthetic-'+k,2):{'native_raw':'failed' if i==1 else 'passed'}}
                          for i,k in enumerate(order) if i not in (0,2)}
                expected=dict(prior)
                expectations=[]
                for k in order:
                    expected.update(accepted.get(k,{}))
                    expectations.append(dict(expected))
                start=dict(prior)
                checkpoints=[]
                def measure(profile,*args,**kwargs):
                    if profile==order[0]:
                        raise ValueError('synthetic transport refusal')
                    return {'profile':profile,'status':'complete'}
                def validate(bundle,**kwargs):
                    if bundle['profile'] not in accepted:
                        raise ValueError('synthetic no credit')
                    return accepted[bundle['profile']],{}
                with patch.object(F,'measure',side_effect=measure) as measured,patch.object(F,'validate',side_effect=validate) as validated:
                    extra={'scip_exe':Path('/synthetic/scip-probe')} if collect is F.collect_scip_inspection else {}
                    observed,bundles=collect(None,None,{}, {}, {}, prior,checkpoint=lambda o,b:checkpoints.append((dict(o),tuple(b))),**extra)
                # Check invocations outside the collector's exception handler:
                # an unwanted lane may be caught inside it, but never hidden here.
                self.assertEqual([call.args[0] for call in measured.call_args_list],order)
                self.assertEqual([call.kwargs['profile'] for call in validated.call_args_list],order)
                self.assertEqual(list(bundles),order)
                self.assertEqual([rows for rows,_ in checkpoints],expectations)
                self.assertEqual([names for _,names in checkpoints],[tuple(order[:i+1]) for i in range(len(order))])
                self.assertEqual(prior,start)
                self.assertEqual(observed,expectations[-1])
                self.assertEqual(bundles[order[0]]['status'],'rejected')
                self.assertEqual(bundles[order[0]]['error'],'synthetic transport refusal')
                for i,k in enumerate(order):
                    self.assertEqual('qualification_error' in bundles[k],i in (0,2))
                prior=observed

    def test_source_pin_refuses_before_node_execution(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);d=root/'__tests__';d.mkdir();(d/'arkts-resolution.test.ts').write_text('unreviewed')
            with self.assertRaises(ValueError):F.graph_audit('synthesis-arkts-graph',root,Path('/nonexistent/node'))
    def test_correlated_sql_uses_actual_metadata_and_fails_closed(self):
        node=shutil.which('node')
        self.assertIsNotNone(node)
        with tempfile.TemporaryDirectory() as work:
            root=Path(work)
            sources={'adapter.mjs':F.HERE/'synthesis_archive_adapter.mjs','graph-base.mjs':F.HERE/'graph_archive_adapter.mjs','resolution-base.mjs':F.V/'resolution_bodies/adapter.mjs','synthesis-contract.json':F.HERE/'synthesis_archive_contract.json'}
            for dest,source in sources.items():shutil.copyfile(source,root/dest)
            r=subprocess.run([node,'--input-type=module','-e',SQL_CONTROL,str(root/'adapter.mjs')],capture_output=True,timeout=30)
            self.assertEqual(r.returncode,0,r.stderr.decode())
            self.assertEqual(json.loads(r.stdout),{'sql':'synthetic controls passed'})
SQL_CONTROL=r"""
import assert from 'node:assert/strict';
import {pathToFileURL} from 'node:url';
import {DatabaseSync} from 'node:sqlite';
const {originalQuery,expoModulesResolver,fabricViewResolver,reactNativeBridgeResolver,drupalResolver,extractFromSource}=await import(pathToFileURL(process.argv[1]));
for(const deny of [expoModulesResolver,fabricViewResolver,reactNativeBridgeResolver,drupalResolver,extractFromSource])assert.throws(()=>deny(),/unselected resolver/);
const db=new DatabaseSync(':memory:');
db.exec(`CREATE TABLE node(repo TEXT,id TEXT,name TEXT,kind TEXT,path TEXT,qname TEXT,language TEXT,data TEXT);
CREATE TABLE edge(repo TEXT,src TEXT,dst TEXT,kind TEXT,line INTEGER,col INTEGER,provenance TEXT);
CREATE TABLE file(repo TEXT,path TEXT,data TEXT);`);
function node(repo,id,name,kind,path,qname,language='java',signature=null,docstring=null,metadata={}){
 db.prepare('INSERT INTO node VALUES(?,?,?,?,?,?,?,?)').run(repo,id,name,kind,path,qname,language,JSON.stringify({id,name,kind,filePath:path,qualifiedName:qname,language,signature,docstring,metadata}));
}
node('r','a','run','method','a.java','A::run');
node('r','b','right','method','b.java','B::right','java','String right()','Lombok-generated',{decorators:['lombok']});
node('r','c','Button','component','c.tsx','Button','tsx');
node('other','a','decoy','method','x.java','X::decoy');
const ordinary={source:'a',target:'b',kind:'calls',line:13,column:37,provenance:'heuristic',metadata:{synthesizedBy:'sidekiq-dispatch',via:'table.run',runtimeVerified:false}};
function raw(edges){db.prepare('DELETE FROM file WHERE repo=?').run('r');db.prepare('INSERT INTO file VALUES(?,?,?)').run('r','a.java',JSON.stringify({edges}));}
raw([ordinary]);
db.prepare('INSERT INTO file VALUES(?,?,?)').run('other','x.java',JSON.stringify({edges:[{...ordinary,metadata:{synthesizedBy:'sidekiq-dispatch',via:'foreign'}}]}));
const put=()=>db.prepare('INSERT INTO edge VALUES(?,?,?,?,?,?,?)').run('r','a','b','calls',13,37,'heuristic');
put();
const g={sql:(q,...args)=>db.prepare(q).all(...args)};
const q="SELECT s.name source, t.name target, t.file_path tf, json_extract(e.metadata,'$.via') via FROM edges e JOIN nodes s ON s.id = e.source JOIN nodes t ON t.id = e.target WHERE json_extract(e.metadata,'$.synthesizedBy') = 'sidekiq-dispatch'";
const actual=v=>JSON.parse(JSON.stringify(v));
assert.deepEqual(actual(originalQuery(g,q)),[{source:'run',target:'right',tf:'b.java',via:'table.run'}]);
const lombok="SELECT name, kind, decorators, docstring, signature FROM nodes";
const b=actual(originalQuery(g,lombok)).find(n=>n.name==='right');
assert.deepEqual(b,{name:'right',kind:'method',decorators:'["lombok"]',docstring:'Lombok-generated',signature:'String right()'});
const names="SELECT kind FROM nodes WHERE name=? ORDER BY kind";
assert.deepEqual(actual(originalQuery(g,names,['Button'])),[{kind:'component'}]);
const count="SELECT count(*) c FROM edges WHERE json_extract(metadata,'$.synthesizedBy') = 'sidekiq-dispatch'";
assert.equal(originalQuery(g,count,[],'get').c,1);
assert.throws(()=>originalQuery(g,count,[],'all'),/unsupported original SQL/);
assert.throws(()=>originalQuery(g,names,['notReviewed']),/unsupported original SQL/);
assert.throws(()=>originalQuery(g,names,[]),/unsupported original SQL/);
assert.throws(()=>originalQuery(g,q+'; DELETE FROM edge'),/unsupported original SQL/);
assert.throws(()=>originalQuery(g,q,['extra']),/unsupported original SQL/);
const one="SELECT id FROM nodes WHERE name='Button' AND kind='component'";
assert.equal(originalQuery(g,one,[],'get').id,'c');
node('r','d','Button','component','d.tsx','Button','tsx');
assert.throws(()=>originalQuery(g,one,[],'get'),/nonunique original SQL get/);
db.exec("DELETE FROM node WHERE repo='r' AND id='d'");
raw([{...ordinary,provenance:'scip'}]);assert.throws(()=>originalQuery(g,q),/raw edge corroboration/);
raw([ordinary,ordinary]);assert.throws(()=>originalQuery(g,q),/raw edge corroboration/);
raw([ordinary]);put();assert.throws(()=>originalQuery(g,q),/duplicate normalized/);
db.exec("DELETE FROM edge WHERE rowid=(SELECT max(rowid) FROM edge)");
db.exec("UPDATE node SET language='typescript' WHERE repo='r' AND id='b'");assert.throws(()=>originalQuery(g,q),/node mismatch/);
db.exec("UPDATE node SET language='java' WHERE repo='r' AND id='b'");
db.exec("DELETE FROM node WHERE repo='r' AND id='b'");assert.throws(()=>originalQuery(g,q),/missing edge endpoint/);
// Four new literal read-only queries. Metadata is actual stored evidence, even
// when absent; never reconstruct a route or registration label from endpoints.
node('r','b','right','method','b.java','B::right');
node('r','route','GET /test','route','api.go','GET /test','go');
const [gin,routeList,goEdges,goFiles]=["SELECT s.name source_name, s.kind source_kind, t.name target_name, json_extract(e.metadata,'$.via') via, json_extract(e.metadata,'$.registeredAt') registeredAt FROM edges e JOIN nodes s ON s.id = e.source JOIN nodes t ON t.id = e.target WHERE json_extract(e.metadata,'$.synthesizedBy') = 'gin-middleware-chain'","SELECT name FROM nodes WHERE kind='route' ORDER BY name","SELECT json_extract(e.metadata,'$.route') route, json_extract(e.metadata,'$.requestType') reqType, e.kind, t.name target_name, t.kind target_kind FROM edges e JOIN nodes t ON t.id = e.target WHERE json_extract(e.metadata,'$.synthesizedBy') = 'goframe-route' ORDER BY route","SELECT json_extract(e.metadata,'$.route') route, t.file_path handler_file FROM edges e JOIN nodes t ON t.id = e.target WHERE json_extract(e.metadata,'$.synthesizedBy') = 'goframe-route' ORDER BY route"];
raw([{...ordinary,metadata:{synthesizedBy:'gin-middleware-chain',via:'observed',registeredAt:'input.go:19'}}]);
assert.deepEqual(actual(originalQuery(g,gin)),[{source_name:'run',source_kind:'method',target_name:'right',via:'observed',registeredAt:'input.go:19'}]);
raw([{...ordinary,metadata:{synthesizedBy:'gin-middleware-chain'}}]);
assert.deepEqual(actual(originalQuery(g,gin)),[{source_name:'run',source_kind:'method',target_name:'right',via:null,registeredAt:null}]);
db.exec("DELETE FROM edge WHERE repo='r'");
db.prepare('INSERT INTO edge VALUES(?,?,?,?,?,?,?)').run('r','route','b','calls',13,37,'heuristic');
const routeEdge={...ordinary,source:'route'};
raw([{...routeEdge,metadata:{synthesizedBy:'goframe-route',route:'GET /test',requestType:'ActualReq'}}]);
assert.deepEqual(actual(originalQuery(g,routeList)),[{name:'GET /test'}]);
assert.deepEqual(actual(originalQuery(g,goEdges)),[{route:'GET /test',reqType:'ActualReq',kind:'calls',target_name:'right',target_kind:'method'}]);
assert.deepEqual(actual(originalQuery(g,goFiles)),[{route:'GET /test',handler_file:'b.java'}]);
raw([{...routeEdge,metadata:{synthesizedBy:'goframe-route',route:'GET /test'}}]);
assert.equal(originalQuery(g,goEdges)[0].reqType,null);
assert.throws(()=>originalQuery(g,goEdges.replace('requestType','unknown')),/unsupported original SQL/);
assert.throws(()=>originalQuery(g,gin,[],'get'),/unsupported original SQL/);
db.close();
console.log(JSON.stringify({sql:'synthetic controls passed'}));
"""
