// Fixed local test transport. Never infer a native result from the expected Vitest predicate.
import path from 'node:path'; import fs from 'node:fs';
import {spawnSync} from 'node:child_process';
import {createRequire} from 'node:module';
const {DatabaseSync}=createRequire(import.meta.url)('node:sqlite');
const native=process.env.CODEWEAVE_BODY_BINARY, sdk=process.env.CODEWEAVE_GRAPH_PROBE;
const broken=msg=>{throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: '+msg)};
function invoke(bin,args,cwd,{input,raw=false}={}){
 const x=spawnSync(bin,args,{cwd,input,encoding:'utf8',timeout:45000,maxBuffer:16<<20});
 if(x.error||x.signal)broken('subprocess failed '+(x.error?.message||x.signal));
 if(x.status!==0)throw Error(String(x.stderr||x.stdout).trim());
 if(raw)return x.stdout;
 try{return JSON.parse(x.stdout)}catch{broken('missing native JSON')}
}
export const getCodeGraphDir=root=>path.join(root,'.spannercg');
export const getDatabasePath=root=>path.join(getCodeGraphDir(root),'index.sqlite3');
function cmd(root,args,opts){return invoke(native,args,root,opts)}
export function isInitialized(root){return cmd(root,['status']).initialized}
export function validateDirectory(root){try{cmd(root,['archive-info']);return {valid:true,errors:[]}}catch(e){if(e.message.includes('BROKEN_PORTABLE'))throw e;return {valid:false,errors:[e.message]}}}
const unused=()=>{throw Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION')};
export {unused as codeGraphDirName, unused as isCodeGraphDataDir, unused as DatabaseConnection, unused as removeDatabaseFiles};
export class CodeGraph{
 static isInitialized(root){return isInitialized(root)}
 static initSync(root,opts={}){
  if(opts.config)fs.writeFileSync(path.join(root,'spannercg.json'),JSON.stringify(opts.config),{flag:'wx'});
  cmd(root,['setup']);return new this(root);
 }
 static async init(root,opts={}){return this.initSync(root,opts)}
 static async openForQueries(root){cmd(root,['archive-info']);return new this(root)}
 constructor(root){this.root=root;this.db=getDatabasePath(root);this.queries={getFileByPath:p=>this.getFile(p)}}
 // Each CLI invocation closes its own native handle; no server or JS file cache is implied.
 close(){}
 destroy(){this.close()}
 getProjectRoot(){return path.dirname(path.dirname(cmd(this.root,['status']).indexPath))}
 cli(...args){return cmd(this.root,['--repo','r',...args])}
 sql(f){
  // Validate the scope with the same production reader. Never turn an unknown repo
  // into an invented initialized-but-empty graph solely to satisfy the original.
  const c=new DatabaseSync(this.db,{readOnly:true});
  try{c.exec('BEGIN');if(!c.prepare('select id from repo where id=?').get('r'))this.cli('status');
      return f(c)}finally{c.close()}
 }
 indexAll(){
  const v=this.cli('index','.');this.report=v;
  return {filesIndexed:v.files,success:v.published,nodesCreated:v.nodes,edgesCreated:v.structuralEdges+v.heuristicEdges};
 }
 sync(){const x=this.cli('sync','.').sourceChanges;
   return {filesAdded:x.added.length,filesModified:x.modified.length,filesRemoved:x.removed.length}}
 getStats(){const {counts}=this.cli('status');const by=this.sql(c=>c.prepare('select kind,count(*) n from edge where repo=? group by kind').all('r'));return {nodeCount:counts.nodes,fileCount:counts.files,edgeCount:counts.explicitEdges,edgesByKind:Object.fromEntries(by.map(x=>[x.kind,x.n]))}}
 reinitializeResolver(){this.resolveReceipt=null}
 resolveReferences(){
  // Resolution is part of native publication. Consult that revision's completed report,
  // not a fabricated all-resolved / drained claim or a second separate resolver run.
  const s=this.cli('status'),v=this.report;
  if(!v || s.revision!==v.revision)broken('missing matching resolution report');
  const total=s.counts.referenceSites, unresolved=v.unresolvedReferences;
  if(!Number.isSafeInteger(total)||!Number.isSafeInteger(unresolved)||unresolved>total)broken('invalid native reference counts');
  return {stats:{total,resolved:total-unresolved}};
 }
 searchNodes(q,opts={}){return this.cli('query',q,'--limit',String(opts.limit||20)).nodes.map(node=>({node}))}
 getCallers(id){const v=this.cli('callers',id,'--limit','100');
  if(v.truncated || v.root?.id!==id)broken('unknown root or truncated');
  const nodes=new Map(v.nodes.map(n=>[n.id,n]));
  return v.edges.filter(e=>e.kind==='calls' && e.to.id===id).map(e=>{if(!nodes.has(e.from.id))broken('unmapped caller');return {node:nodes.get(e.from.id),edge:e}})}
 buildContext(q,opts){if(opts.format!=='markdown')unused();return cmd(this.root,['--repo','r','context',q,'--markdown','--max-nodes',String(opts.maxNodes)],{raw:true})}
 getNode(id){return this.sql(c=>{const row=c.prepare('select data from node where repo=? and id=?').get('r',id);return row?JSON.parse(row.data):null})}
 getNodesInFile(p){return this.sql(c=>c.prepare('select data from node where repo=? and path=?').all('r',p).map(x=>JSON.parse(x.data)))}
 getOutgoingEdges(id){return this.sql(c=>c.prepare('select src,dst,kind,line,col,provenance from edge where repo=? and src=?').all('r',id))}
 getFile(p){return this.sql(c=>{const f=c.prepare('select path,language,(select count(*) from node n where n.repo=f.repo and n.path=f.path) nodeCount from file f where repo=? and path=?').get('r',p);return f??null})}
 getFiles(){const f=this.cli('files','--format','flat');if(f.truncated)broken('incomplete file list');return f.files}
 graph(op,id){const x=invoke(sdk,[op,this.db,'r'],this.root,{input:JSON.stringify({id})});if(!x.revision||x.repo!=='r')broken('bad graph envelope');return x.result}
 async getContext(id){return this.graph('context',id)}
 traverse(id){const g=this.graph('bfs',id);return {nodes:new Map(g.nodes.map(n=>[n.id,n]))}}
 getCallGraph(id){const g=this.graph('callGraph',id);return {nodes:new Map(g.nodes.map(n=>[n.id,n]))}}
 getTypeHierarchy(id){const g=this.graph('hierarchy',id);return {nodes:new Map(g.nodes.map(n=>[n.id,n]))}}
 findUsages(id){return this.graph('usages',id).rows}
}
export default CodeGraph;
