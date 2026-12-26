"""Synthetic role, SQL/metadata and checkpoint controls; never runtime parity evidence."""
import json,shutil,subprocess,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
import fresh_runtime_matrix as F
import framework_archive_profiles as S
import graph_archive_profiles as G
class FrameworkArchive(unittest.TestCase):
    def test_exact_profiles_existing_archive_role(self):
        p=S.profiles()
        self.assertEqual([x['count'] for x in p.values()],[23,10,8,14,14])
        keys={(f,n) for v in p.values() for f,ls in v['sites'].items() for n in ls}
        self.assertEqual(len(keys),69)
        for family in (G.profiles(),{k:v for k,v in F.PROFILES.items() if k not in p and 'sites' in v}):
            self.assertFalse(keys & {(f,n) for v in family.values() for f,ls in v['sites'].items() for n in ls})
        for name in p:
            self.assertTrue(F.is_graph(name));self.assertFalse(F.is_probe(name))
            self.assertEqual(F.binding_key(name),'member')
            self.assertEqual(F.binding_hash(name,{'member_sha256':'5'*64}),'5'*64)
            with self.assertRaises((ValueError,KeyError)):F.binding_hash(name,{'probe_sha256':'5'*64,'scope':'candidate-core-query-probe'})
        bad=dict(S.SHARDS);bad['framework-project-graph']=bad['php-property-graph']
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
            observed,bundles=F.collect(None,None,{}, {}, {}, prior,checkpoint=lambda o,b:checkpoints.append((dict(o),tuple(b))))
        self.assertEqual(observed,prior|accepted)
        self.assertEqual(set(bundles),set(selected))
        self.assertEqual(len(checkpoints),5)
        self.assertEqual(checkpoints[0][0],prior)
        self.assertTrue(all(o==prior|accepted for o,_ in checkpoints[1:]))
        self.assertEqual(bundles[first]['status'],'rejected')
    def test_source_pin_refuses_before_node_execution(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);d=root/'__tests__';d.mkdir();(d/'cfml-inheritance-resolution.test.ts').write_text('unreviewed')
            with self.assertRaises(ValueError):F.graph_audit('cfml-inheritance-graph',root,Path('/nonexistent/node'))
    def test_correlated_sql_uses_actual_metadata_and_fails_closed(self):
        node=shutil.which('node')
        self.assertIsNotNone(node)
        with tempfile.TemporaryDirectory() as work:
            root=Path(work)
            sources={'adapter.mjs':F.HERE/'framework_archive_adapter.mjs','graph-base.mjs':F.HERE/'graph_archive_adapter.mjs','resolution-base.mjs':F.V/'resolution_bodies/adapter.mjs'}
            for dest,source in sources.items():shutil.copyfile(source,root/dest)
            r=subprocess.run([node,'--input-type=module','-e',SQL_CONTROL,str(root/'adapter.mjs')],capture_output=True,timeout=30)
            self.assertEqual(r.returncode,0,r.stderr.decode())
            self.assertEqual(json.loads(r.stdout),{'sql':'synthetic controls passed'})
SQL_CONTROL=r"""
import assert from 'node:assert/strict';
import {pathToFileURL} from 'node:url';
import {DatabaseSync} from 'node:sqlite';
const {originalQuery}=await import(pathToFileURL(process.argv[1]));
const db=new DatabaseSync(':memory:');
db.exec(`CREATE TABLE node(repo TEXT,id TEXT,name TEXT,kind TEXT,path TEXT,qname TEXT,data TEXT);
CREATE TABLE edge(repo TEXT,src TEXT,dst TEXT,kind TEXT,line INTEGER,col INTEGER,provenance TEXT);
CREATE TABLE file(repo TEXT,path TEXT,data TEXT);`);
function node(repo,id,name,kind,path,qname){
 db.prepare('INSERT INTO node VALUES(?,?,?,?,?,?,?)').run(repo,id,name,kind,path,qname,JSON.stringify({id,name,kind,filePath:path,qualifiedName:qname}));
}
node('r','a','run','method','a.c','A::run');node('r','b','right','method','b.c','B::right');
node('other','a','decoy','method','x.c','X::decoy');
const ordinary={source:'a',target:'b',kind:'calls',line:13,column:37,provenance:'heuristic',metadata:{synthesizedBy:'fn-pointer-dispatch',via:'table.run',runtimeVerified:false}};
function raw(edges){db.prepare('DELETE FROM file WHERE repo=?').run('r');db.prepare('INSERT INTO file VALUES(?,?,?)').run('r','a.c',JSON.stringify({edges}));}
raw([ordinary]);
db.prepare('INSERT INTO file VALUES(?,?,?)').run('other','x.c',JSON.stringify({edges:[{...ordinary,metadata:{synthesizedBy:'fn-pointer-dispatch',via:'foreign'}}]}));
const put=()=>db.prepare('INSERT INTO edge VALUES(?,?,?,?,?,?,?)').run('r','a','b','calls',13,37,'heuristic');
put();
const g={sql:(q,...args)=>db.prepare(q).all(...args)};
const q="SELECT s.name src, t.name tgt, json_extract(e.metadata,'$.via') via FROM edges e JOIN nodes s ON s.id = e.source JOIN nodes t ON t.id = e.target WHERE json_extract(e.metadata,'$.synthesizedBy') = 'fn-pointer-dispatch'";
const actual=v=>JSON.parse(JSON.stringify(v));
assert.deepEqual(actual(originalQuery(g,q)),[{src:'run',tgt:'right',via:'table.run'}]);
const m="SELECT s.name src, t.name tgt, t.qualified_name tgtQn FROM edges e JOIN nodes s ON s.id = e.source JOIN nodes t ON t.id = e.target WHERE e.kind = 'calls' AND t.kind = 'method'";
assert.deepEqual(actual(originalQuery(g,m)),[{src:'run',tgt:'right',tgtQn:'B::right'}]);
assert.throws(()=>originalQuery(g,q+'; DELETE FROM edge'),/unsupported original SQL/);
assert.throws(()=>originalQuery(g,q,['extra']),/unsupported original SQL/);
raw([{...ordinary,provenance:'scip'}]);assert.throws(()=>originalQuery(g,q),/raw edge corroboration/);
raw([ordinary,ordinary]);assert.throws(()=>originalQuery(g,q),/raw edge corroboration/);
raw([ordinary]);put();assert.throws(()=>originalQuery(g,q),/duplicate normalized/);
db.exec("DELETE FROM edge WHERE rowid=(SELECT max(rowid) FROM edge)");
db.exec("UPDATE node SET qname='wrong' WHERE repo='r' AND id='b'");assert.throws(()=>originalQuery(g,q),/node mismatch/);
db.exec("UPDATE node SET qname='B::right' WHERE repo='r' AND id='b'");
db.exec("DELETE FROM node WHERE repo='r' AND id='b'");assert.throws(()=>originalQuery(g,q),/missing edge endpoint/);
db.close();
console.log(JSON.stringify({sql:'synthetic controls passed'}));
"""
