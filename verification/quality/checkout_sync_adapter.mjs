// Shape-only transport for exact original sync cases. No synthesized diff or query answer.
import {PrivateIndex,pathValue,requireFact} from './checkout-cli.mjs';
function counter(x){requireFact(Number.isSafeInteger(x)&&x>=0,'invalid counter');return x}
function changes(value){
 for(const k of ['added','modified','removed']){
  requireFact(Array.isArray(value[k])&&value[k].length<=128,'incomplete changes');
  for(const p of value[k])pathValue(p);
  requireFact(new Set(value[k]).size===value[k].length,'duplicate change');
 }
 const all=[...value.added,...value.modified,...value.removed];
 requireFact(new Set(all).size===all.length,'inconsistent changes');
 return value;
}
export class CodeGraph extends PrivateIndex{
 // Pinned upstream initSync ignores the extra JS config argument and does not index.
 static initSync(project){return new CodeGraph(project)}
 sync(options){
  if(options!==undefined)requireFact(options&&Object.keys(options).length===1&&Array.isArray(options.paths)&&options.paths.length>0&&options.paths.length<=128,'invalid scoped sync');
  const result=this.cli('sync',this.root,...(options?.paths??[]).flatMap(p=>['--path',pathValue(p)]));
  const d=changes(result.sourceChanges);counter(d.filesChecked);
  const paths=[...d.added,...d.modified,...d.removed];
  return {filesAdded:d.added.length,filesModified:d.modified.length,filesRemoved:d.removed.length,
    filesChecked:d.filesChecked,...(paths.length?{changedFilePaths:paths}:{})};
 }
 getChangedFiles(){return changes(this.cli('changes',this.root))}
 getStats(){const c=this.cli('status').counts;return {nodeCount:counter(c.nodes),edgeCount:counter(c.explicitEdges)}}
 getPendingReferenceCount(){return counter(this.cli('status').resolutionHealth?.pending)}
 searchNodes(q,opts={}){
  if(q===''&&opts.limit>128){
   const f=this.files();const nodes=[];
   for(const x of f.files){
    counter(x.nodeCount);requireFact(x.nodeCount<=128,'file node census too large');
    const hits=this.cli('query','-p',this.root,'path:'+x.path,'--limit','128');
    requireFact(Array.isArray(hits),'invalid file query');
    const rows=hits.map(hit=>hit.node).filter(n=>n.filePath===x.path);
    requireFact(rows.length===x.nodeCount,'incomplete node inventory');nodes.push(...rows);
   }
   requireFact(nodes.length<=opts.limit&&nodes.length===this.getStats().nodeCount&&new Set(nodes.map(n=>n.id)).size===nodes.length,'inconsistent node inventory');
   return nodes.map(node=>({node}));
  }
  const r=this.cli('query','-p',this.root,q,'--limit',String(opts.limit??20));requireFact(Array.isArray(r),'invalid node query');return r;
 }
 getCallers(id){
  const r=this.cli('callers',id,'--limit','100');
  requireFact(r.repo==='r'&&r.truncated===false&&r.root?.id===id&&Array.isArray(r.nodes)&&Array.isArray(r.edges),'incomplete caller graph');
  const nodes=new Map(r.nodes.map(n=>[n.id,n]));
  requireFact(nodes.size===r.nodes.length,'duplicate caller node');
  return r.edges.map(e=>{const node=nodes.get(e.from.id);requireFact(node&&e.to.id===id,'unmapped caller edge');return {node,edge:e}})
 }
}
export default CodeGraph;
