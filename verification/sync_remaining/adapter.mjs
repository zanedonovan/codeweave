// Transport only. Do not copy upstream's expected paths, perform file discovery, or compute diffs in JS.
import {spawnSync} from 'node:child_process';
import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path';
function invoke(args) {
  const r=spawnSync(process.env.CODEWEAVE_BODY_BINARY,args,{encoding:'utf8',timeout:45000,maxBuffer:8*1024*1024});
  if(r.error || r.status!==0) throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: '+(r.error || r.stderr).toString().slice(-800));
  try {return JSON.parse(r.stdout);} catch {throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: invalid JSON');}
}
export class CodeGraph {
  // At pinned upstream, initSync(projectRoot) ignores extra JS arguments and does not index.
  static initSync(project) { return new CodeGraph(project); }
  constructor(root) { this.root=root; this.work=fs.mkdtempSync(path.join(os.tmpdir(),'scope-suite-')); this.db=path.join(this.work,'native.sqlite'); }
  cli(...args) {return invoke(['--db',this.db,'--repo','r','--json',...args]);}
  destroy(){fs.rmSync(this.work,{recursive:true,force:true});}
  indexAll(){return this.cli('index',this.root);}
  sync(options){
    if(options && (Object.keys(options).length!==1 || !Array.isArray(options.paths) || !options.paths.length))throw Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION: invalid scoped sync');
    const d=this.cli('sync',this.root,...(options?.paths??[]).flatMap(p=>['--path',p])).sourceChanges;
    const paths=[...d.added,...d.modified,...d.removed];
    return {filesAdded:d.added.length,filesModified:d.modified.length,filesRemoved:d.removed.length,
      filesChecked:d.filesChecked,...(paths.length?{changedFilePaths:paths}:{})};
  }
  getChangedFiles(){return this.cli('changes',this.root);}
  getStats(){const c=this.cli('status').counts;return {nodeCount:c.nodes,edgeCount:c.explicitEdges};}
  getPendingReferenceCount(){const h=this.cli('status').resolutionHealth;if(!Number.isSafeInteger(h?.pending))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: missing resolution receipt');return h.pending;}
  searchNodes(q,opts={}){
    if(q==='' && opts.limit>128){
      const f=this.cli('files','--format','flat');
      if(f.truncated)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: incomplete file inventory');
      const nodes=f.files.flatMap(x=>{const r=this.cli('query','-p',this.root,'path:'+x.path,'--limit','128').map(hit=>hit.node).filter(n=>n.filePath===x.path);if(r.length!==x.nodeCount)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: incomplete node inventory');return r;});
      if(nodes.length>opts.limit || nodes.length!==this.getStats().nodeCount)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: inconsistent node inventory');
      return nodes.map(node=>({node}));}
    return this.cli('query','-p',this.root,q,'--limit',String(opts.limit??20));}
  getCallers(id){
    const r=this.cli('callers',id,'--limit','100');
    if(r.truncated || r.root?.id!==id || !Array.isArray(r.nodes)|| !Array.isArray(r.edges))
      throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: incomplete caller graph');
    const nodes=new Map(r.nodes.map(n=>[n.id,n]));
    return r.edges.map(e=>{
      const node=nodes.get(e.from.id);
      if(!node || e.to.id!==id)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: unmapped edge');
      return {node,edge:e};
    });
  }
}
export default CodeGraph;
export function scanDirectory(){throw Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION: unused');}
export function clearProjectConfigCache() {}
