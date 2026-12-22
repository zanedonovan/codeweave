// Shape transport only. Source-indexed and published-inline fixtures use real production calls.
import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path'; import {execFileSync} from 'node:child_process';
import {CodeGraph as Base} from './old-graph.mjs';
function rpc(bin,argv,input) {
  try{return JSON.parse(execFileSync(bin,argv,{input:input===undefined?undefined:JSON.stringify(input),encoding:'utf8',stdio:['pipe','pipe','pipe'],timeout:30000,maxBuffer:20<<20}));}
  catch(e){throw Error(String(e.stderr||e));}
}
function issue(db,op,args={}){
  const payload=rpc(process.env.CODEWEAVE_GRAPH_PROBE,[op,db,'suite'],args);
  if(op==='seed')return payload;
  if(payload.repo!=='suite' || !payload.revision || !('result' in payload))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: missing revision/result');
  if(payload.result?.truncated && !['bfs','dfs'].includes(op))throw Error('incomplete graph answer');
  // Unresolved source refs in an indexed fixture are not facts. All returned rows are from the
  // admitted known graph, not guesses about missing definitions. Result-limit truncation differs.
  return payload.result;
}
function subgraph(r){return {nodes:new Map(r.nodes.map(n=>[n.id,n])),edges:r.edges,roots:r.roots,truncated:r.truncated??false};}
export class CodeGraph extends Base{
 static initSync(project,options={}){
   if(options.config)fs.writeFileSync(path.join(project,'spannercg.json'),JSON.stringify(options.config),{flag:'wx'});
   return new CodeGraph(project);
 }
 getStats(){const x=this.cli('status','--json');return {nodeCount:x.counts.nodes};}
 traverse(id,options){return subgraph(issue(this.archive,'bfs',{id,options}));}
 async getContext(id){return issue(this.archive,'context',{id});}
 getCallGraph(id,depth){return subgraph(issue(this.archive,'callGraph',{id,depth}));}
 getTypeHierarchy(id){return subgraph(issue(this.archive,'hierarchy',{id}));}
 findUsages(id){return issue(this.archive,'usages',{id}).rows;}
 findPath(id,to){return issue(this.archive,'path',{id,to});}
 getAncestors(id){return issue(this.archive,'ancestors',{id}).nodes;}
 getChildren(id){return issue(this.archive,'children',{id}).nodes;}
 getFileDependencies(file){return issue(this.archive,'dependencies',{path:file}).files;}
 getFileDependents(file){return issue(this.archive,'dependents',{path:file}).files;}
 findCircularDependencies(){return issue(this.archive,'cycles').cycles;}
 findDeadCode(kinds){return issue(this.archive,'unreferenced',{kinds}).nodes;}
 getNodeMetrics(id){return issue(this.archive,'metrics',{id});}
}
export default CodeGraph;

// The test supplies an in-memory object exposing getNodeById + getIncoming/OutgoingEdges, not a
// node list. Enumerate the ENTIRE connected input component in both directions. No kind, depth,
// limit, path or other requested result options enter this fixture serialization.
function inputGraph(q,seed){
 const nodes=new Map(),edges=new Set(),pending=[seed];
 while(pending.length){
  const id=pending.pop();if(nodes.has(id))continue;
  const n=q.getNodeById(id);if(!n)throw Error('inline source fixture has missing endpoint');
  nodes.set(id,n);
  for(const e of [...q.getIncomingEdges(id),...q.getOutgoingEdges(id)]){edges.add(e);pending.push(e.source,e.target);}
 }
 const files=new Map();
 for(const n of nodes.values()){if(!files.has(n.filePath))files.set(n.filePath,{path:n.filePath,language:n.language,nodes:[],edges:[]});files.get(n.filePath).nodes.push(n);}
 for(const e of edges){files.get(nodes.get(e.source).filePath).edges.push({...e,provenance:'inline-original'});}
 return {repo:'suite',revision:'fixed-original',files:[...files.values()]};
}
export class GraphTraverser{
 constructor(q){this.input=q;}
 run(id,action){
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'graph-query-input-'));const db=path.join(dir,'fixture.db');
  try{issue(db,'seed',inputGraph(this.input,id));return action(db);}finally{fs.rmSync(dir,{recursive:true,force:true});}
 }
 traverseBFS(id,options){return this.run(id,db=>subgraph(issue(db,'bfs',{id,options})));}
 traverseDFS(id,options){return this.run(id,db=>subgraph(issue(db,'dfs',{id,options})));}
 walk(op,id,depth){
   return this.run(id,db=>{
     const w=rpc(process.env.CODEWEAVE_BODY_BINARY,['--db',db,'--repo','suite',op,id,'--json',...(op==='impact'?['--depth',String(depth)]:[])]);
     if(w.root?.id!==id || w.truncated)throw Error('incomplete public walk');
     return op==='impact'?subgraph({nodes:[w.root,...w.nodes],edges:w.edges.map(e=>({source:e.from.id,target:e.to.id,kind:e.kind,line:e.line,column:e.column})),roots:[id]}):w.nodes.map(node=>({node}));
   });
 }
 getCallers(id){return this.walk('callers',id);}
 getCallees(id){return this.walk('callees',id);}
 getImpactRadius(id,depth){return this.walk('impact',id,depth);}
}
