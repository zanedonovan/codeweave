// Adapt original query shapes to real transactions and the production graph projection.
// Never infer records from file names, inject fixture results or synthesize progress/worker events.
import fs from 'node:fs';import os from 'node:os';import path from 'node:path';import {execFileSync} from 'node:child_process';
import {createRequire} from 'node:module';const {DatabaseSync}=createRequire(import.meta.url)('node:sqlite');
function sdk(x){
 try { return JSON.parse(execFileSync(process.env.SCIP19_SDK,{input:JSON.stringify(x),encoding:'utf8',stdio:['pipe','pipe','pipe']})); }
 catch(e) { if(!Number.isInteger(e.status))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: SDK launch');throw Error(String(e.stderr??'').trim()||'SCIP SDK rejected input'); }
}
export const parseSymbolName=descriptor=>sdk({operation:'descriptor',descriptor});
export const loadScipDocuments=p=>sdk({operation:'documents',paths:Array.isArray(p)?p:[p]});
export function initGrammars(){ // The native grammars are statically linked: run a real covered index in setup.
 const root=fs.mkdtempSync(path.join(os.tmpdir(),'native-scip-init-'));const g=new CodeGraph(root);
 try{fs.writeFileSync(path.join(root,'init.ts'),'export function proof(){}');g.run('index',{});if(!g.getNodesByFile('init.ts').some(n=>n.name==='proof'))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: TypeScript initialization');}
 finally{g.destroy();fs.rmSync(root,{recursive:true,force:true})}
}
export const loadAllGrammars=initGrammars;
export class CodeGraph {
 static init(p){return Promise.resolve(new CodeGraph(p))}
 constructor(root){this.root=root;this.dir=fs.mkdtempSync(path.join(os.tmpdir(),'native-overlay-'));this.archive=path.join(this.dir,'index.sqlite');this.queries=this;}
 indexAll(o={}) {return Promise.resolve(this.run('index',o))}
 async sync(o={}){return this.run('sync',o)}
 run(op,o){
   if(this.connection){this.connection.close();this.connection=null;}this.projection=null;
   const args=['--db',this.archive,'--repo','r',op,this.root],p=o.scipIndexPath;
   for(const a of p?(Array.isArray(p)?p:[p]):[])args.push('--scip',a);
   const v=JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY,args,{encoding:'utf8',timeout:45000}));return {...v,filesModified:v.sourceChanges.modified.length};
 }
 graph(){return this.projection??=sdk({operation:'graph',archive:this.archive,repo:'r'})}
 get db(){
   if(this.connection)return this.connection;
   const db=this.connection=new DatabaseSync(this.archive,{readOnly:true});
   db.exec('CREATE TEMP VIEW nodes AS SELECT id,name,kind,path AS file_path,start_line,end_line FROM main.node; CREATE TEMP TABLE edges(source TEXT,target TEXT,kind TEXT,line INT,provenance TEXT,metadata TEXT);');
   const raw=new Map();const key=e=>JSON.stringify([e.source,e.target,e.kind,e.line,e.column,e.provenance]);
   for(const row of db.prepare("SELECT j.value AS value FROM main.file f,json_each(f.data,'$.edges') j WHERE f.repo='r'").all()){
     const e=JSON.parse(row.value);const k=key(e);const lst=raw.get(k)??[];lst.push(e.metadata??null);raw.set(k,lst)
   }
   const add=db.prepare('insert into temp.edges values(?,?,?,?,?,?)');
   for(const e of this.graph().edges){add.run(e.source,e.target,e.kind,e.line??null,e.provenance,JSON.stringify(raw.get(key(e))?.shift()??null));}
   return db
 }
 getNodesByFile(file){return this.graph().nodes.filter(n=>n.filePath===file)}
 getOutgoingEdges(id){return this.db.prepare('select source,target,kind,line,provenance,metadata from temp.edges where source=?').all(id).map(v=>({...v,metadata:JSON.parse(v.metadata)}))}
 getScipDefsByFile(p){return this.db.prepare("select id as nodeId,kind,scip as symbolFull from main.node where repo='r' and path=? and scip not null order by id").all(p)}
 getScipExtRefsByFile(p){return this.db.prepare("select r.scip as symbolFull,r.kind as edgeKind,count(*) as occCount,min(r.line) as firstLine from main.ref r join main.node n on n.repo=r.repo and n.id=r.src where r.repo='r' and n.path=? and not exists(select 1 from main.node d where d.scip=r.scip and d.repo=r.repo) group by r.scip,r.kind order by r.scip,r.kind").all(p)}
 getNodeAndEdgeCount(){const g=this.graph();return {nodes:g.nodes.length,edges:g.edges.length}}
 getStats(){const {nodes,edges}=this.getNodeAndEdgeCount();return {nodeCount:nodes,edgeCount:edges}}
 getMetadata(key){if(key!=='scip_corpus_hash')throw Error('unsupported metadata key');const rev=this.db.prepare("select revision from main.repo where id='r'").get()?.revision;return rev?.startsWith('cg1-scip:')?rev:null;}
 findFileBySuffix(p){ // Real optional adapter read: the indexer itself does not call this JS method.
    return this.db.prepare("select path from main.file where repo='r' and (path=? or substr(path,-length(?)-1)='/'||?) order by path limit 2").all(p,p,p);
 }
 destroy(){this.connection?.close();fs.rmSync(this.dir,{recursive:true,force:true})}
}
export async function applyScipOverlay(graph,input){await graph.sync({scipIndexPath:input});return {edges:graph.graph().edges.filter(e=>e.provenance==='scip').length}}
export default CodeGraph;
