import fs from 'node:fs'; import path from 'node:path'; import {CodeGraph as Base} from './cli-core.mjs';
export const GraphTraverser=()=>{throw new Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION');};
export class CodeGraph extends Base {
  static initSync(project, options={}) {
    const cfg=options.config;
    if(cfg!==undefined) {
      // The upstream fixture owns its temporary root and supplies config for this local index.
      fs.writeFileSync(path.join(project,'spannercg.json'),JSON.stringify(cfg),{flag:'wx'});
    }
    return new CodeGraph(project);
  }
  resolveReferences(){
    // The Rust index publishes extraction+resolution atomically: verify the snapshot exists.
    const s=this.cli('status','--json');
    if(!s.revision)throw new Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: missing indexed revision');
  }
  getNodesByKind(kind) {
    return this.db.db.prepare("SELECT data FROM main.node WHERE repo=? AND kind=? ORDER BY path,start_line,id").all('suite',kind).map(r=>JSON.parse(r.data));
  }
  walk(op,id,args) {
    const w=this.cli(op,id,...args,'--json');
    if(w.root?.id!==id || !Array.isArray(w.nodes)||w.truncated)throw new Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: incomplete traversal');
    return w;
  }
  getCallers(id){return this.walk('callers',id,[]).nodes.map(node=>({node}));}
  getCallees(id){return this.walk('callees',id,[]).nodes.map(node=>({node}));}
  getImpactRadius(id,depth){
    const w=this.walk('impact',id,['--depth',String(depth)]);
    return {nodes:new Map([w.root,...w.nodes].map(n=>[n.id,n])),edges:w.edges,roots:[w.root.id]};
  }
}
export default CodeGraph;
