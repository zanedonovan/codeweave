import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import {DatabaseSync} from 'node:sqlite';
import {CodeGraph,DatabaseConnection} from './adapter.mjs';
const project=fs.mkdtempSync(path.join(os.tmpdir(),'graph-adapter-control-'));
const cg=CodeGraph.initSync(project);
const raw={source:'a',target:'b',kind:'imports',line:1,column:2,provenance:'tree-sitter',metadata:{basis:'source-import'}};
const nodes=[
  {id:'a',name:'page.php',qualifiedName:'src/page.php',kind:'file',filePath:'src/page.php',language:'php',startLine:1,endLine:2,metadata:{}},
  {id:'b',name:'lib.php',qualifiedName:'src/lib.php',kind:'file',filePath:'src/lib.php',language:'php',startLine:1,endLine:2,metadata:{}}
];
function modify(f) {
  cg.db?.close();cg.db=null;
  const db=new DatabaseSync(cg.path);
  try{f(db);}finally{db.close();}
}
function setRaw(edges){modify(db=>db.prepare("UPDATE file SET data=? WHERE repo='r'").run(JSON.stringify({edges})));}
const select="select dst.kind as dstKind, dst.file_path as dstPath from edges e join nodes src on e.source = src.id join nodes dst on e.target = dst.id where e.kind = 'imports' and src.kind = 'file' and src.file_path = 'src/page.php'";
try {
  modify(db=>{
    db.exec("CREATE TABLE file(repo TEXT,path TEXT,data TEXT);CREATE TABLE node(repo TEXT,id TEXT,path TEXT,name TEXT,kind TEXT,data TEXT);CREATE TABLE edge(repo TEXT,src TEXT,dst TEXT,kind TEXT,line INTEGER,col INTEGER,provenance TEXT)");
    db.prepare("INSERT INTO file VALUES('r','src/page.php',?)").run(JSON.stringify({edges:[raw]}));
    db.prepare("INSERT INTO file VALUES('foreign','src/page.php',?)").run(JSON.stringify({edges:[raw]}));
    for(const n of nodes)db.prepare("INSERT INTO node VALUES('r',?,?,?,?,?)").run(n.id,n.filePath,n.name,n.kind,JSON.stringify(n));
    db.exec("INSERT INTO edge VALUES('r','a','b','imports',1,2,'tree-sitter');INSERT INTO edge VALUES('foreign','a','b','imports',1,2,'tree-sitter')");
  });
  assert.deepEqual(cg.getOutgoingEdges('a'),[raw]);
  assert.deepEqual(cg.getIncomingEdges('b'),[raw]);
  assert.deepEqual(cg.getNodesByName('lib.php'),[{...nodes[1],metadata:undefined}].map(({metadata,...fields})=>fields));
  const bridge=DatabaseConnection.open(path.join(project,'.spannercg','spannercg.db')).getDb();
  assert.deepEqual(bridge.prepare(select).all(),[{dstKind:'file',dstPath:'src/lib.php'}]);
  assert.throws(()=>bridge.prepare("SELECT * FROM node"),/unsupported SQL fixture query/);
  assert.throws(()=>bridge.prepare(select).all(1),/unexpected SQL arguments/);
  assert.throws(()=>DatabaseConnection.open(path.join(project,'other','spannercg.db')),/unregistered SQL fixture root/);
  const ref=(id)=>({repo:'r',id});
  const brief=n=>({...n,repo:'r'});
  const result={root:brief(nodes[1]),nodes:[brief(nodes[0])],edges:[{from:ref('a'),to:ref('b'),kind:'imports',line:1,column:2,provenance:'tree-sitter'}],truncated:false};
  assert.deepEqual(cg.walk(result,'b').edges,[raw]);
  assert.throws(()=>cg.walk({...result,root:{...result.root,name:'wrong'}},'b'),/root not corroborated/);
  assert.throws(()=>cg.walk({...result,truncated:true},'b'),/incomplete/);
  assert.throws(()=>cg.walk({...result,edges:[{...result.edges[0],from:{repo:'foreign',id:'a'}}]},'b'),/foreign public edge/);
  for(const rows of [[],[raw,raw],[{...raw,provenance:'heuristic'}]]){
    setRaw(rows);
    assert.throws(()=>cg.getOutgoingEdges('a'),/raw edge corroboration/);
    assert.throws(()=>bridge.prepare(select).all(),/raw edge corroboration/);
  }
  setRaw([raw]);
  assert.deepEqual(cg.getOutgoingEdges('a'),[raw]);
} finally {cg.close();fs.rmSync(project,{recursive:true,force:true});}
