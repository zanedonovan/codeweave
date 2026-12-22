import Base from './resolution-base.mjs';
export * from './resolution-base.mjs';
export class CodeGraph extends Base{
 static initSync(project,options={}){const cg=new CodeGraph(project);if(options.index)cg.indexAll();return cg;}
 static async init(project,options={}){return this.initSync(project,options);}
 searchNodes(q,{limit=20}={}){const r=this.cli('query',q,'--limit',String(limit),'--json');return r.nodes.map(node=>({node}));}
 getCallees(id){const r=this.cli('callees',id,'--limit','100','--json');if(r.truncated||r.root?.id!==id)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: incomplete traversal');return r.nodes.map(node=>({node}));}
}
export default CodeGraph;
