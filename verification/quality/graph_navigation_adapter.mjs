// Shape transport only: index and query with the actual owned CLI/SDK.
// The inline input census below never receives traversal options or expected answers.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {execFileSync} from 'node:child_process';
import {CodeGraph as Base} from './cli-base.mjs';
function requireFact(ok,message){if(!ok)throw Error('BROKEN_GRAPH_NAVIGATION_TRANSPORT: '+message)}
function rpc(bin,argv,input){
  requireFact(typeof bin==='string'&&path.isAbsolute(bin),'missing private executable');
  return JSON.parse(execFileSync(bin,argv,{input:input===undefined?undefined:JSON.stringify(input),
    encoding:'utf8',stdio:['pipe','pipe','pipe'],timeout:30000,maxBuffer:20<<20}));
}
function issue(db,revision,op,args={}){
  const payload=rpc(process.env.CODEWEAVE_GRAPH_PROBE,[op,db,'suite'],args);
  if(op==='seed'){requireFact(payload.revision===revision,'seed revision mismatch');return payload}
  requireFact(payload.repo==='suite'&&payload.revision===revision&&Object.hasOwn(payload,'result'),'wrong graph revision/result');
  if(payload.result?.truncated&& !['bfs','dfs'].includes(op))throw Error('incomplete graph answer');
  return payload.result;
}
function subgraph(r){
  requireFact(r&&Array.isArray(r.nodes)&&Array.isArray(r.edges)&&Array.isArray(r.roots)&&
    (r.truncated===undefined||typeof r.truncated==='boolean'),'wrong subgraph shape');
  const nodes=new Map();
  for(const n of r.nodes){requireFact(n&&typeof n.id==='string'&&!nodes.has(n.id),'duplicate/missing result node');nodes.set(n.id,n)}
  for(const e of r.edges)requireFact(e&&nodes.has(e.source)&&nodes.has(e.target)&&typeof e.kind==='string','dangling result edge');
  for(const id of r.roots)requireFact(nodes.has(id),'missing result root');
  return {nodes,edges:r.edges,roots:r.roots,truncated:r.truncated??false};
}
export class CodeGraph extends Base{
 static initSync(project,options={}){
   if(options.config!==undefined)fs.writeFileSync(path.join(project,'spannercg.json'),JSON.stringify(options.config),{flag:'wx'});
   return new CodeGraph(project);
 }
 revision(){const s=this.cli('status','--json');requireFact(typeof s.revision==='string'&&s.revision.length>0,'unpublished index');return s.revision}
 resolveReferences(){this.revision()} // The native index publishes both phases atomically.
 getNodesByKind(kind){const rows=this.db.db.prepare("SELECT data FROM main.node WHERE repo=? AND kind=? ORDER BY path,start_line,id").all('suite',kind);
   const out=rows.map(r=>JSON.parse(r.data));
   requireFact(out.every(n=>n.kind===kind&&typeof n.id==='string')&&new Set(out.map(n=>n.id)).size===out.length,'wrong node roster');return out}
 getStats(){const x=this.cli('status','--json');requireFact(Number.isSafeInteger(x.counts.nodes),'wrong status count');return {nodeCount:x.counts.nodes}}
 query(op,args){return issue(this.archive,this.revision(),op,args)}
 traverse(id,options){return subgraph(this.query('bfs',{id,options}))}
 async getContext(id){return this.query('context',{id})}
 getCallGraph(id,depth){return subgraph(this.query('callGraph',{id,depth}))}
 getTypeHierarchy(id){return subgraph(this.query('hierarchy',{id}))}
 findUsages(id){return this.query('usages',{id}).rows}
 findPath(id,to){return this.query('path',{id,to})}
 getAncestors(id){return this.query('ancestors',{id}).nodes}
 getChildren(id){return this.query('children',{id}).nodes}
 getFileDependencies(file){return this.query('dependencies',{path:file}).files}
 getFileDependents(file){return this.query('dependents',{path:file}).files}
 findCircularDependencies(){return this.query('cycles',{}).cycles}
 findDeadCode(kinds){return this.query('unreferenced',{kinds}).nodes}
 getNodeMetrics(id){return this.query('metrics',{id})}
}
export default CodeGraph;
const NODE_KEYS=['id','kind','name','qualifiedName','filePath','language','startLine','endLine','startColumn','endColumn'];
const EDGE_KEYS=['source','target','kind'];
const MAX_NODES=128,MAX_EDGES=1024,MAX_FILES=128,MAX_ADJ=256,MAX_SCALAR=4096,MAX_INPUT=1<<20;
function plainData(value,required,optional=[]){
  requireFact(value&&Object.getPrototypeOf(value)===Object.prototype,'nonplain input record');
  const props=Object.getOwnPropertyDescriptors(value),keys=Reflect.ownKeys(props);
  requireFact(required.every(k=>Object.hasOwn(props,k))&&keys.every(k=>typeof k==='string'&&(required.includes(k)||optional.includes(k))
    &&Object.hasOwn(props[k],'value')&&props[k].enumerable),'unexpected or accessor input field');
  return Object.fromEntries(keys.map(k=>[k,props[k].value]));
}
function scalar(x){
  requireFact(typeof x==='string'&&x.length>0&&Buffer.byteLength(x,'utf8')<=MAX_SCALAR&&!x.includes('\0'),'invalid scalar');
  return x;
}
function uint(x){requireFact(Number.isSafeInteger(x)&&x>=0&&x<=0xffffffff,'invalid source coordinate');return x}
function relpath(x){scalar(x);requireFact(!x.includes('\\')&&!path.posix.isAbsolute(x)&&x.split('/').every(p=>p&&p!=='.'&&p!=='..'),'unsafe fixture path');return x}
function nodeRow(raw,id){
  const n=plainData(raw,NODE_KEYS);
  for(const k of NODE_KEYS.slice(0,6))scalar(n[k]);
  relpath(n.filePath);requireFact(n.id===id,'incorrect callback node identity');
  for(const k of NODE_KEYS.slice(6))uint(n[k]);
  requireFact(n.startLine>0&&n.endLine>=n.startLine,'invalid node location');
  return Object.fromEntries(NODE_KEYS.map(k=>[k,n[k]]));
}
function edgeRow(raw){
  const e=plainData(raw,EDGE_KEYS,['line','column']);
  for(const k of EDGE_KEYS)scalar(e[k]);
  for(const k of ['line','column'])if(Object.hasOwn(e,k))uint(e[k]);
  return Object.fromEntries([...EDGE_KEYS,...['line','column'].filter(k=>Object.hasOwn(e,k))].map(k=>[k,e[k]]));
}
function site(e){return JSON.stringify([e.source,e.target,e.kind,e.line??null,e.column??null])}
function arrayData(a){
  requireFact(Array.isArray(a)&&Object.getPrototypeOf(a)===Array.prototype&&a.length<=MAX_ADJ,'invalid adjacency');
  const props=Object.getOwnPropertyDescriptors(a);
  requireFact(Reflect.ownKeys(props).length===a.length+1,'sparse or extra adjacency entries');
  for(let i=0;i<a.length;i++)requireFact(Object.hasOwn(props,i)&&Object.hasOwn(props[i],'value'),'invalid adjacency entry');
  return props;
}
export function inputGraph(q,seed){
  const nodes=new Map(),edges=new Map(),scheduled=new Set(),pending=[],files=new Map();
  let bytes=0;
  function account(value){bytes+=Buffer.byteLength(JSON.stringify(value),'utf8')+64;requireFact(bytes<=MAX_INPUT,'fixture input budget')}
  function enqueue(id){scalar(id);if(!scheduled.has(id)){
    requireFact(scheduled.size<MAX_NODES,'fixture node budget');scheduled.add(id);pending.push(id);
  }}
  enqueue(seed);
  while(pending.length){
    const id=pending.pop(),n=nodeRow(q.getNodeById(id),id);account(n);nodes.set(id,n);
    if(!files.has(n.filePath)){requireFact(files.size<MAX_FILES,'fixture file budget');files.set(n.filePath,{path:n.filePath,language:n.language,nodes:[],edges:[]})}
    const file=files.get(n.filePath);requireFact(file.language===n.language,'inconsistent file language');file.nodes.push(n);
    for(const direction of ['incoming','outgoing']){
      const a=direction==='incoming'?q.getIncomingEdges(id):q.getOutgoingEdges(id),props=arrayData(a);
      for(let index=0;index<a.length;index++){
        const e=edgeRow(props[index].value),key=site(e);
        requireFact((direction==='incoming'?e.target:e.source)===id,'wrong adjacency incidence');
        let observed=edges.get(key);
        if(!observed){requireFact(edges.size<MAX_EDGES,'fixture edge budget');account(e);observed={edge:e,incoming:false,outgoing:false};edges.set(key,observed)}
        requireFact(JSON.stringify(observed.edge)===JSON.stringify(e)&&!observed[direction],'duplicate/mismatched edge site');
        observed[direction]=true;enqueue(e.source);enqueue(e.target);
      }
    }
  }
  for(const r of edges.values()){
    const e=r.edge;requireFact(r.incoming&&r.outgoing&&nodes.has(e.source)&&nodes.has(e.target),'incomplete mirrored adjacency');
    files.get(nodes.get(e.source).filePath).edges.push({...e,provenance:'inline-original'});
  }
  const graph={repo:'suite',revision:'fixed-original',files:[...files.values()]};
  requireFact(Buffer.byteLength(JSON.stringify(graph),'utf8')<=2<<20,'fixture seed size');
  return graph;
}
export class GraphTraverser{
 constructor(q){this.input=q}
 run(id,action){
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'graph-query-input-'));const db=path.join(dir,'fixture.db'),revision='fixed-original';
  try{requireFact(!fs.existsSync(db),'existing inline archive');issue(db,revision,'seed',inputGraph(this.input,id));return action(db,revision)}
  finally{fs.rmSync(dir,{recursive:true,force:true})}
 }
 traverseBFS(id,options){return this.run(id,(db,rev)=>subgraph(issue(db,rev,'bfs',{id,options})))}
 traverseDFS(id,options){return this.run(id,(db,rev)=>subgraph(issue(db,rev,'dfs',{id,options})))}
 walk(op,id,depth){
   return this.run(id,(db,rev)=>{
     const w=rpc(process.env.CODEWEAVE_BODY_BINARY,['--db',db,'--repo','suite',op,id,'--json',...(op==='impact'?['--depth',String(depth)]:[])]);
     requireFact(w.revision===rev&&w.root?.id===id&&!w.truncated&&Array.isArray(w.nodes),'incomplete or stale public walk');
     return op==='impact'?subgraph({nodes:[w.root,...w.nodes],edges:w.edges.map(e=>({source:e.from.id,target:e.to.id,kind:e.kind,line:e.line,column:e.column})),roots:[id]}):w.nodes.map(node=>({node}));
   });
 }
 getCallers(id){return this.walk('callers',id)}
 getCallees(id){return this.walk('callees',id)}
 getImpactRadius(id,depth){return this.walk('impact',id,depth)}
}
