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
    if(options)throw Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION: scoped sync not implemented');
    const d=this.cli('sync',this.root).sourceChanges;
    const paths=[...d.added,...d.modified,...d.removed];
    return {filesAdded:d.added.length,filesModified:d.modified.length,filesRemoved:d.removed.length,
      filesChecked:d.filesChecked,...(paths.length?{changedFilePaths:paths}:{})};
  }
  getChangedFiles(){return this.cli('changes',this.root);}
  searchNodes(q,opts={}){return this.cli('query','-p',this.root,q,'--limit',String(opts.limit??20));}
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
export function scanDirectory(project) {
  const cg=CodeGraph.initSync(project);
  try { cg.indexAll(); const r=cg.cli('files','--format','flat');
    if(r.truncated)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: truncated files');
    return r.files.map(f=>f.path);
  } finally {cg.destroy();}
}
const scope=(project,...args)=>invoke(['scope',project,...args]);
export const discoverEmbeddedRepoRoots=project=>scope(project).embeddedRoots;
export function findUnindexedIgnoredRepos(project) {
  const r=scope(project,'--hints');
  if(r.truncated)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: incomplete hint sample');
  return r.skippedRepos;
}
export const buildScopeIgnore=project=>({ignores:p=>scope(project,'--path',p).ignored});
// The CLI re-reads configuration on every invocation; this is not a claim about a long-lived cache.
export function clearProjectConfigCache(){}
